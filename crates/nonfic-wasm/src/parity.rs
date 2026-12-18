use std::collections::BTreeMap;

use crate::engine::{Engine, Failure, Request, interpolation};
use serde::Deserialize;

const FIXTURES: &str = include_str!("../tests/fixtures/parity.json");

// Written out here, apart from the code under test, because JavaScript
// callers depend on these exact values.
const REASON_BITS: [(&str, u16); 9] = [
    ("edge", 1),
    ("boundary", 2),
    ("gap", 4),
    ("change", 8),
    ("crossing", 16),
    ("peak", 32),
    ("requested", 64),
    ("extremum", 128),
    ("fill", 256),
];

#[derive(Deserialize)]
struct Case {
    name: String,
    x: Vec<f64>,
    series: Vec<Column>,
    request: Options,
    expected: Expected,
}

#[derive(Deserialize)]
struct Column {
    values: Vec<Option<f64>>,
    interpolation: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    above: Vec<f64>,
    changes: Vec<f64>,
    extrema: Vec<f64>,
    rows: Vec<f64>,
    range: Vec<f64>,
    max_points: Option<f64>,
    expand: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Expected {
    Error {
        error: BTreeMap<String, serde_json::Value>,
    },
    Selection(Box<Selected>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Selected {
    indices: Vec<u32>,
    reasons: Vec<Vec<String>>,
    protected: u32,
    budget_exceeded: bool,
}

fn bits(names: &[String]) -> u16 {
    names.iter().fold(0, |bits, name| {
        let (_, bit) = REASON_BITS
            .iter()
            .find(|(known, _)| known == name)
            .unwrap_or_else(|| panic!("unknown reason {name}"));
        bits | bit
    })
}

fn failure_fields(failure: &Failure) -> BTreeMap<String, f64> {
    failure
        .fields()
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

#[test]
fn every_fixture_matches() {
    let cases: Vec<Case> = serde_json::from_str(FIXTURES).unwrap();
    assert!(!cases.is_empty());

    for case in cases {
        let series: Vec<_> = case
            .series
            .iter()
            .map(|column| {
                let values = column
                    .values
                    .iter()
                    .map(|value| value.unwrap_or(f64::NAN))
                    .collect();
                let code = match column.interpolation.as_str() {
                    "linear" => 0.0,
                    "stepAfter" => 1.0,
                    other => panic!("{}: unknown interpolation {other}", case.name),
                };
                (values, interpolation(code).unwrap())
            })
            .collect();
        let options = &case.request;
        let request = Request {
            above: &options.above,
            changes: &options.changes,
            extrema: &options.extrema,
            rows: &options.rows,
            range: &options.range,
            max_points: options.max_points,
            expand: options.expand,
        };

        let outcome =
            Engine::new(case.x.clone(), series).and_then(|engine| engine.sample(&request));
        match (&case.expected, outcome) {
            (Expected::Selection(expected), Ok(sampled)) => {
                assert_eq!(sampled.indices, expected.indices, "{}", case.name);
                let expected_bits: Vec<u16> = expected.reasons.iter().map(|r| bits(r)).collect();
                assert_eq!(sampled.reasons, expected_bits, "{}", case.name);
                assert_eq!(sampled.protected, expected.protected, "{}", case.name);
                assert_eq!(
                    sampled.budget_exceeded, expected.budget_exceeded,
                    "{}",
                    case.name
                );
            }
            (Expected::Error { error }, Err(failure)) => {
                assert_eq!(
                    error["kind"].as_str(),
                    Some(failure.kind()),
                    "{}",
                    case.name
                );
                let expected_fields: BTreeMap<String, f64> = error
                    .iter()
                    .filter(|(name, _)| *name != "kind")
                    .map(|(name, value)| (name.clone(), value.as_f64().unwrap()))
                    .collect();
                assert_eq!(expected_fields, failure_fields(&failure), "{}", case.name);
            }
            (Expected::Selection(_), Err(failure)) => {
                panic!("{}: unexpected error {}", case.name, failure.message())
            }
            (Expected::Error { .. }, Ok(_)) => {
                panic!("{}: expected an error", case.name)
            }
        }
    }
}

fn engine() -> Engine {
    let series = vec![(vec![1.0, 2.0, 3.0], interpolation(0.0).unwrap())];
    Engine::new(vec![0.0, 1.0, 2.0], series).unwrap()
}

fn rejected(request: Request) -> Failure {
    match engine().sample(&request) {
        Err(failure) => failure,
        Ok(_) => panic!("expected a rejection"),
    }
}

#[test]
fn whole_number_arguments_are_checked_at_both_ends_of_the_range() {
    let accepted = |request: Request| engine().sample(&request).map(|_| ());

    // 4294967295 is the largest value that fits; one more wraps to 0.
    let last = Request {
        rows: &[4_294_967_295.0],
        ..Request::default()
    };
    assert_eq!(
        accepted(last),
        Err(Failure::Nonfic {
            error: nonfic::Error::RowOutOfRange { row: 4_294_967_295 },
            series: None
        })
    );
    let wrapped = Request {
        rows: &[4_294_967_296.0],
        ..Request::default()
    };
    assert_eq!(rejected(wrapped).kind(), "NotAnInteger");

    let zero = Request {
        max_points: Some(0.0),
        ..Request::default()
    };
    assert_eq!(rejected(zero).kind(), "BudgetTooSmall");
    for value in [-1.0, 4_294_967_296.0, 1.5, f64::NAN, f64::INFINITY] {
        let request = Request {
            max_points: Some(value),
            ..Request::default()
        };
        assert_eq!(rejected(request).kind(), "NotAnInteger", "{value}");
    }

    for value in [1.5, -1.0, f64::NAN] {
        let changes = [value];
        let request = Request {
            changes: &changes,
            ..Request::default()
        };
        let failure = rejected(request);
        assert_eq!(failure.kind(), "NotAnInteger");
        assert_eq!(failure.fields().len(), 2);
    }
    let fine = Request {
        changes: &[0.0],
        extrema: &[0.0],
        rows: &[2.0],
        max_points: Some(3.0),
        ..Request::default()
    };
    assert!(accepted(fine).is_ok());
}

#[test]
fn only_zero_and_one_are_interpolations() {
    assert!(interpolation(0.0).is_ok());
    assert!(interpolation(1.0).is_ok());
    for code in [2.0, 256.0, -1.0, 0.5, f64::NAN] {
        assert_eq!(
            interpolation(code).unwrap_err().kind(),
            "UnknownInterpolation",
            "{code}"
        );
    }
}
