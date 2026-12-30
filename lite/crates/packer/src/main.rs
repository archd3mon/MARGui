mod bin_io;
mod pack_graph;
mod pack_search;
mod pack_timetable;

use bin_io::{write_versioned_asset, WrittenAsset};
use pack_graph::{build_graph_geom_transfers, GraphStats, TransferStats};
use pack_search::{build_search_bin, SearchStats};
use pack_timetable::{build_timetable, TimetableStats};
use serde::Serialize;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Serialize)]
struct AssetMeta {
    file: String,
    sha8: String,
    raw_bytes: usize,
    gzip_bytes: usize,
    lazy: bool,
}

#[derive(Serialize)]
struct Manifest {
    version: u32,
    assets: BTreeMap<String, AssetMeta>,
    totals: TotalsMeta,
    graph: GraphStats,
    transfers: TransferStats,
    timetable: TimetableStats,
    search: SearchStats,
    core_strings: usize,
}

#[derive(Serialize)]
struct TotalsMeta {
    core_raw_bytes: usize,
    core_gzip_bytes: usize,
    all_raw_bytes: usize,
    all_gzip_bytes: usize,
}

fn parse_arg(args: &[String], flag: &str) -> Result<PathBuf, String> {
    let pos = args
        .iter()
        .position(|a| a == flag)
        .ok_or_else(|| format!("missing required flag {flag}"))?;
    let val = args
        .get(pos + 1)
        .ok_or_else(|| format!("missing value for {flag}"))?;
    Ok(PathBuf::from(val))
}

fn fmt_kb(bytes: usize) -> String {
    format!("{:.1} KB", bytes as f64 / 1024.0)
}

fn fmt_mb(bytes: usize) -> String {
    format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn run() -> Result<(), String> {
    let t0 = Instant::now();
    let args: Vec<String> = env::args().collect();
    let src_root = parse_arg(&args, "--src-root")?;
    let stage_dir = parse_arg(&args, "--stage-dir")?;
    let out_dir = parse_arg(&args, "--out-dir")?;

    let gtfs_dir = src_root.join("pump/data/gtfs");
    let processed_dir = src_root.join("pump/data/processed");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    // Clear stale .bin files so reruns never accumulate old hashes
    for entry in fs::read_dir(&out_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) == Some("bin") {
            let _ = fs::remove_file(p);
        }
    }

    println!("[1/3] Packing graph, geometry, and precomputing 300 m road-graph transfers...");
    let pg = build_graph_geom_transfers(&stage_dir)?;
    println!(
        "      nodes={} edges={} (dedup from {} road + {} walk) polylines={} transfers={}",
        pg.graph_stats.node_count,
        pg.graph_stats.dedup_edges,
        pg.graph_stats.raw_road_edges,
        pg.graph_stats.raw_walk_edges,
        pg.graph_stats.unique_polylines,
        pg.transfer_stats.total_directed_transfers
    );

    println!("[2/3] Packing GTFS + metro timetable (asserting single-profile property)...");
    let pt = build_timetable(
        &gtfs_dir,
        &stage_dir,
        &processed_dir,
        &pg.stops,
        &pg.gtfs_stop_to_idx,
        &pg.metro_id_to_idx,
        &pg.metro_edges,
    )?;
    println!(
        "      gtfs_trips={} stop_times={} patterns={} (+{} metro) single_profile=OK zero_dwell=OK",
        pt.stats.gtfs_trips,
        pt.stats.gtfs_stop_times_rows,
        pt.stats.gtfs_unique_patterns,
        pt.stats.metro_patterns
    );

    println!("[3/3] Packing lazy search index...");
    let (search_bin, search_stats) =
        build_search_bin(&stage_dir, &processed_dir, &pt.gtfs_stop_places)?;
    println!(
        "      raw_places={} deduped={} unique_strings={}",
        search_stats.raw_total, search_stats.deduped_total, search_stats.unique_strings
    );

    let written: Vec<(WrittenAsset, bool)> = vec![
        (write_versioned_asset(&out_dir, "graph", &pg.graph_bin)?, false),
        (write_versioned_asset(&out_dir, "geom", &pg.geom_bin)?, false),
        (write_versioned_asset(&out_dir, "timetable", &pt.timetable_bin)?, false),
        (write_versioned_asset(&out_dir, "transfers", &pg.transfers_bin)?, false),
        (write_versioned_asset(&out_dir, "strings", &pt.strings_bin)?, false),
        (write_versioned_asset(&out_dir, "search", &search_bin)?, true),
    ];

    let mut assets = BTreeMap::new();
    let mut core_raw = 0usize;
    let mut core_gz = 0usize;
    let mut all_raw = 0usize;
    let mut all_gz = 0usize;

    println!("\n=== Marg Lite Packed Asset Size Report ===");
    println!(
        "{:<26} {:>12} {:>12} {:>7}",
        "Asset", "Raw", "Gzip-9", "Lazy"
    );
    println!("{}", "-".repeat(60));
    for (a, lazy) in &written {
        println!(
            "{:<26} {:>12} {:>12} {:>7}",
            a.filename,
            fmt_kb(a.raw_bytes),
            fmt_kb(a.gzip_bytes),
            if *lazy { "yes" } else { "no" }
        );
        all_raw += a.raw_bytes;
        all_gz += a.gzip_bytes;
        if !*lazy {
            core_raw += a.raw_bytes;
            core_gz += a.gzip_bytes;
        }
        assets.insert(
            a.logical_name.clone(),
            AssetMeta {
                file: a.filename.clone(),
                sha8: a.sha8.clone(),
                raw_bytes: a.raw_bytes,
                gzip_bytes: a.gzip_bytes,
                lazy: *lazy,
            },
        );
    }
    println!("{}", "-".repeat(60));
    println!(
        "{:<26} {:>12} {:>12}",
        "CORE (initial load)",
        fmt_mb(core_raw),
        fmt_mb(core_gz)
    );
    println!(
        "{:<26} {:>12} {:>12}",
        "ALL (incl. lazy search)",
        fmt_mb(all_raw),
        fmt_mb(all_gz)
    );

    let manifest = Manifest {
        version: 1,
        assets,
        totals: TotalsMeta {
            core_raw_bytes: core_raw,
            core_gzip_bytes: core_gz,
            all_raw_bytes: all_raw,
            all_gzip_bytes: all_gz,
        },
        graph: pg.graph_stats,
        transfers: pg.transfer_stats,
        timetable: pt.stats,
        search: search_stats,
        core_strings: pt.core_string_count,
    };

    let meta_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    let meta_path = out_dir.join("meta.json");
    fs::write(&meta_path, meta_json).map_err(|e| e.to_string())?;

    println!(
        "\nWrote {} + 6 versioned assets in {:.2}s",
        meta_path.display(),
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}
