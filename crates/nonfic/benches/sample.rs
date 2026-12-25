use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use nonfic::{
    Dataset,
    Interpolation::{Linear, StepAfter},
    Overflow, SampleOptions, SeriesId,
};

const SIZES: [usize; 3] = [10_000, 100_000, 500_000];
const BUDGET: usize = 1_200;

struct Route {
    x: Vec<f64>,
    speed: Vec<f64>,
    limit: Vec<f64>,
}

#[derive(Clone, Copy)]
enum Shape {
    Smooth,
    Noisy,
    EventDense,
}

impl Shape {
    const ALL: [(&'static str, Self); 3] = [
        ("smooth", Self::Smooth),
        ("noisy", Self::Noisy),
        ("event_dense", Self::EventDense),
    ];
}

struct Lcg(u64);

impl Lcg {
    fn next_unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn route(rows: usize, shape: Shape) -> Route {
    let mut random = Lcg(0x5eed);
    let x: Vec<f64> = (0..rows).map(|row| row as f64).collect();
    let limit: Vec<f64> = (0..rows)
        .map(|row| 60.0 + 20.0 * ((row * 8 / rows) % 4) as f64)
        .collect();
    let speed = (0..rows)
        .map(|row| {
            let wave = 70.0 + 20.0 * (row as f64 / rows as f64 * 12.0 * std::f64::consts::PI).sin();
            match shape {
                Shape::Smooth => wave,
                Shape::Noisy => wave + 6.0 * (random.next_unit() - 0.5),
                Shape::EventDense => limit[row] + if row % 4 < 2 { -0.1 } else { 0.1 },
            }
        })
        .collect();
    Route { x, speed, limit }
}

fn dataset(route: &Route) -> (Dataset<'_>, SeriesId, SeriesId) {
    let mut data = Dataset::new(&route.x).unwrap();
    let speed = data.add_series(&route.speed, Linear).unwrap();
    let limit = data.add_series(&route.limit, StepAfter).unwrap();
    (data, speed, limit)
}

fn options(speed: SeriesId, limit: SeriesId) -> SampleOptions {
    SampleOptions::new()
        .preserve_above(speed, limit)
        .preserve_changes(limit)
        .preserve_extrema(speed)
        .max_points(BUDGET)
        .overflow(Overflow::Expand)
}

fn construct(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("construct");
    for rows in SIZES {
        let route = route(rows, Shape::Noisy);
        group.throughput(Throughput::Elements(rows as u64));
        group.bench_with_input(BenchmarkId::from_parameter(rows), &route, |bench, route| {
            bench.iter(|| black_box(dataset(route)));
        });
    }
    group.finish();
}

fn sample(criterion: &mut Criterion) {
    for (name, shape) in Shape::ALL {
        let mut group = criterion.benchmark_group(format!("sample/{name}"));
        for rows in SIZES {
            let route = route(rows, shape);
            let (data, speed, limit) = dataset(&route);
            let options = options(speed, limit);
            group.throughput(Throughput::Elements(rows as u64));
            group.bench_function(BenchmarkId::from_parameter(rows), |bench| {
                bench.iter(|| black_box(data.sample(&options).unwrap()));
            });
        }
        group.finish();
    }
}

fn fill(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("fill/noisy");
    for rows in SIZES {
        let route = route(rows, Shape::Noisy);
        let (data, _, _) = dataset(&route);
        let options = SampleOptions::new().max_points(BUDGET);
        group.throughput(Throughput::Elements(rows as u64));
        group.bench_function(BenchmarkId::from_parameter(rows), |bench| {
            bench.iter(|| black_box(data.sample(&options).unwrap()));
        });
    }
    group.finish();
}

fn viewport(criterion: &mut Criterion) {
    let rows = 500_000;
    let route = route(rows, Shape::Noisy);
    let (data, speed, limit) = dataset(&route);
    let base = options(speed, limit);
    let width = rows as f64 / 10.0;
    let windows: Vec<SampleOptions> = (0..20)
        .map(|step| {
            let start = step as f64 * (rows as f64 - width) / 19.0;
            base.clone().x_range(start, start + width)
        })
        .collect();

    let mut group = criterion.benchmark_group("viewport/noisy");
    group.throughput(Throughput::Elements(rows as u64 / 10));
    group.bench_function("500000", |bench| {
        let mut next = 0;
        bench.iter(|| {
            next = (next + 1) % windows.len();
            black_box(data.sample(&windows[next]).unwrap())
        });
    });
    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default().sample_size(20);
    targets = construct, sample, fill, viewport
}
criterion_main!(benches);
