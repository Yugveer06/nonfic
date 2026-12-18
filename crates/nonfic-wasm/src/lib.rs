//! WebAssembly bindings for nonfic.
//!
//! Build a `DatasetBuilder`, add each series, and call `build()`. The dataset
//! copies its columns into WebAssembly memory once, validates them once, and
//! then answers any number of `sample` calls. Call `free()` when you are done
//! with it.
//!
//! Arrays of numbers arrive as plain JavaScript values and are checked here.
//! The generated glue would turn `null` into 0 and `"5"` into 5 without a word.

mod engine;
#[cfg(test)]
mod parity;

use engine::{Engine, Failure, Request, interpolation};
use js_sys::{
    Array, ArrayBuffer, Error, Float64Array, Object, Reflect, Symbol, Uint16Array, Uint32Array,
};
use nonfic::Interpolation;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/numbers.js")]
extern "C" {
    #[wasm_bindgen(js_name = copyNumbers)]
    fn copy_numbers(array: &Array) -> JsValue;
}

#[wasm_bindgen(typescript_custom_section)]
const NUMBER_ARRAY: &str = r#"
/** An array of numbers, or a typed array of numbers, from any realm. */
export type NumberArray =
    | readonly number[]
    | Float64Array
    | Float32Array
    | Int32Array
    | Uint32Array
    | Int16Array
    | Uint16Array
    | Int8Array
    | Uint8Array
    | Uint8ClampedArray;
"#;

const TYPED_ARRAYS: [&str; 9] = [
    "Float64Array",
    "Float32Array",
    "Int32Array",
    "Uint32Array",
    "Int16Array",
    "Uint16Array",
    "Int8Array",
    "Uint8Array",
    "Uint8ClampedArray",
];

fn to_js(failure: Failure) -> JsValue {
    let error = Error::new(&failure.message());
    error.set_name("NonficError");
    let target: &JsValue = error.as_ref();
    let _ = Reflect::set(target, &"kind".into(), &failure.kind().into());
    for (name, value) in failure.fields() {
        let _ = Reflect::set(target, &name.into(), &value.into());
    }
    error.into()
}

fn bad(argument: &'static str, position: Option<usize>, expected: &'static str) -> JsValue {
    to_js(Failure::BadArgument {
        argument,
        position,
        expected,
    })
}

/// Copies an array of numbers once. Typed arrays of any numeric kind are
/// recognised by their tag, so ones from another realm work too, and every
/// entry of a plain array must be a number.
fn numbers(value: &JsValue, argument: &'static str) -> Result<Vec<f64>, JsValue> {
    if ArrayBuffer::is_view(value) {
        let tag = Reflect::get(value, &Symbol::to_string_tag())
            .ok()
            .and_then(|tag| tag.as_string());
        if tag.is_some_and(|tag| TYPED_ARRAYS.contains(&tag.as_str())) {
            return Ok(value.unchecked_ref::<Float64Array>().to_vec());
        }
    } else if Array::is_array(value) {
        let copy = copy_numbers(value.unchecked_ref::<Array>());
        return match copy.dyn_into::<Float64Array>() {
            Ok(numbers) => Ok(numbers.to_vec()),
            Err(position) => {
                let position = position.as_f64().map(|position| position as usize);
                Err(bad(argument, position, "a number"))
            }
        };
    }
    Err(bad(argument, None, "an array of numbers"))
}

fn number(value: &JsValue, argument: &'static str) -> Result<f64, JsValue> {
    value
        .as_f64()
        .ok_or_else(|| bad(argument, None, "a number"))
}

/// Collects the columns of a [`WasmDataset`].
#[wasm_bindgen(js_name = DatasetBuilder)]
pub struct WasmBuilder {
    x: Vec<f64>,
    series: Vec<(Vec<f64>, Interpolation)>,
}

#[wasm_bindgen(js_class = DatasetBuilder)]
impl WasmBuilder {
    /// Starts a dataset from its x values, which are copied once.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] x: &JsValue,
    ) -> Result<WasmBuilder, JsValue> {
        Ok(Self {
            x: numbers(x, "x")?,
            series: Vec::new(),
        })
    }

    /// Adds a series with one value per row, copied once. NaN marks a missing
    /// value. `interpolation` is 0 for linear and 1 for step after.
    #[wasm_bindgen(js_name = addSeries)]
    pub fn add_series(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] values: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] interpolation_code: &JsValue,
    ) -> Result<(), JsValue> {
        let values = numbers(values, "values")?;
        let code = number(interpolation_code, "interpolation")?;
        let interpolation = interpolation(code).map_err(to_js)?;
        self.series.push((values, interpolation));
        Ok(())
    }

    /// Validates the columns and returns the dataset. The builder is consumed.
    pub fn build(self) -> Result<WasmDataset, JsValue> {
        let engine = Engine::new(self.x, self.series).map_err(to_js)?;
        Ok(WasmDataset { engine })
    }
}

/// Synchronized series that share one x axis.
#[wasm_bindgen(js_name = Dataset)]
pub struct WasmDataset {
    engine: Engine,
}

#[wasm_bindgen(js_class = Dataset)]
impl WasmDataset {
    /// The number of rows.
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> usize {
        self.engine.rows()
    }

    /// The number of series.
    #[wasm_bindgen(getter, js_name = seriesCount)]
    pub fn series_count(&self) -> usize {
        self.engine.series_count()
    }

    /// Selects the rows to draw. `above` holds pairs of series indices, the
    /// upper series first. `range` is empty or `[start, end]`. Indices and
    /// `maxPoints` must be whole numbers from 0 to 4294967295. Without
    /// `maxPoints` (`undefined` or `null`), only the rows that must be kept
    /// are returned. Returns `{ indices, reasons, protected, budgetExceeded }`
    /// where `reasons` holds one entry per index: a bit set with one bit for
    /// every reason that row is kept, so several bits can be set.
    // Flat arguments avoid building an options object for every call of a pan
    // or zoom loop.
    #[allow(clippy::too_many_arguments)]
    pub fn sample(
        &self,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] above: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] changes: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] extrema: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] rows: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "NumberArray")] range: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | null | undefined")] max_points: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "boolean")] expand: &JsValue,
    ) -> Result<JsValue, JsValue> {
        let (above, changes, extrema) = (
            numbers(above, "above")?,
            numbers(changes, "changes")?,
            numbers(extrema, "extrema")?,
        );
        let (rows, range) = (numbers(rows, "rows")?, numbers(range, "range")?);
        let max_points = if max_points.is_null() || max_points.is_undefined() {
            None
        } else {
            Some(number(max_points, "maxPoints")?)
        };
        let expand = expand
            .as_bool()
            .ok_or_else(|| bad("expand", None, "a boolean"))?;

        let request = Request {
            above: &above,
            changes: &changes,
            extrema: &extrema,
            rows: &rows,
            range: &range,
            max_points,
            expand,
        };
        let sampled = self.engine.sample(&request).map_err(to_js)?;

        let result = Object::new();
        let set = |name: &str, value: &JsValue| {
            let _ = Reflect::set(&result, &name.into(), value);
        };
        set("indices", &Uint32Array::from(sampled.indices.as_slice()));
        set("reasons", &Uint16Array::from(sampled.reasons.as_slice()));
        set("protected", &sampled.protected.into());
        set("budgetExceeded", &sampled.budget_exceeded.into());
        Ok(result.into())
    }
}
