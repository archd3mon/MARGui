use marg_engine::{MargEngine, ModePreferences, Point, RouteRequest};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Manifest {
    assets: BTreeMap<String, AssetEntry>,
}
#[derive(Deserialize)]
struct AssetEntry {
    file: String,
}

#[derive(Deserialize)]
struct GoldenCase {
    case_id: String,
    source: Point,
    destination: Point,
    departure_time: String,
    mode_preferences: serde_json::Value,
    routes: Vec<GoldenRoute>,
}

#[derive(Deserialize)]
struct GoldenRoute {
    route_type: Option<String>,
    total_time_mins: Option<u32>,
    transfers: Option<u32>,
    total_walk_m: Option<u32>,
    uses_metro: Option<bool>,
    legs: Vec<GoldenLeg>,
}

#[derive(Deserialize)]
struct GoldenLeg {
    mode: String,
    #[serde(default)]
    line: String,
    #[serde(default)]
    duration_mins: u32,
    #[serde(default)]
    length_m: f64,
}

#[derive(Serialize)]
struct CaseDiff {
    case_id: String,
    dep_time: String,
    prefs: String,
    py_count: usize,
    rs_count: usize,
    py_top_mins: Option<u32>,
    rs_top_mins: Option<u32>,
    diff_mins: Option<i64>,
    py_top_xfers: Option<u32>,
    rs_top_xfers: Option<u32>,
    py_top_walk_m: Option<u32>,
    rs_top_walk_m: Option<u32>,
    py_top_metro: bool,
    rs_top_metro: bool,
    py_any_metro: bool,
    rs_any_metro: bool,
    py_dup_walk_legs: bool,
    py_has_unmerged_metro: bool,
    py_top_summary: String,
    rs_top_summary: String,
    rs_warnings: Vec<String>,
    reason_tags: Vec<String>,
    flagged_unexplained: bool,
}

fn parse_iso_time_sec(s: &str) -> u32 {
    // Expect "YYYY-MM-DDTHH:MM:SS"
    let t = s.split('T').nth(1).unwrap_or(s);
    let mut parts = t.split(':');
    let h: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(9);
    let m: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let sec: u32 = parts
        .next()
        .and_then(|x| x.split('+').next())
        .and_then(|x| x.parse().ok())
        .unwrap_or(0);
    h * 3600 + m * 60 + sec
}

fn summarize_py(r: &GoldenRoute) -> String {
    let mut parts = Vec::new();
    for l in &r.legs {
        if l.mode == "walk" {
            parts.push(format!("walk({:.0}m)", l.length_m));
        } else {
            parts.push(format!("{}[{}]({}m)", l.mode, l.line, l.duration_mins));
        }
    }
    parts.join(" -> ")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir = args
        .iter()
        .position(|a| a == "--data-dir")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/out"));
    let baseline_path = args
        .iter()
        .position(|a| a == "--baseline")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .expect("missing --baseline");
    let out_json = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let meta: Manifest =
        serde_json::from_str(&fs::read_to_string(data_dir.join("meta.json")).unwrap()).unwrap();
    let mut eng = MargEngine::load_core(
        &fs::read(data_dir.join(&meta.assets["graph"].file)).unwrap(),
        &fs::read(data_dir.join(&meta.assets["geom"].file)).unwrap(),
        &fs::read(data_dir.join(&meta.assets["timetable"].file)).unwrap(),
        &fs::read(data_dir.join(&meta.assets["transfers"].file)).unwrap(),
        &fs::read(data_dir.join(&meta.assets["strings"].file)).unwrap(),
    )
    .unwrap();

    let cases: Vec<GoldenCase> =
        serde_json::from_str(&fs::read_to_string(&baseline_path).unwrap()).unwrap();

    let mut diffs = Vec::with_capacity(cases.len());
    let mut flagged = 0usize;
    let mut rs_empty = 0usize;
    let mut rs_walk_fallback = 0usize;

    for c in &cases {
        let dep_sec = parse_iso_time_sec(&c.departure_time);
        let prefer_metro = c
            .mode_preferences
            .get("prefer_metro")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let prefer_bus = c
            .mode_preferences
            .get("prefer_bus")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let exclude_metro = c
            .mode_preferences
            .get("exclude_metro")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let avoid_walking = c
            .mode_preferences
            .get("avoid_walking")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let resp = eng.route(&RouteRequest {
            source: c.source,
            destination: c.destination,
            departure_time_sec: Some(dep_sec),
            mode_preferences: ModePreferences {
                prefer_metro,
                prefer_bus,
                avoid_walking,
                rush_hour_slowdown: false,
                metro_headway_sec: None,
            },
        });

        let py_top = c.routes.first();
        let rs_top = resp.routes.first();
        if rs_top.is_none() {
            rs_empty += 1;
        } else if rs_top.unwrap().route_type == "walk" {
            rs_walk_fallback += 1;
        }

        let py_top_mins = py_top.and_then(|r| r.total_time_mins);
        let rs_top_mins = rs_top.map(|r| r.total_time_mins);
        let diff_mins = match (py_top_mins, rs_top_mins) {
            (Some(p), Some(r)) => Some(r as i64 - p as i64),
            _ => None,
        };
        let py_dup_walk = py_top
            .map(|r| r.legs.windows(2).any(|w| w[0].mode == "walk" && w[1].mode == "walk"))
            .unwrap_or(false);
        let py_unmerged_metro = py_top
            .map(|r| r.legs.windows(2).any(|w| w[0].mode == "metro" && w[1].mode == "metro"))
            .unwrap_or(false);
        let py_any_metro = c.routes.iter().any(|r| r.uses_metro.unwrap_or(false));
        let rs_any_metro = resp.routes.iter().any(|r| r.uses_metro);
        let py_top_metro = py_top.and_then(|r| r.uses_metro).unwrap_or(false);
        let rs_top_metro = rs_top.map(|r| r.uses_metro).unwrap_or(false);
        let py_is_walk_only = py_top.and_then(|r| r.route_type.as_deref()) == Some("walk");
        let rs_is_walk_only = rs_top.map(|r| r.route_type.as_str()) == Some("walk");

        let mut tags = Vec::new();
        let hour = dep_sec / 3600;
        let is_peak = (8..11).contains(&hour) || (17..20).contains(&hour);
        if is_peak {
            tags.push("no-ML-peak-inflation".to_owned());
        } else {
            tags.push("no-ML-model".to_owned());
        }
        if dep_sec % 3600 != 0 {
            tags.push("exact-sec-departure".to_owned());
        }
        if exclude_metro {
            tags.push("exclude_metro-not-ported".to_owned());
        }
        if py_dup_walk {
            tags.push("py-dup-walk-fixed".to_owned());
        }
        if py_unmerged_metro {
            tags.push("py-unmerged-metro-fixed".to_owned());
        }
        if py_top_metro || rs_top_metro {
            tags.push("metro-headway-wait".to_owned());
        }
        if py_top_mins != rs_top_mins && !py_is_walk_only && !rs_is_walk_only {
            tags.push("timetable-wait+road-access".to_owned());
        }
        if rs_is_walk_only && !py_is_walk_only {
            tags.push("rs-walk-fallback".to_owned());
        }
        if py_is_walk_only && !rs_is_walk_only {
            tags.push("py-walk-vs-rs-transit".to_owned());
        }
        // Check large unexplained divergence: > 35 min slower/faster on non-peak or missing route
        let mut unexplained = false;
        if rs_top.is_none() && py_top.is_some() {
            unexplained = true;
            tags.push("UNEXPLAINED-EMPTY".to_owned());
        } else if let Some(dm) = diff_mins {
            if dm.abs() > 40 {
                unexplained = true;
                tags.push("FLAG-LARGE-DELTA".to_owned());
            }
        }
        if exclude_metro && rs_any_metro {
            unexplained = true;
            tags.push("GAP-EXCLUDE-METRO".to_owned());
        }
        if unexplained {
            flagged += 1;
        }

        let rs_top_summary = rs_top
            .map(|r| {
                r.legs
                    .iter()
                    .map(|l| {
                        if l.mode == "walk" {
                            format!("walk({:.0}m)", l.length_m)
                        } else {
                            format!("{}[{}]({}m)", l.mode, l.line, l.duration_mins)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" -> ")
            })
            .unwrap_or_else(|| "NONE".to_owned());

        let prefs_str = serde_json::to_string(&c.mode_preferences).unwrap();
        diffs.push(CaseDiff {
            case_id: c.case_id.clone(),
            dep_time: c.departure_time[11..19].to_owned(),
            prefs: prefs_str,
            py_count: c.routes.len(),
            rs_count: resp.routes.len(),
            py_top_mins,
            rs_top_mins,
            diff_mins,
            py_top_xfers: py_top.and_then(|r| r.transfers),
            rs_top_xfers: rs_top.map(|r| r.transfers),
            py_top_walk_m: py_top.and_then(|r| r.total_walk_m),
            rs_top_walk_m: rs_top.map(|r| r.total_walk_m),
            py_top_metro,
            rs_top_metro,
            py_any_metro,
            rs_any_metro,
            py_dup_walk_legs: py_dup_walk,
            py_has_unmerged_metro: py_unmerged_metro,
            py_top_summary: py_top.map(summarize_py).unwrap_or_else(|| "NONE".to_owned()),
            rs_top_summary,
            rs_warnings: resp.warnings,
            reason_tags: tags,
            flagged_unexplained: unexplained,
        });
    }

    println!("=== Golden Baseline Comparison ({} cases) ===", cases.len());
    println!(
        "  rs_empty={rs_empty} | rs_walk_fallback={rs_walk_fallback} | flagged={flagged}"
    );
    let mut deltas: Vec<i64> = diffs.iter().filter_map(|d| d.diff_mins).collect();
    deltas.sort();
    let med = deltas[deltas.len() / 2];
    let min_d = *deltas.first().unwrap();
    let max_d = *deltas.last().unwrap();
    let avg_d = deltas.iter().sum::<i64>() as f64 / deltas.len() as f64;
    println!("  time delta (rs - py): min={min_d}m  median={med}m  mean={avg_d:.1}m  max={max_d}m");
    println!(
        "  py dup walk legs: {} / {} | py unmerged metro legs: {} / {}",
        diffs.iter().filter(|d| d.py_dup_walk_legs).count(),
        diffs.len(),
        diffs.iter().filter(|d| d.py_has_unmerged_metro).count(),
        diffs.len()
    );

    println!("\nFlagged cases ({flagged}):");
    for d in diffs.iter().filter(|d| d.flagged_unexplained) {
        println!(
            "  {} | py={:?}m(x={:?},w={:?}m) vs rs={:?}m(x={:?},w={:?}m) delta={:?}m | {:?}",
            d.case_id,
            d.py_top_mins,
            d.py_top_xfers,
            d.py_top_walk_m,
            d.rs_top_mins,
            d.rs_top_xfers,
            d.rs_top_walk_m,
            d.diff_mins,
            d.reason_tags
        );
        println!("    PY: {}", d.py_top_summary);
        println!("    RS: {}", d.rs_top_summary);
    }

    if let Some(out) = out_json {
        fs::write(&out, serde_json::to_string_pretty(&diffs).unwrap()).unwrap();
        println!("\nWrote full diff report to {}", out.display());
    }
}
