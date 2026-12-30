use crate::bin_io::{BufWriterLe, StringInterner};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Deserialize)]
struct RawPlace {
    name: String,
    #[serde(default)]
    alt: String,
    #[serde(rename = "type", default)]
    kind_str: String,
    lat: f64,
    lon: f64,
    #[serde(default = "default_importance")]
    importance: f64,
}

fn default_importance() -> f64 {
    0.5
}

#[derive(Deserialize)]
struct RawMetroStation {
    name: String,
    lat: f64,
    lon: f64,
    line: String,
}

#[derive(Deserialize)]
struct RawBusStop {
    name: String,
    lat: f64,
    lon: f64,
}

pub struct GtfsStopPlace {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Serialize)]
pub struct SearchStats {
    pub raw_landmarks: usize,
    pub raw_master_places: usize,
    pub raw_metro_stations: usize,
    pub raw_gtfs_stops: usize,
    pub raw_bus_stops_json: usize,
    pub raw_pois: usize,
    pub raw_total: usize,
    pub deduped_total: usize,
    pub unique_strings: usize,
    pub unique_types: usize,
}

struct Entry {
    name: String,
    name_lower: String,
    alt: String,
    type_str: String,
    lat_e6: i32,
    lon_e6: i32,
    kind: u8,
    importance: u8,
    priority: u8,
}

const KIND_LANDMARK: u8 = 0;
const KIND_METRO: u8 = 1;
const KIND_BUS_STOP: u8 = 2;
const KIND_POI: u8 = 3;

fn to_e6(deg: f64) -> i32 {
    (deg * 1_000_000.0).round() as i32
}

pub fn build_search_bin(
    stage_dir: &Path,
    processed_dir: &Path,
    gtfs_stops: &[GtfsStopPlace],
) -> Result<(Vec<u8>, SearchStats), String> {
    let mut raw_entries: Vec<Entry> = Vec::with_capacity(42_000);

    let landmarks: Vec<RawPlace> = serde_json::from_str(
        &fs::read_to_string(stage_dir.join("landmarks.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let raw_landmarks = landmarks.len();
    for p in landmarks {
        let name = p.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: p.alt.trim().to_owned(),
            type_str: "landmark".to_owned(),
            lat_e6: to_e6(p.lat),
            lon_e6: to_e6(p.lon),
            kind: KIND_LANDMARK,
            importance: 250,
            priority: 6,
        });
    }

    let metro_stations_path = if stage_dir.join("metro_stations.json").exists() {
        stage_dir.join("metro_stations.json")
    } else {
        processed_dir.join("metro_stations.json")
    };
    let metro_stations: Vec<RawMetroStation> = serde_json::from_str(
        &fs::read_to_string(&metro_stations_path).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let raw_metro_stations = metro_stations.len();
    for m in metro_stations {
        let name = m.name.trim().to_owned();
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: format!("{} Line Metro", m.line.trim()),
            type_str: "metro_station".to_owned(),
            lat_e6: to_e6(m.lat),
            lon_e6: to_e6(m.lon),
            kind: KIND_METRO,
            importance: 245,
            priority: 5,
        });
    }

    let master_places: Vec<RawPlace> = serde_json::from_str(
        &fs::read_to_string(stage_dir.join("master_places.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let raw_master_places = master_places.len();
    for p in master_places {
        let name = p.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        let kind = if p.kind_str == "metro_station" {
            KIND_METRO
        } else if p.kind_str == "bus_stop" {
            KIND_BUS_STOP
        } else {
            KIND_LANDMARK
        };
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: p.alt.trim().to_owned(),
            type_str: if p.kind_str.is_empty() {
                "locality".to_owned()
            } else {
                p.kind_str.trim().to_owned()
            },
            lat_e6: to_e6(p.lat),
            lon_e6: to_e6(p.lon),
            kind,
            importance: 230,
            priority: 4,
        });
    }

    let raw_gtfs_stops = gtfs_stops.len();
    for s in gtfs_stops {
        let name = s.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: String::new(),
            type_str: "bus_stop".to_owned(),
            lat_e6: to_e6(s.lat),
            lon_e6: to_e6(s.lon),
            kind: KIND_BUS_STOP,
            importance: 165,
            priority: 3,
        });
    }

    let bus_stops_json: Vec<RawBusStop> = serde_json::from_str(
        &fs::read_to_string(processed_dir.join("bus_stops.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let raw_bus_stops_json = bus_stops_json.len();
    for s in bus_stops_json {
        let name = s.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: String::new(),
            type_str: "bus_stop".to_owned(),
            lat_e6: to_e6(s.lat),
            lon_e6: to_e6(s.lon),
            kind: KIND_BUS_STOP,
            importance: 150,
            priority: 2,
        });
    }

    let pois_file = File::open(stage_dir.join("pois.jsonl")).map_err(|e| e.to_string())?;
    let reader = BufReader::new(pois_file);
    let mut raw_pois = 0usize;
    for line in reader.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.is_empty() {
            continue;
        }
        let p: RawPlace = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        raw_pois += 1;
        let name = p.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        let imp = (p.importance.clamp(0.0, 1.0) * 200.0).round() as u8;
        let t = if p.kind_str.is_empty() {
            "poi".to_owned()
        } else {
            p.kind_str.trim().to_owned()
        };
        let kind = match t.as_str() {
            "metro_station" => KIND_METRO,
            "bus_stop" => KIND_BUS_STOP,
            "landmark" => KIND_LANDMARK,
            _ => KIND_POI,
        };
        raw_entries.push(Entry {
            name_lower: name.to_lowercase(),
            name,
            alt: p.alt.trim().to_owned(),
            type_str: t,
            lat_e6: to_e6(p.lat),
            lon_e6: to_e6(p.lon),
            kind,
            importance: imp,
            priority: 1,
        });
    }

    let raw_total = raw_entries.len();

    // Deduplicate by (name_lower, lat rounded to ~11m (1e-4 deg), lon rounded to ~11m).
    let mut dedup: HashMap<(String, i32, i32), Entry> = HashMap::with_capacity(raw_entries.len());
    for e in raw_entries {
        let key = (e.name_lower.clone(), e.lat_e6 / 100, e.lon_e6 / 100);
        if let Some(existing) = dedup.get_mut(&key) {
            if e.priority > existing.priority {
                let prev_alt = std::mem::take(&mut existing.alt);
                *existing = e;
                if existing.alt.is_empty() {
                    existing.alt = prev_alt;
                }
            } else if existing.alt.is_empty() && !e.alt.is_empty() {
                existing.alt = e.alt;
            }
        } else {
            dedup.insert(key, e);
        }
    }

    let mut places: Vec<Entry> = dedup.into_values().collect();
    places.sort_by(|a, b| {
        a.name_lower
            .cmp(&b.name_lower)
            .then_with(|| b.importance.cmp(&a.importance))
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.lat_e6.cmp(&b.lat_e6))
            .then_with(|| a.lon_e6.cmp(&b.lon_e6))
    });

    let mut strings = StringInterner::new();
    let mut types = StringInterner::new();

    // Pre-intern fields so we can write fixed-size parallel arrays
    let n = places.len();
    let mut lats = Vec::with_capacity(n);
    let mut lons = Vec::with_capacity(n);
    let mut name_ids = Vec::with_capacity(n);
    let mut alt_ids = Vec::with_capacity(n);
    let mut kinds = Vec::with_capacity(n);
    let mut imps = Vec::with_capacity(n);
    let mut type_ids = Vec::with_capacity(n);

    for p in &places {
        lats.push(p.lat_e6);
        lons.push(p.lon_e6);
        name_ids.push(strings.intern(&p.name));
        let alt_id = if p.alt.is_empty() {
            u32::MAX
        } else {
            strings.intern(&p.alt)
        };
        alt_ids.push(alt_id);
        kinds.push(p.kind);
        imps.push(p.importance);
        let tid = types.intern(&p.type_str);
        if tid > u16::MAX as u32 {
            return Err("Too many unique place types for u16".to_owned());
        }
        type_ids.push(tid as u16);
    }

    let mut w = BufWriterLe::with_capacity(64 + n * 20 + strings.data_len());
    w.write_bytes(b"MSRH");
    w.write_u16(1); // version
    w.write_u16(0); // flags
    w.write_u32(n as u32);
    for &v in &lats {
        w.write_i32(v);
    }
    for &v in &lons {
        w.write_i32(v);
    }
    for &v in &name_ids {
        w.write_u32(v);
    }
    for &v in &alt_ids {
        w.write_u32(v);
    }
    for &v in &kinds {
        w.write_u8(v);
    }
    for &v in &imps {
        w.write_u8(v);
    }
    for &v in &type_ids {
        w.write_u16(v);
    }
    types.write_section(&mut w);
    strings.write_section(&mut w);

    let stats = SearchStats {
        raw_landmarks,
        raw_master_places,
        raw_metro_stations,
        raw_gtfs_stops,
        raw_bus_stops_json,
        raw_pois,
        raw_total,
        deduped_total: n,
        unique_strings: strings.count(),
        unique_types: types.count(),
    };
    Ok((w.buf, stats))
}
