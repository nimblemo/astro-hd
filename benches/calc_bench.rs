use astro_hd::calc::build_chart;
use astro_hd::scenario::{ContentNeeds, DetailLevel, Scenario, ScenarioSet};
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_build_chart_basic(c: &mut Criterion) {
    let set = ScenarioSet::new([
        Scenario::Core,
        Scenario::Centers,
        Scenario::Channels,
        Scenario::Planets,
        Scenario::Relationships,
    ]);
    let needs = ContentNeeds::for_output(&set, DetailLevel::Compact);

    c.bench_function("build_chart_basic", |b| {
        b.iter(|| {
            build_chart(
                black_box(1990),
                black_box(5),
                black_box(15),
                black_box(14),
                black_box(30),
                black_box(3.0),
                black_box(needs), // compact topic
                black_box("ru"),
            )
        })
    });
}

fn bench_build_chart_full(c: &mut Criterion) {
    c.bench_function("build_chart_full", |b| {
        b.iter(|| {
            build_chart(
                black_box(1990),
                black_box(5),
                black_box(15),
                black_box(14),
                black_box(30),
                black_box(3.0),
                black_box(ContentNeeds::full()), // full descriptions
                black_box("ru"),
            )
        })
    });
}

criterion_group!(benches, bench_build_chart_basic, bench_build_chart_full);
criterion_main!(benches);
