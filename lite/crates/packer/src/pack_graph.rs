use crate::bin_io::BufWriterLe;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub const TRANSFER_MAX_DIST_M: u32 = 300;
const GEOM_NONE: u32 = u32::MAX;
const GEOM_REVERSED_FLAG: u32 = 0x8000_0000;

#[derive(Deserialize)]
struct RawNode {
    id: String,
    lat: f64,
    lon: f64,
    #[serde(rename = "type")]
    node_type: String,
    #[serde(default)]
    gtfs_stop_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawEdge {
    u: String,
    v: String,
    mode: String,
    length_m: f64,
    travel_time: f64,
    #[serde(default)]
    line: Option<String>,
    #[serde(default)]
    geom: Option<Vec<[f64; 2]>>,
}

pub struct MetroEdgeInfo {
    pub from_id: String,
    pub to_id: String,
    pub line: String,
    pub travel_time_sec: f64,
    pub length_m: f64,
}

pub struct StopNodeInfo {
    pub node_id: u32,
    pub ext_id: String, // gtfs_stop_id for bus, metro_* id for metro
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub is_metro: bool,
}

#[derive(Serialize)]
pub struct GraphStats {
    pub node_count: usize,
    pub road_node_count: usize,
    pub bus_stop_count: usize,
    pub metro_stop_count: usize,
    pub raw_road_edges: usize,
    pub raw_walk_edges: usize,
    pub raw_bus_edges_skipped: usize,
    pub raw_metro_edges: usize,
    pub dedup_edges: usize,
    pub asymmetric_len_pairs: usize,
    pub max_asymmetric_len_diff_m: f64,
    pub raw_geom_edges: usize,
    pub unique_polylines: usize,
    pub geom_diff_pairs: usize,
    pub raw_geom_points: usize,
    pub encoded_geom_bytes: usize,
    pub bbox: [f64; 4], // min_lat, min_lon, max_lat, max_lon
}

#[derive(Serialize)]
pub struct TransferStats {
    pub stop_count: usize,
    pub max_dist_m: u32,
    pub connected_stops: usize,
    pub isolated_stops_in_graph: usize,
    pub isolated_metro_stops: Vec<String>,
    pub total_directed_transfers: usize,
    pub bus_to_bus: usize,
    pub bus_to_metro: usize,
    pub metro_to_bus: usize,
    pub metro_to_metro: usize,
}

pub struct PackedGraph {
    pub graph_bin: Vec<u8>,
    pub geom_bin: Vec<u8>,
    pub transfers_bin: Vec<u8>,
    pub graph_stats: GraphStats,
    pub transfer_stats: TransferStats,
    pub stops: Vec<StopNodeInfo>, // ordered: bus stops first, then metro stations
    pub gtfs_stop_to_idx: HashMap<String, u16>,
    pub metro_id_to_idx: HashMap<String, u16>,
    pub metro_edges: Vec<MetroEdgeInfo>,
}

fn to_e6(deg: f64) -> i32 {
    (deg * 1_000_000.0).round() as i32
}

fn dist2_e6(a: (i32, i32), b: (i32, i32)) -> i64 {
    let dl = (a.0 - b.0) as i64;
    let dn = (a.1 - b.1) as i64;
    dl * dl + dn * dn
}

pub fn build_graph_geom_transfers(stage_dir: &Path) -> Result<PackedGraph, String> {
    // 1. Load nodes (already sorted: road, bus, metro)
    let nodes_file = File::open(stage_dir.join("graph_nodes.jsonl")).map_err(|e| e.to_string())?;
    let mut node_id_map: HashMap<String, u32> = HashMap::with_capacity(100_000);
    let mut lats: Vec<i32> = Vec::with_capacity(100_000);
    let mut lons: Vec<i32> = Vec::with_capacity(100_000);
    let mut stops: Vec<StopNodeInfo> = Vec::with_capacity(8_200);
    let mut gtfs_stop_to_idx: HashMap<String, u16> = HashMap::with_capacity(8_200);
    let mut metro_id_to_idx: HashMap<String, u16> = HashMap::with_capacity(64);

    let mut road_node_count = 0usize;
    let mut bus_stop_count = 0usize;
    let mut metro_stop_count = 0usize;
    let mut min_lat = f64::MAX;
    let mut max_lat = f64::MIN;
    let mut min_lon = f64::MAX;
    let mut max_lon = f64::MIN;

    for line in BufReader::new(nodes_file).lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.is_empty() {
            continue;
        }
        let n: RawNode = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let nid = lats.len() as u32;
        node_id_map.insert(n.id.clone(), nid);
        lats.push(to_e6(n.lat));
        lons.push(to_e6(n.lon));
        min_lat = min_lat.min(n.lat);
        max_lat = max_lat.max(n.lat);
        min_lon = min_lon.min(n.lon);
        max_lon = max_lon.max(n.lon);

        if n.node_type == "bus_stop" || n.id.starts_with("gtfs_") {
            if metro_stop_count > 0 {
                return Err("Nodes must be ordered: road, bus, metro".to_owned());
            }
            let ext = n
                .gtfs_stop_id
                .unwrap_or_else(|| n.id.strip_prefix("gtfs_").unwrap_or(&n.id).to_owned());
            let sidx = stops.len() as u16;
            gtfs_stop_to_idx.insert(ext.clone(), sidx);
            stops.push(StopNodeInfo {
                node_id: nid,
                ext_id: ext,
                name: n.name.unwrap_or_default(),
                lat: n.lat,
                lon: n.lon,
                is_metro: false,
            });
            bus_stop_count += 1;
        } else if n.node_type == "metro_station" || n.id.starts_with("metro_") {
            let sidx = stops.len() as u16;
            metro_id_to_idx.insert(n.id.clone(), sidx);
            stops.push(StopNodeInfo {
                node_id: nid,
                ext_id: n.id,
                name: n.name.unwrap_or_default(),
                lat: n.lat,
                lon: n.lon,
                is_metro: true,
            });
            metro_stop_count += 1;
        } else {
            if bus_stop_count > 0 || metro_stop_count > 0 {
                return Err("Nodes must be ordered: road, bus, metro".to_owned());
            }
            road_node_count += 1;
        }
    }
    let node_count = lats.len();

    // 2. Load edges, deduplicate undirected pairs (u < v), intern delta-encoded polylines
    let edges_file = File::open(stage_dir.join("graph_edges.jsonl")).map_err(|e| e.to_string())?;

    struct UndirEdge {
        u: u32,
        v: u32,
        len_m: f64,
        mode: u8, // 0 = road, 1 = walk
        dir: u8,  // bit 0 = u->v, bit 1 = v->u
        geom_ref: u32,
    }

    let mut edge_map: HashMap<(u32, u32), usize> = HashMap::with_capacity(130_000);
    let mut edges: Vec<UndirEdge> = Vec::with_capacity(130_000);
    let mut metro_edges: Vec<MetroEdgeInfo> = Vec::new();

    // Deduplicate exact polylines (key = canonical Vec<(i32,i32)>)
    let mut poly_map: HashMap<Vec<(i32, i32)>, u32> = HashMap::with_capacity(60_000);
    let mut poly_offsets: Vec<u32> = vec![0];
    let mut poly_data: Vec<u8> = Vec::with_capacity(1_000_000);

    let mut raw_road_edges = 0usize;
    let mut raw_walk_edges = 0usize;
    let mut raw_bus_edges_skipped = 0usize;
    let mut raw_metro_edges = 0usize;
    let mut raw_geom_edges = 0usize;
    let mut raw_geom_points = 0usize;
    let mut asymmetric_len_pairs = 0usize;
    let mut max_asymmetric_len_diff_m = 0.0f64;
    let mut geom_diff_pairs = 0usize;

    let mut encode_poly = |u: u32, v: u32, raw_pts: &[[f64; 2]]| -> u32 {
        let mut pts: Vec<(i32, i32)> = raw_pts.iter().map(|p| (to_e6(p[0]), to_e6(p[1]))).collect();
        let start_u = (lats[u as usize], lons[u as usize]);
        let end_v = (lats[v as usize], lons[v as usize]);
        // Orient polyline from u -> v
        let fwd_err = dist2_e6(pts[0], start_u) + dist2_e6(*pts.last().unwrap(), end_v);
        let rev_err = dist2_e6(*pts.last().unwrap(), start_u) + dist2_e6(pts[0], end_v);
        if rev_err < fwd_err {
            pts.reverse();
        }
        // Check if exact or reversed polyline already stored
        if let Some(&id) = poly_map.get(&pts) {
            return id;
        }
        let mut rev_pts = pts.clone();
        rev_pts.reverse();
        if let Some(&id) = poly_map.get(&rev_pts) {
            return id | GEOM_REVERSED_FLAG;
        }
        // Encode delta from node u; omit trailing point if identical to node v
        let poly_idx = (poly_offsets.len() - 1) as u32;
        if poly_idx >= GEOM_REVERSED_FLAG {
            panic!("Too many polylines");
        }
        let mut w = BufWriterLe::with_capacity(pts.len() * 4);
        let mut prev_lat = start_u.0;
        let mut prev_lon = start_u.1;
        let last_idx = pts.len() - 1;
        for (i, &(plat, plon)) in pts.iter().enumerate() {
            if i == last_idx && (plat, plon) == end_v {
                break;
            }
            if i == 0 && (plat, plon) == start_u {
                continue;
            }
            w.write_varint_zigzag(plat - prev_lat);
            w.write_varint_zigzag(plon - prev_lon);
            prev_lat = plat;
            prev_lon = plon;
        }
        // If there were zero interior points differing from u/v, treat as straight line
        if w.buf.is_empty() {
            return GEOM_NONE;
        }
        poly_data.extend_from_slice(&w.buf);
        poly_offsets.push(poly_data.len() as u32);
        poly_map.insert(pts, poly_idx);
        poly_idx
    };

    for line in BufReader::new(edges_file).lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.is_empty() {
            continue;
        }
        let e: RawEdge = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        match e.mode.as_str() {
            "bus" => {
                raw_bus_edges_skipped += 1;
                continue;
            }
            "metro" => {
                raw_metro_edges += 1;
                metro_edges.push(MetroEdgeInfo {
                    from_id: e.u,
                    to_id: e.v,
                    line: e.line.unwrap_or_default(),
                    travel_time_sec: e.travel_time,
                    length_m: e.length_m,
                });
                continue;
            }
            "road" => raw_road_edges += 1,
            "walk" => raw_walk_edges += 1,
            other => return Err(format!("Unknown edge mode: {other}")),
        }

        let u_raw = *node_id_map
            .get(&e.u)
            .ok_or_else(|| format!("missing node u={}", e.u))?;
        let v_raw = *node_id_map
            .get(&e.v)
            .ok_or_else(|| format!("missing node v={}", e.v))?;
        if u_raw == v_raw {
            continue;
        }
        let (a, b, dir_bit) = if u_raw < v_raw {
            (u_raw, v_raw, 0b01u8)
        } else {
            (v_raw, u_raw, 0b10u8)
        };
        let mode_bit = if e.mode == "walk" { 1u8 } else { 0u8 };

        let mut geom_ref = GEOM_NONE;
        if let Some(ref g) = e.geom {
            if g.len() >= 2 {
                raw_geom_edges += 1;
                raw_geom_points += g.len();
                geom_ref = encode_poly(a, b, g);
            }
        }

        if let Some(&idx) = edge_map.get(&(a, b)) {
            let ex = &mut edges[idx];
            ex.dir |= dir_bit;
            let diff = (ex.len_m - e.length_m).abs();
            if diff > 0.1 {
                asymmetric_len_pairs += 1;
                if diff > max_asymmetric_len_diff_m {
                    max_asymmetric_len_diff_m = diff;
                }
            }
            if e.length_m < ex.len_m {
                ex.len_m = e.length_m;
            }
            if ex.geom_ref == GEOM_NONE && geom_ref != GEOM_NONE {
                ex.geom_ref = geom_ref;
            } else if ex.geom_ref != GEOM_NONE && geom_ref != GEOM_NONE && ex.geom_ref != geom_ref {
                geom_diff_pairs += 1;
            }
        } else {
            let idx = edges.len();
            edge_map.insert((a, b), idx);
            edges.push(UndirEdge {
                u: a,
                v: b,
                len_m: e.length_m,
                mode: mode_bit,
                dir: dir_bit,
                geom_ref,
            });
        }
    }

    // Sort edges canonically by (u, v) for deterministic output and better compression
    edges.sort_by_key(|e| (e.u, e.v));

    // Verify all lengths fit in u16 meters
    let max_len = edges.iter().map(|e| e.len_m).fold(0.0f64, f64::max);
    if max_len.round() > u16::MAX as f64 {
        return Err(format!("Edge length exceeds u16::MAX: {max_len}"));
    }

    // 3. Serialize graph.bin (MGRF v1)
    let mut gw = BufWriterLe::with_capacity(64 + node_count * 8 + edges.len() * 15);
    gw.write_bytes(b"MGRF");
    gw.write_u16(1);
    gw.write_u16(0);
    gw.write_u32(node_count as u32);
    gw.write_u32(road_node_count as u32);
    gw.write_u32(bus_stop_count as u32);
    gw.write_u32(metro_stop_count as u32);
    gw.write_u32(edges.len() as u32);
    for &v in &lats {
        gw.write_i32(v);
    }
    for &v in &lons {
        gw.write_i32(v);
    }
    for e in &edges {
        gw.write_u32(e.u);
    }
    for e in &edges {
        gw.write_u32(e.v);
    }
    for e in &edges {
        gw.write_u16(e.len_m.round().max(1.0) as u16);
    }
    for e in &edges {
        // bit 0 = walk (1) vs road (0), bit 1 = fwd allowed, bit 2 = rev allowed
        gw.write_u8((e.mode & 1) | ((e.dir & 0b11) << 1));
    }
    for e in &edges {
        gw.write_u32(e.geom_ref);
    }

    // 4. Serialize geom.bin (MGEM v1)
    let poly_count = poly_offsets.len() - 1;
    let mut mw = BufWriterLe::with_capacity(16 + poly_offsets.len() * 4 + poly_data.len());
    mw.write_bytes(b"MGEM");
    mw.write_u16(1);
    mw.write_u16(0);
    mw.write_u32(poly_count as u32);
    mw.write_u32(poly_data.len() as u32);
    for &off in &poly_offsets {
        mw.write_u32(off);
    }
    mw.write_bytes(&poly_data);

    // 5. Build undirected pedestrian CSR for bounded Dijkstra transfer precomputation
    let mut deg = vec![0u32; node_count];
    for e in &edges {
        deg[e.u as usize] += 1;
        deg[e.v as usize] += 1;
    }
    let mut offsets = vec![0u32; node_count + 1];
    for i in 0..node_count {
        offsets[i + 1] = offsets[i] + deg[i];
    }
    let mut targets = vec![0u32; offsets[node_count] as usize];
    let mut weights = vec![0u16; offsets[node_count] as usize];
    let mut cursor = offsets[..node_count].to_vec();
    for e in &edges {
        let len_u16 = e.len_m.round().max(1.0) as u16;
        let pu = cursor[e.u as usize] as usize;
        targets[pu] = e.v;
        weights[pu] = len_u16;
        cursor[e.u as usize] += 1;

        let pv = cursor[e.v as usize] as usize;
        targets[pv] = e.u;
        weights[pv] = len_u16;
        cursor[e.v as usize] += 1;
    }

    // Check stop connectivity & run bounded Dijkstra (300 m) from every transit stop
    let stop_count = stops.len();
    let mut dist = vec![u32::MAX; node_count];
    let mut touched: Vec<u32> = Vec::with_capacity(256);
    let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();

    let mut tr_offsets = Vec::with_capacity(stop_count + 1);
    let mut tr_targets: Vec<u16> = Vec::new();
    let mut tr_dists: Vec<u16> = Vec::new();
    tr_offsets.push(0u32);

    let mut connected_stops = 0usize;
    let mut isolated_stops = 0usize;
    let mut isolated_metro = Vec::new();
    let mut bus_to_bus = 0usize;
    let mut bus_to_metro = 0usize;
    let mut metro_to_bus = 0usize;
    let mut metro_to_metro = 0usize;

    for s in 0..stop_count {
        let src_node = road_node_count as u32 + s as u32;
        if offsets[src_node as usize] == offsets[src_node as usize + 1] {
            isolated_stops += 1;
            if stops[s].is_metro {
                isolated_metro.push(format!("{} ({})", stops[s].ext_id, stops[s].name));
            }
            tr_offsets.push(tr_targets.len() as u32);
            continue;
        }
        connected_stops += 1;

        dist[src_node as usize] = 0;
        touched.push(src_node);
        heap.push(Reverse((0, src_node)));
        let mut found: Vec<(u16, u16)> = Vec::new();

        while let Some(Reverse((d, u))) = heap.pop() {
            if d != dist[u as usize] {
                continue;
            }
            if d > TRANSFER_MAX_DIST_M {
                break;
            }
            if u >= road_node_count as u32 && u != src_node {
                let target_s = (u - road_node_count as u32) as u16;
                found.push((d as u16, target_s));
                // Do not expand through other stops (they aren't shortcuts beyond walk connectors)
            }
            let start = offsets[u as usize] as usize;
            let end = offsets[u as usize + 1] as usize;
            for ei in start..end {
                let v = targets[ei];
                let nd = d + weights[ei] as u32;
                if nd <= TRANSFER_MAX_DIST_M && nd < dist[v as usize] {
                    if dist[v as usize] == u32::MAX {
                        touched.push(v);
                    }
                    dist[v as usize] = nd;
                    heap.push(Reverse((nd, v)));
                }
            }
        }

        for n in touched.drain(..) {
            dist[n as usize] = u32::MAX;
        }
        heap.clear();

        found.sort_unstable();
        let src_is_metro = stops[s].is_metro;
        for (d, ts) in found {
            let dst_is_metro = stops[ts as usize].is_metro;
            match (src_is_metro, dst_is_metro) {
                (false, false) => bus_to_bus += 1,
                (false, true) => bus_to_metro += 1,
                (true, false) => metro_to_bus += 1,
                (true, true) => metro_to_metro += 1,
            }
            tr_targets.push(ts);
            tr_dists.push(d);
        }
        tr_offsets.push(tr_targets.len() as u32);
    }

    // 6. Serialize transfers.bin (MTRF v1)
    let mut tw = BufWriterLe::with_capacity(24 + tr_offsets.len() * 4 + tr_targets.len() * 4);
    tw.write_bytes(b"MTRF");
    tw.write_u16(1);
    tw.write_u16(0);
    tw.write_u32(stop_count as u32);
    tw.write_u32(tr_targets.len() as u32);
    tw.write_u16(TRANSFER_MAX_DIST_M as u16);
    tw.write_u16(0);
    for &off in &tr_offsets {
        tw.write_u32(off);
    }
    for &t in &tr_targets {
        tw.write_u16(t);
    }
    for &d in &tr_dists {
        tw.write_u16(d);
    }

    Ok(PackedGraph {
        graph_bin: gw.buf,
        geom_bin: mw.buf,
        transfers_bin: tw.buf,
        graph_stats: GraphStats {
            node_count,
            road_node_count,
            bus_stop_count,
            metro_stop_count,
            raw_road_edges,
            raw_walk_edges,
            raw_bus_edges_skipped,
            raw_metro_edges,
            dedup_edges: edges.len(),
            asymmetric_len_pairs,
            max_asymmetric_len_diff_m,
            raw_geom_edges,
            unique_polylines: poly_count,
            geom_diff_pairs,
            raw_geom_points,
            encoded_geom_bytes: poly_data.len(),
            bbox: [min_lat, min_lon, max_lat, max_lon],
        },
        transfer_stats: TransferStats {
            stop_count,
            max_dist_m: TRANSFER_MAX_DIST_M,
            connected_stops,
            isolated_stops_in_graph: isolated_stops,
            isolated_metro_stops: isolated_metro,
            total_directed_transfers: tr_targets.len(),
            bus_to_bus,
            bus_to_metro,
            metro_to_bus,
            metro_to_metro,
        },
        stops,
        gtfs_stop_to_idx,
        metro_id_to_idx,
        metro_edges,
    })
}
