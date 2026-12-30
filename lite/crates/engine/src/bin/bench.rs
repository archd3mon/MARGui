use marg_engine::{MargEngine, ModePreferences, Point, RouteRequest};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Deserialize)]
struct Manifest {
    assets: BTreeMap<String, AssetEntry>,
}

#[derive(Deserialize)]
struct AssetEntry {
    file: String,
}

fn read_proc_kb(key: &str) -> Option<usize> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn fmt_rss(label: &str) {
    let rss = read_proc_kb("VmRSS:").unwrap_or(0) as f64 / 1024.0;
    let hwm = read_proc_kb("VmHWM:").unwrap_or(0) as f64 / 1024.0;
    println!("  mem [{label:<20}] VmRSS={rss:6.2} MB  PeakVmHWM={hwm:6.2} MB");
}

// Deterministic xorshift64 PRNG so benchmark is 100% reproducible
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir = args
        .iter()
        .position(|a| a == "--data-dir")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/out"));
    let pairs_count: usize = args
        .iter()
        .position(|a| a == "--pairs")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);

    let meta_raw = fs::read_to_string(data_dir.join("meta.json")).expect("read meta.json");
    let meta: Manifest = serde_json::from_str(&meta_raw).expect("parse meta.json");

    println!("=== Marg Lite Engine Benchmark ===");
    fmt_rss("before load");

    let t0 = Instant::now();
    let graph_b = fs::read(data_dir.join(&meta.assets["graph"].file)).expect("read graph");
    let geom_b = fs::read(data_dir.join(&meta.assets["geom"].file)).expect("read geom");
    let tt_b = fs::read(data_dir.join(&meta.assets["timetable"].file)).expect("read timetable");
    let tr_b = fs::read(data_dir.join(&meta.assets["transfers"].file)).expect("read transfers");
    let str_b = fs::read(data_dir.join(&meta.assets["strings"].file)).expect("read strings");
    let mut eng =
        MargEngine::load_core(&graph_b, &geom_b, &tt_b, &tr_b, &str_b).expect("load core engine");
    drop((graph_b, geom_b, tt_b, tr_b, str_b));
    let core_load_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("Core load time: {core_load_ms:.2} ms");
    fmt_rss("after core load");

    let ts = Instant::now();
    let search_b = fs::read(data_dir.join(&meta.assets["search"].file)).expect("read search");
    let place_count = eng.load_search(&search_b).expect("load search");
    drop(search_b);
    let search_load_ms = ts.elapsed().as_secs_f64() * 1000.0;
    println!("Search load time: {search_load_ms:.2} ms ({place_count} places)");
    fmt_rss("after search load");

    // Quick search latency check
    let qs0 = Instant::now();
    let hits = eng.search_places("Swargate", 5);
    let qsearch_ms = qs0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Search('Swargate') -> {} hits in {qsearch_ms:.2} ms (top: {})",
        hits.len(),
        hits.first().map(|h| h.display_name.as_str()).unwrap_or("-")
    );

    // Pick 200 reproducible OD pairs from connected stops inside the Pune core bbox
    let mut rng = Rng(0x5EED_CAFE_BABE_1234);
    let stop_count = eng.router.timetable.stop_count;
    let road_n = eng.router.graph.road_node_count as u32;
    let connected_stops: Vec<u16> = (0..stop_count as u16)
        .filter(|&s| {
            let n = (road_n + s as u32) as usize;
            eng.router.graph.offsets[n] != eng.router.graph.offsets[n + 1]
        })
        .collect();
    println!(
        "Connected transit stops for sampling: {} / {}",
        connected_stops.len(),
        stop_count
    );

    let mut timings_ms = Vec::with_capacity(pairs_count);
    let mut transit_ok = 0usize;
    let mut walk_only = 0usize;
    let mut empty = 0usize;
    let mut total_options = 0usize;
    let mut metro_used = 0usize;
    let mut xfer_hist = [0usize; 6];
    let mut sample_logged = 0usize;

    let dep_choices = [
        8 * 3600 + 1800,  // 08:30
        9 * 3600 + 1230,  // 09:20:30
        11 * 3600 + 45,   // 11:00:45
        14 * 3600 + 900,  // 14:15
        18 * 3600 + 2100, // 18:35
        21 * 3600 + 600,  // 21:10
    ];

    for i in 0..pairs_count {
        let sa = connected_stops[rng.gen_range(connected_stops.len())];
        let mut sb = connected_stops[rng.gen_range(connected_stops.len())];
        while sb == sa {
            sb = connected_stops[rng.gen_range(connected_stops.len())];
        }
        let na = road_n + sa as u32;
        let nb = road_n + sb as u32;
        let req = RouteRequest {
            source: Point {
                lat: eng.router.graph.node_lat(na),
                lng: eng.router.graph.node_lon(na),
            },
            destination: Point {
                lat: eng.router.graph.node_lat(nb),
                lng: eng.router.graph.node_lon(nb),
            },
            departure_time_sec: Some(dep_choices[rng.gen_range(dep_choices.len())]),
            mode_preferences: ModePreferences::default(),
        };

        let qt0 = Instant::now();
        let resp = eng.route(&req);
        let dt_ms = qt0.elapsed().as_secs_f64() * 1000.0;
        timings_ms.push(dt_ms);

        if i == 49 {
            fmt_rss("after 50 queries");
        }

        if resp.routes.is_empty() {
            empty += 1;
        } else {
            total_options += resp.routes.len();
            let top = &resp.routes[0];
            if top.route_type == "walk" {
                walk_only += 1;
            } else {
                transit_ok += 1;
                if resp.routes.iter().any(|r| r.uses_metro) {
                    metro_used += 1;
                }
                let x = (top.transfers as usize).min(5);
                xfer_hist[x] += 1;
            }
            if sample_logged < 3 && top.route_type != "walk" {
                let legs_desc: Vec<String> = top
                    .legs
                    .iter()
                    .map(|l| {
                        if l.mode == "walk" {
                            format!("walk({:.0}m)", l.length_m)
                        } else {
                            format!("{}[{}]({}m)", l.mode, l.line, l.duration_mins)
                        }
                    })
                    .collect();
                println!(
                    "  sample[{i}]: {} opts, top={} {}min xfer={} walk={}m | {}",
                    resp.routes.len(),
                    top.route_type,
                    top.total_time_mins,
                    top.transfers,
                    top.total_walk_m,
                    legs_desc.join(" -> ")
                );
                sample_logged += 1;
            }
        }
    }

    fmt_rss("after 200 queries");
    timings_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = timings_ms.iter().sum::<f64>() / timings_ms.len() as f64;
    let p50 = percentile(&timings_ms, 0.50);
    let p95 = percentile(&timings_ms, 0.95);
    let p99 = percentile(&timings_ms, 0.99);
    let max = *timings_ms.last().unwrap();

    println!("\n=== Query Latency ({pairs_count} random OD pairs, native release) ===");
    println!("  mean = {mean:.2} ms | p50 = {p50:.2} ms | p95 = {p95:.2} ms | p99 = {p99:.2} ms | max = {max:.2} ms");
    println!(
        "  results: transit={transit_ok} walk_fallback={walk_only} empty={empty} | avg_opts={:.2} | metro_in_top4={metro_used}",
        total_options as f64 / (pairs_count - empty).max(1) as f64
    );
    println!("  top-route transfers histogram (0..5+): {:?}", xfer_hist);
}
