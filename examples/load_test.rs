use astro_hd::calc::build_chart;
use astro_hd::scenario::{builtin_preset, ContentNeeds};
use rayon::prelude::*;
use std::time::Instant;

fn main() {
    println!("Starting parallel load test (10,000 chart calculations)...");

    let count = 10_000;
    let start = Instant::now();

    let (detail, set) = builtin_preset("short").expect("short preset is built-in");
    let needs = ContentNeeds::for_output(&set, detail); // short preset (faster)

    // Parallel processing with Rayon
    let results: Vec<_> = (0..count)
        .into_par_iter()
        .map(|_| build_chart(1990, 5, 15, 14, 30, 3.0, needs, "ru"))
        .collect();

    let duration = start.elapsed();
    let charts_per_sec = count as f64 / duration.as_secs_f64();

    println!("--------------------------------------------------");
    println!("Processed {} charts in {:?}", results.len(), duration);
    println!("Average time per chart: {:?}", duration / count as u32);
    println!("Throughput: {:.2} charts/sec", charts_per_sec);
    println!("--------------------------------------------------");
}
