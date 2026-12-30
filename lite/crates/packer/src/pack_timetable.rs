use crate::bin_io::{BufWriterLe, StringInterner};
use crate::pack_graph::{MetroEdgeInfo, StopNodeInfo};
use crate::pack_search::GtfsStopPlace;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

pub const DEFAULT_METRO_HEADWAY_SEC: u32 = 420; // 7 min assumed headway
pub const METRO_SERVICE_START_SEC: u32 = 6 * 3600; // 06:00 IST
pub const METRO_SERVICE_END_SEC: u32 = 22 * 3600; // 22:00 IST

#[derive(Serialize)]
pub struct TimetableStats {
    pub gtfs_stops: usize,
    pub gtfs_routes: usize,
    pub gtfs_trips: usize,
    pub gtfs_stop_times_rows: usize,
    pub gtfs_unique_patterns: usize,
    pub gtfs_multi_route_patterns: usize,
    pub gtfs_single_profile_verified: bool,
    pub gtfs_zero_dwell_verified: bool,
    pub metro_patterns: usize,
    pub metro_routes: usize,
    pub total_patterns: usize,
    pub total_pattern_stops: usize,
    pub total_routes: usize,
    pub max_rel_sec: u16,
    pub min_trip_start_sec: u32,
    pub max_trip_start_sec: u32,
    pub calendar_start: String,
    pub calendar_end: String,
    pub default_metro_headway_sec: u32,
}

pub struct PackedTimetable {
    pub timetable_bin: Vec<u8>,
    pub strings_bin: Vec<u8>,
    pub stats: TimetableStats,
    pub gtfs_stop_places: Vec<GtfsStopPlace>,
    pub core_string_count: usize,
}

fn parse_gtfs_time(raw: &str) -> Result<u32, String> {
    let s = raw.trim();
    let b = s.as_bytes();
    if b.len() == 8 && b[2] == b':' && b[5] == b':' {
        let h = ((b[0] - b'0') as u32) * 10 + (b[1] - b'0') as u32;
        let m = ((b[3] - b'0') as u32) * 10 + (b[4] - b'0') as u32;
        let sec = ((b[6] - b'0') as u32) * 10 + (b[7] - b'0') as u32;
        return Ok(h * 3600 + m * 60 + sec);
    }
    let mut parts = s.split(':');
    let h: u32 = parts
        .next()
        .ok_or_else(|| format!("bad time {s}"))?
        .parse()
        .map_err(|_| format!("bad time {s}"))?;
    let m: u32 = parts
        .next()
        .ok_or_else(|| format!("bad time {s}"))?
        .parse()
        .map_err(|_| format!("bad time {s}"))?;
    let sec: u32 = parts
        .next()
        .ok_or_else(|| format!("bad time {s}"))?
        .parse()
        .map_err(|_| format!("bad time {s}"))?;
    Ok(h * 3600 + m * 60 + sec)
}

pub fn build_timetable(
    gtfs_dir: &Path,
    stage_dir: &Path,
    processed_dir: &Path,
    stops: &[StopNodeInfo],
    gtfs_stop_to_idx: &HashMap<String, u16>,
    metro_id_to_idx: &HashMap<String, u16>,
    metro_edges: &[MetroEdgeInfo],
) -> Result<PackedTimetable, String> {
    // 0. Read calendar range
    let mut cal_rdr = csv::Reader::from_path(gtfs_dir.join("calendar.txt"))
        .map_err(|e| format!("open calendar.txt: {e}"))?;
    let cal_hdr = cal_rdr.headers().map_err(|e| e.to_string())?.clone();
    let cs_i = cal_hdr.iter().position(|h| h == "start_date").unwrap();
    let ce_i = cal_hdr.iter().position(|h| h == "end_date").unwrap();
    let mut calendar_start = String::new();
    let mut calendar_end = String::new();
    for rec in cal_rdr.records() {
        let r = rec.map_err(|e| e.to_string())?;
        if calendar_start.is_empty() || &r[cs_i] < calendar_start.as_str() {
            calendar_start = r[cs_i].to_owned();
        }
        if calendar_end.is_empty() || &r[ce_i] > calendar_end.as_str() {
            calendar_end = r[ce_i].to_owned();
        }
    }

    // 1. Read GTFS stops.txt & verify 1-to-1 match with graph
    let mut s_rdr = csv::Reader::from_path(gtfs_dir.join("stops.txt"))
        .map_err(|e| format!("open stops.txt: {e}"))?;
    let sh = s_rdr.headers().map_err(|e| e.to_string())?.clone();
    let sid_i = sh.iter().position(|h| h == "stop_id").unwrap();
    let sname_i = sh.iter().position(|h| h == "stop_name").unwrap();
    let slat_i = sh.iter().position(|h| h == "stop_lat").unwrap();
    let slon_i = sh.iter().position(|h| h == "stop_lon").unwrap();
    let mut gtfs_stop_places = Vec::with_capacity(8_200);
    for rec in s_rdr.records() {
        let r = rec.map_err(|e| e.to_string())?;
        let sid = r[sid_i].trim();
        if !gtfs_stop_to_idx.contains_key(sid) {
            return Err(format!("GTFS stop {sid} missing from multimodal graph!"));
        }
        gtfs_stop_places.push(GtfsStopPlace {
            name: r[sname_i].trim().to_owned(),
            lat: r[slat_i].trim().parse().map_err(|e: std::num::ParseFloatError| e.to_string())?,
            lon: r[slon_i].trim().parse().map_err(|e: std::num::ParseFloatError| e.to_string())?,
        });
    }
    let gtfs_stops = gtfs_stop_places.len();

    // 2. Read routes.txt
    let mut r_rdr = csv::Reader::from_path(gtfs_dir.join("routes.txt"))
        .map_err(|e| format!("open routes.txt: {e}"))?;
    let rh = r_rdr.headers().map_err(|e| e.to_string())?.clone();
    let rid_i = rh.iter().position(|h| h == "route_id").unwrap();
    let rshort_i = rh.iter().position(|h| h == "route_short_name").unwrap();
    let rlong_i = rh.iter().position(|h| h == "route_long_name").unwrap();

    struct RouteEntry {
        short_name: String,
        long_name: String,
        mode: u8, // 0 = bus, 1 = metro
    }
    let mut routes: Vec<RouteEntry> = Vec::with_capacity(1_150);
    let mut route_id_to_idx: HashMap<String, u16> = HashMap::with_capacity(1_200);
    for rec in r_rdr.records() {
        let r = rec.map_err(|e| e.to_string())?;
        let rid = r[rid_i].trim().to_owned();
        let idx = routes.len() as u16;
        route_id_to_idx.insert(rid, idx);
        routes.push(RouteEntry {
            short_name: r[rshort_i].trim().to_owned(),
            long_name: r[rlong_i].trim().to_owned(),
            mode: 0,
        });
    }
    let gtfs_routes = routes.len();

    // 3. Read trips.txt
    let mut t_rdr = csv::Reader::from_path(gtfs_dir.join("trips.txt"))
        .map_err(|e| format!("open trips.txt: {e}"))?;
    let th = t_rdr.headers().map_err(|e| e.to_string())?.clone();
    let trid_i = th.iter().position(|h| h == "trip_id").unwrap();
    let tror_i = th.iter().position(|h| h == "route_id").unwrap();

    let mut trip_id_to_u32: HashMap<String, u32> = HashMap::with_capacity(60_000);
    let mut trip_route_idx: Vec<u16> = Vec::with_capacity(60_000);
    for rec in t_rdr.records() {
        let r = rec.map_err(|e| e.to_string())?;
        let tid = r[trid_i].trim().to_owned();
        let rid = r[tror_i].trim();
        let ridx = *route_id_to_idx
            .get(rid)
            .ok_or_else(|| format!("Trip {tid} references unknown route {rid}"))?;
        let idx = trip_route_idx.len() as u32;
        trip_id_to_u32.insert(tid, idx);
        trip_route_idx.push(ridx);
    }
    let gtfs_trips = trip_route_idx.len();

    // 4. Stream stop_times.txt grouped by trip integer index
    let mut st_rdr = csv::Reader::from_path(gtfs_dir.join("stop_times.txt"))
        .map_err(|e| format!("open stop_times.txt: {e}"))?;
    let sth = st_rdr.headers().map_err(|e| e.to_string())?.clone();
    let st_tid_i = sth.iter().position(|h| h == "trip_id").unwrap();
    let st_sid_i = sth.iter().position(|h| h == "stop_id").unwrap();
    let st_arr_i = sth.iter().position(|h| h == "arrival_time").unwrap();
    let st_dep_i = sth.iter().position(|h| h == "departure_time").unwrap();
    let st_seq_i = sth.iter().position(|h| h == "stop_sequence").unwrap();

    // (stop_seq, stop_idx, arr_sec, dep_sec)
    let mut trip_stops: Vec<Vec<(u16, u16, u32, u32)>> = vec![Vec::new(); gtfs_trips];
    let mut gtfs_stop_times_rows = 0usize;
    let mut rec = csv::StringRecord::new();
    while st_rdr.read_record(&mut rec).map_err(|e| e.to_string())? {
        gtfs_stop_times_rows += 1;
        let tid = rec[st_tid_i].trim();
        let t_idx = *trip_id_to_u32
            .get(tid)
            .ok_or_else(|| format!("stop_times references unknown trip {tid}"))?;
        let sid = rec[st_sid_i].trim();
        let s_idx = *gtfs_stop_to_idx
            .get(sid)
            .ok_or_else(|| format!("stop_times references unknown stop {sid}"))?;
        let arr = parse_gtfs_time(&rec[st_arr_i])?;
        let dep = parse_gtfs_time(&rec[st_dep_i])?;
        let seq: u16 = rec[st_seq_i]
            .trim()
            .parse()
            .map_err(|_| format!("bad stop_sequence {}", &rec[st_seq_i]))?;
        if arr != dep {
            return Err(format!(
                "ASSERTION FAILED: non-zero dwell time on trip {tid} stop {sid}: arr={arr} dep={dep}"
            ));
        }
        trip_stops[t_idx as usize].push((seq, s_idx, arr, dep));
    }

    // 5. Deduplicate into stop patterns & ASSERT single relative time profile!
    struct PatternData {
        mode: u8,
        stops: Vec<u16>,
        rel_sec: Vec<u16>,
        trips: Vec<(u32, u16)>, // (start_sec, route_idx)
    }

    let mut pat_map: HashMap<Vec<u16>, usize> = HashMap::with_capacity(1_200);
    let mut patterns: Vec<PatternData> = Vec::with_capacity(1_200);
    let mut max_rel_sec = 0u16;
    let mut min_trip_start_sec = u32::MAX;
    let mut max_trip_start_sec = 0u32;

    for (t_idx, mut seq) in trip_stops.into_iter().enumerate() {
        if seq.is_empty() {
            return Err(format!("Trip index {t_idx} has zero stop_times rows!"));
        }
        seq.sort_unstable_by_key(|x| x.0);
        let t0 = seq[0].3;
        min_trip_start_sec = min_trip_start_sec.min(t0);
        max_trip_start_sec = max_trip_start_sec.max(t0);

        let stop_seq: Vec<u16> = seq.iter().map(|x| x.1).collect();
        let mut rel_sec: Vec<u16> = Vec::with_capacity(seq.len());
        let mut prev_rel = 0u32;
        for (i, x) in seq.iter().enumerate() {
            if x.2 < t0 {
                return Err(format!(
                    "ASSERTION FAILED: negative relative time on trip idx {t_idx} stop pos {i}"
                ));
            }
            let r = x.2 - t0;
            if i > 0 && r < prev_rel {
                return Err(format!(
                    "ASSERTION FAILED: non-monotonic time on trip idx {t_idx} stop pos {i}: {r} < {prev_rel}"
                ));
            }
            if r > u16::MAX as u32 {
                return Err(format!(
                    "ASSERTION FAILED: relative time {r}s exceeds u16::MAX on trip idx {t_idx}"
                ));
            }
            prev_rel = r;
            let ru16 = r as u16;
            max_rel_sec = max_rel_sec.max(ru16);
            rel_sec.push(ru16);
        }

        let ridx = trip_route_idx[t_idx];
        if let Some(&pid) = pat_map.get(&stop_seq) {
            // LOUD SINGLE-PROFILE ASSERTION!
            if patterns[pid].rel_sec != rel_sec {
                return Err(format!(
                    "ASSERTION FAILED: Pattern {pid} (stops len={}) violates single-profile property! trip_idx={t_idx} expected={:?} got={:?}",
                    stop_seq.len(),
                    patterns[pid].rel_sec,
                    rel_sec
                ));
            }
            patterns[pid].trips.push((t0, ridx));
        } else {
            let pid = patterns.len();
            pat_map.insert(stop_seq.clone(), pid);
            patterns.push(PatternData {
                mode: 0,
                stops: stop_seq,
                rel_sec,
                trips: vec![(t0, ridx)],
            });
        }
    }

    let gtfs_unique_patterns = patterns.len();
    let mut gtfs_multi_route_patterns = 0usize;
    for pat in &mut patterns {
        pat.trips.sort_unstable();
        let first_r = pat.trips[0].1;
        if pat.trips.iter().any(|&(_, r)| r != first_r) {
            gtfs_multi_route_patterns += 1;
        }
    }

    // 6. Add Metro lines as RAPTOR patterns using metro_edges.csv + graph travel times
    let mut metro_edge_tt: HashMap<(String, String), f64> = HashMap::new();
    for me in metro_edges {
        metro_edge_tt.insert((me.from_id.clone(), me.to_id.clone()), me.travel_time_sec);
    }

    let mut line_edges: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let metro_edges_path = if stage_dir.join("metro_edges.csv").exists() {
        stage_dir.join("metro_edges.csv")
    } else {
        processed_dir.join("metro_edges.csv")
    };
    let mut m_rdr = csv::Reader::from_path(&metro_edges_path)
        .map_err(|e| format!("open {}: {e}", metro_edges_path.display()))?;
    let mh = m_rdr.headers().map_err(|e| e.to_string())?.clone();
    let mf_i = mh.iter().position(|h| h == "from_station").unwrap();
    let mt_i = mh.iter().position(|h| h == "to_station").unwrap();
    let ml_i = mh.iter().position(|h| h == "line").unwrap();
    for rec in m_rdr.records() {
        let r = rec.map_err(|e| e.to_string())?;
        line_edges
            .entry(r[ml_i].trim().to_owned())
            .or_default()
            .push((r[mf_i].trim().to_owned(), r[mt_i].trim().to_owned()));
    }

    let mut line_names: Vec<String> = line_edges.keys().cloned().collect();
    line_names.sort(); // Deterministic: Aqua, Purple
    let mut metro_patterns = 0usize;
    let mut metro_routes = 0usize;

    for line_name in line_names {
        let pairs = &line_edges[&line_name];
        let mut next_map: HashMap<&str, &str> = HashMap::new();
        let mut has_prev: HashMap<&str, bool> = HashMap::new();
        for (a, b) in pairs {
            next_map.insert(a.as_str(), b.as_str());
            has_prev.insert(b.as_str(), true);
        }
        let start = pairs
            .iter()
            .map(|(a, _)| a.as_str())
            .find(|a| !has_prev.contains_key(a))
            .ok_or_else(|| format!("Metro line {line_name} has no starting station!"))?;
        let mut chain: Vec<String> = vec![start.to_owned()];
        let mut cur = start;
        while let Some(&nxt) = next_map.get(cur) {
            chain.push(nxt.to_owned());
            cur = nxt;
        }
        if chain.len() != pairs.len() + 1 {
            return Err(format!("Metro line {line_name} chain disconnected"));
        }

        let r_idx = routes.len() as u16;
        routes.push(RouteEntry {
            short_name: format!("{} Metro", line_name),
            long_name: format!("Pune Metro {} Line", line_name),
            mode: 1,
        });
        metro_routes += 1;

        for dir in 0..2 {
            let mut dir_chain = chain.clone();
            if dir == 1 {
                dir_chain.reverse();
            }
            let mut p_stops = Vec::with_capacity(dir_chain.len());
            let mut p_rel = Vec::with_capacity(dir_chain.len());
            let mut acc_sec = 0.0f64;
            for (i, sid) in dir_chain.iter().enumerate() {
                let sidx = *metro_id_to_idx
                    .get(sid)
                    .ok_or_else(|| format!("Metro station {sid} missing from graph"))?;
                if i > 0 {
                    let prev = &dir_chain[i - 1];
                    let tt = metro_edge_tt
                        .get(&(prev.clone(), sid.clone()))
                        .copied()
                        .ok_or_else(|| format!("Metro edge {prev}->{sid} missing travel_time"))?;
                    acc_sec += tt;
                }
                p_stops.push(sidx);
                p_rel.push(acc_sec.round() as u16);
            }
            // Route idx placeholder stored in trips with single sentinel entry (0, r_idx);
            // runtime engine generates departures from (metro_start, metro_end, headway).
            patterns.push(PatternData {
                mode: 1,
                stops: p_stops,
                rel_sec: p_rel,
                trips: vec![(0, r_idx)],
            });
            metro_patterns += 1;
        }
    }

    // 7. Build inverted stop_to_patterns index for O(1) RAPTOR round accumulation
    let stop_count = stops.len();
    let mut stop_pats: Vec<Vec<(u16, u16)>> = vec![Vec::new(); stop_count];
    for (pid, pat) in patterns.iter().enumerate() {
        for (pos, &sidx) in pat.stops.iter().enumerate() {
            stop_pats[sidx as usize].push((pid as u16, pos as u16));
        }
    }

    // 8. Intern all core strings (stops + routes) into strings.bin
    let mut strings = StringInterner::new();
    let mut stop_name_ids = Vec::with_capacity(stop_count);
    for s in stops {
        stop_name_ids.push(strings.intern(&s.name));
    }
    let mut route_short_ids = Vec::with_capacity(routes.len());
    let mut route_long_ids = Vec::with_capacity(routes.len());
    for r in &routes {
        route_short_ids.push(strings.intern(&r.short_name));
        route_long_ids.push(strings.intern(&r.long_name));
    }

    // 9. Serialize timetable.bin (MTMT v1)
    let total_pattern_stops: usize = patterns.iter().map(|p| p.stops.len()).sum();
    let total_trip_entries: usize = patterns.iter().map(|p| p.trips.len()).sum();
    let total_sp_entries: usize = stop_pats.iter().map(|v| v.len()).sum();

    let mut w = BufWriterLe::with_capacity(
        64 + stop_count * 8
            + routes.len() * 9
            + patterns.len() * 9
            + total_pattern_stops * 4
            + total_trip_entries * 6
            + total_sp_entries * 4,
    );
    w.write_bytes(b"MTMT");
    w.write_u16(1);
    w.write_u16(0);
    w.write_u32(stop_count as u32);
    w.write_u32(routes.len() as u32);
    w.write_u32(patterns.len() as u32);
    w.write_u32(total_pattern_stops as u32);
    w.write_u32(total_trip_entries as u32);
    w.write_u32(total_sp_entries as u32);
    w.write_u32(DEFAULT_METRO_HEADWAY_SEC);
    w.write_u32(METRO_SERVICE_START_SEC);
    w.write_u32(METRO_SERVICE_END_SEC);

    // Stops
    for &id in &stop_name_ids {
        w.write_u32(id);
    }
    let mut sp_off = 0u32;
    w.write_u32(0);
    for sp in &stop_pats {
        sp_off += sp.len() as u32;
        w.write_u32(sp_off);
    }
    for sp in &stop_pats {
        for &(pid, pos) in sp {
            w.write_u16(pid);
            w.write_u16(pos);
        }
    }

    // Routes
    for &id in &route_short_ids {
        w.write_u32(id);
    }
    for &id in &route_long_ids {
        w.write_u32(id);
    }
    for r in &routes {
        w.write_u8(r.mode);
    }

    // Patterns
    for pat in &patterns {
        w.write_u8(pat.mode);
    }
    let mut ps_off = 0u32;
    w.write_u32(0);
    for pat in &patterns {
        ps_off += pat.stops.len() as u32;
        w.write_u32(ps_off);
    }
    for pat in &patterns {
        for &s in &pat.stops {
            w.write_u16(s);
        }
    }
    for pat in &patterns {
        for &rs in &pat.rel_sec {
            w.write_u16(rs);
        }
    }
    let mut pt_off = 0u32;
    w.write_u32(0);
    for pat in &patterns {
        pt_off += pat.trips.len() as u32;
        w.write_u32(pt_off);
    }
    for pat in &patterns {
        for &(start_sec, _) in &pat.trips {
            w.write_u32(start_sec);
        }
    }
    for pat in &patterns {
        for &(_, ridx) in &pat.trips {
            w.write_u16(ridx);
        }
    }

    let strings_bin = strings.to_standalone_bin();
    let core_string_count = strings.count();

    Ok(PackedTimetable {
        timetable_bin: w.buf,
        strings_bin,
        stats: TimetableStats {
            gtfs_stops,
            gtfs_routes,
            gtfs_trips,
            gtfs_stop_times_rows,
            gtfs_unique_patterns,
            gtfs_multi_route_patterns,
            gtfs_single_profile_verified: true,
            gtfs_zero_dwell_verified: true,
            metro_patterns,
            metro_routes,
            total_patterns: patterns.len(),
            total_pattern_stops,
            total_routes: routes.len(),
            max_rel_sec,
            min_trip_start_sec,
            max_trip_start_sec,
            calendar_start,
            calendar_end,
            default_metro_headway_sec: DEFAULT_METRO_HEADWAY_SEC,
        },
        gtfs_stop_places,
        core_string_count,
    })
}
