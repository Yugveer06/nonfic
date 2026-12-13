//! An independent model of what a chart draws from a subset of rows.

/// A value as an exact fraction `num / den` with `den > 0`, so comparisons of
/// small integer inputs can't turn a touch into a crossing through rounding.
#[derive(Clone, Copy, Debug)]
pub struct Fraction {
    pub num: f64,
    pub den: f64,
}

/// The linearly interpolated value at `x[t]` of the line through the kept rows.
/// `kept` must be sorted and include the first and last row.
pub fn linear_at(x: &[f64], y: &[f64], kept: &[usize], t: usize) -> Fraction {
    let right = kept.partition_point(|&k| k < t);
    if kept[right] == t {
        return Fraction {
            num: y[t],
            den: 1.0,
        };
    }
    let (l, r) = (kept[right - 1], kept[right]);
    Fraction {
        num: y[l] * (x[r] - x[t]) + y[r] * (x[t] - x[l]),
        den: x[r] - x[l],
    }
}

/// Whether the drawn line of `a` rises above the drawn line of `b` anywhere.
/// Both lines are linear between the union of their kept rows, so checking
/// every original row is enough.
pub fn rises_above(x: &[f64], a: &[f64], a_kept: &[usize], b: &[f64], b_kept: &[usize]) -> bool {
    (0..x.len()).any(|t| {
        let (u, w) = (linear_at(x, a, a_kept, t), linear_at(x, b, b_kept, t));
        u.num * w.den > w.num * u.den
    })
}
