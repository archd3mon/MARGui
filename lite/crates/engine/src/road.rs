use crate::format::{CursorLe, GeomStore, GEOM_NONE};
use crate::types::{haversine_m, EngineError};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const GRID_DIM: usize = 64;

pub struct RoadGraph {
    pub node_count: usize,
    pub road_node_count: usize,
    pub bus_stop_count: usize,
    pub metro_stop_count: usize,
    pub lat_e6: Vec<i32>,
    pub lon_e6: Vec<i32>,
    // CSR arrays (pedestrian undirected graph expanded from deduplicated edges)
    pub offsets: Vec<u32>,
    pub targets: Vec<u32>,
    pub length_m: Vec<u16>,
    /// bit 0 = walk connector (1) vs road (0)
    pub mode: Vec<u8>,
    pub geom_ref: Vec<u32>,
    /// bit 0 = edge was reversed from canonical (a < b) orientation
    pub edge_rev: Vec<u8>,
    // Uniform spatial grid over connected road nodes for fast nearest-node snapping
    grid_min_lat: i32,
    grid_min_lon: i32,
    grid_lat_step: i32,
    grid_lon_step: i32,
    grid_offsets: Vec<u32>,
    grid_nodes: Vec<u32>,
}

pub struct RoadScratch {
    dist: Vec<u32>,
    prev_node: Vec<u32>,
    prev_edge: Vec<u32>,
    touched: Vec<u32>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl RoadScratch {
    pub fn new(node_count: usize) -> Self {
        Self {
            dist: vec![u32::MAX; node_count],
            prev_node: vec![u32::MAX; node_count],
            prev_edge: vec![u32::MAX; node_count],
            touched: Vec::with_capacity(1024),
            heap: BinaryHeap::with_capacity(1024),
        }
    }

    pub fn clear(&mut self) {
        for &n in &self.touched {
            let idx = n as usize;
            self.dist[idx] = u32::MAX;
            self.prev_node[idx] = u32::MAX;
            self.prev_edge[idx] = u32::MAX;
        }
        self.touched.clear();
        self.heap.clear();
    }
}

pub struct ReachResult {
    pub stop_idx: u16,
    pub dist_m: u32,
    /// Path nodes from origin/src stop to target stop (forward order).
    pub nodes: Vec<u32>,
    /// CSR edge indices matching `nodes[i] -> nodes[i+1]` (len = nodes.len() - 1).
    pub edges: Vec<u32>,
}

impl RoadGraph {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MGRF", 1)?;
        let node_count = c.read_u32()? as usize;
        let road_node_count = c.read_u32()? as usize;
        let bus_stop_count = c.read_u32()? as usize;
        let metro_stop_count = c.read_u32()? as usize;
        let edge_count = c.read_u32()? as usize;

        let lat_e6 = c.read_i32_vec(node_count)?;
        let lon_e6 = c.read_i32_vec(node_count)?;
        let u_arr = c.read_u32_vec(edge_count)?;
        let v_arr = c.read_u32_vec(edge_count)?;
        let len_arr = c.read_u16_vec(edge_count)?;
        let mode_dir_arr = c.read_u8_vec(edge_count)?;
        let geom_arr = c.read_u32_vec(edge_count)?;

        let mut deg = vec![0u32; node_count];
        for i in 0..edge_count {
            deg[u_arr[i] as usize] += 1;
            deg[v_arr[i] as usize] += 1;
        }
        let mut offsets = vec![0u32; node_count + 1];
        for i in 0..node_count {
            offsets[i + 1] = offsets[i] + deg[i];
        }
        let adj_len = offsets[node_count] as usize;
        let mut targets = vec![0u32; adj_len];
        let mut length_m = vec![0u16; adj_len];
        let mut mode = vec![0u8; adj_len];
        let mut geom_ref = vec![GEOM_NONE; adj_len];
        let mut edge_rev = vec![0u8; adj_len];

        let mut cursor = offsets[..node_count].to_vec();
        for i in 0..edge_count {
            let u = u_arr[i] as usize;
            let v = v_arr[i] as usize;
            let len = len_arr[i];
            let m = mode_dir_arr[i] & 1;
            let g = geom_arr[i];

            let pu = cursor[u] as usize;
            targets[pu] = v as u32;
            length_m[pu] = len;
            mode[pu] = m;
            geom_ref[pu] = g;
            edge_rev[pu] = 0;
            cursor[u] += 1;

            let pv = cursor[v] as usize;
            targets[pv] = u as u32;
            length_m[pv] = len;
            mode[pv] = m;
            geom_ref[pv] = g;
            edge_rev[pv] = 1;
            cursor[v] += 1;
        }

        let (grid_min_lat, grid_min_lon, grid_lat_step, grid_lon_step, grid_offsets, grid_nodes) =
            Self::build_grid(road_node_count, &lat_e6, &lon_e6, &offsets);

        Ok(Self {
            node_count,
            road_node_count,
            bus_stop_count,
            metro_stop_count,
            lat_e6,
            lon_e6,
            offsets,
            targets,
            length_m,
            mode,
            geom_ref,
            edge_rev,
            grid_min_lat,
            grid_min_lon,
            grid_lat_step,
            grid_lon_step,
            grid_offsets,
            grid_nodes,
        })
    }

    /// Construct a tiny in-memory road graph for unit tests (no binary files needed).
    pub fn from_edges_for_test(
        node_coords: &[(f64, f64)],
        road_node_count: usize,
        bus_stop_count: usize,
        metro_stop_count: usize,
        undir_edges: &[(u32, u32, u16, u8)], // (u, v, len_m, mode: 0=road, 1=walk)
    ) -> Self {
        let node_count = node_coords.len();
        let lat_e6: Vec<i32> = node_coords
            .iter()
            .map(|c| (c.0 * 1_000_000.0).round() as i32)
            .collect();
        let lon_e6: Vec<i32> = node_coords
            .iter()
            .map(|c| (c.1 * 1_000_000.0).round() as i32)
            .collect();
        let mut deg = vec![0u32; node_count];
        for &(u, v, _, _) in undir_edges {
            deg[u as usize] += 1;
            deg[v as usize] += 1;
        }
        let mut offsets = vec![0u32; node_count + 1];
        for i in 0..node_count {
            offsets[i + 1] = offsets[i] + deg[i];
        }
        let adj_len = offsets[node_count] as usize;
        let mut targets = vec![0u32; adj_len];
        let mut length_m = vec![0u16; adj_len];
        let mut mode = vec![0u8; adj_len];
        let geom_ref = vec![GEOM_NONE; adj_len];
        let edge_rev = vec![0u8; adj_len];
        let mut cursor = offsets[..node_count].to_vec();
        for &(u, v, len, m) in undir_edges {
            let pu = cursor[u as usize] as usize;
            targets[pu] = v;
            length_m[pu] = len;
            mode[pu] = m;
            cursor[u as usize] += 1;
            let pv = cursor[v as usize] as usize;
            targets[pv] = u;
            length_m[pv] = len;
            mode[pv] = m;
            cursor[v as usize] += 1;
        }
        let (grid_min_lat, grid_min_lon, grid_lat_step, grid_lon_step, grid_offsets, grid_nodes) =
            Self::build_grid(road_node_count, &lat_e6, &lon_e6, &offsets);
        Self {
            node_count,
            road_node_count,
            bus_stop_count,
            metro_stop_count,
            lat_e6,
            lon_e6,
            offsets,
            targets,
            length_m,
            mode,
            geom_ref,
            edge_rev,
            grid_min_lat,
            grid_min_lon,
            grid_lat_step,
            grid_lon_step,
            grid_offsets,
            grid_nodes,
        }
    }

    fn build_grid(
        road_node_count: usize,
        lat_e6: &[i32],
        lon_e6: &[i32],
        offsets: &[u32],
    ) -> (i32, i32, i32, i32, Vec<u32>, Vec<u32>) {
        let mut min_lat = i32::MAX;
        let mut max_lat = i32::MIN;
        let mut min_lon = i32::MAX;
        let mut max_lon = i32::MIN;
        for i in 0..road_node_count {
            if offsets[i] == offsets[i + 1] {
                continue;
            }
            min_lat = min_lat.min(lat_e6[i]);
            max_lat = max_lat.max(lat_e6[i]);
            min_lon = min_lon.min(lon_e6[i]);
            max_lon = max_lon.max(lon_e6[i]);
        }
        if min_lat > max_lat {
            return (0, 0, 1, 1, vec![0; GRID_DIM * GRID_DIM + 1], Vec::new());
        }
        let lat_step = ((max_lat - min_lat) / GRID_DIM as i32).max(1) + 1;
        let lon_step = ((max_lon - min_lon) / GRID_DIM as i32).max(1) + 1;

        let cell_of = |i: usize| -> usize {
            let cy = ((lat_e6[i] - min_lat) / lat_step).clamp(0, GRID_DIM as i32 - 1) as usize;
            let cx = ((lon_e6[i] - min_lon) / lon_step).clamp(0, GRID_DIM as i32 - 1) as usize;
            cy * GRID_DIM + cx
        };

        let mut counts = vec![0u32; GRID_DIM * GRID_DIM];
        for i in 0..road_node_count {
            if offsets[i] == offsets[i + 1] {
                continue;
            }
            counts[cell_of(i)] += 1;
        }
        let mut grid_offsets = vec![0u32; GRID_DIM * GRID_DIM + 1];
        for c in 0..counts.len() {
            grid_offsets[c + 1] = grid_offsets[c] + counts[c];
        }
        let mut grid_nodes = vec![0u32; grid_offsets[counts.len()] as usize];
        let mut cur = grid_offsets[..counts.len()].to_vec();
        for i in 0..road_node_count {
            if offsets[i] == offsets[i + 1] {
                continue;
            }
            let cell = cell_of(i);
            grid_nodes[cur[cell] as usize] = i as u32;
            cur[cell] += 1;
        }
        (min_lat, min_lon, lat_step, lon_step, grid_offsets, grid_nodes)
    }

    #[inline]
    pub fn node_lat(&self, node: u32) -> f64 {
        self.lat_e6[node as usize] as f64 / 1_000_000.0
    }

    #[inline]
    pub fn node_lon(&self, node: u32) -> f64 {
        self.lon_e6[node as usize] as f64 / 1_000_000.0
    }

    #[inline]
    pub fn stop_count(&self) -> usize {
        self.bus_stop_count + self.metro_stop_count
    }

    #[inline]
    pub fn stop_to_node(&self, stop_idx: u16) -> u32 {
        self.road_node_count as u32 + stop_idx as u32
    }

    #[inline]
    pub fn is_stop_node(&self, node: u32) -> bool {
        node >= self.road_node_count as u32
    }

    /// Snap a WGS84 point to the nearest connected road node. Returns `(node_id, snap_dist_m)`.
    pub fn snap_nearest_road_node(&self, lat: f64, lon: f64) -> Option<(u32, f64)> {
        if self.grid_nodes.is_empty() {
            return None;
        }
        let qlat = (lat * 1_000_000.0).round() as i32;
        let qlon = (lon * 1_000_000.0).round() as i32;
        let cy0 = ((qlat - self.grid_min_lat) / self.grid_lat_step)
            .clamp(0, GRID_DIM as i32 - 1) as usize;
        let cx0 = ((qlon - self.grid_min_lon) / self.grid_lon_step)
            .clamp(0, GRID_DIM as i32 - 1) as usize;

        let mut best_node = u32::MAX;
        let mut best_dist = f64::MAX;

        // Cell physical size upper-bound check ensures expanding rings find true nearest node
        let cell_lat_m = (self.grid_lat_step as f64 / 1_000_000.0) * 111_320.0;
        let cell_lon_m = (self.grid_lon_step as f64 / 1_000_000.0) * 111_320.0 * lat.to_radians().cos();
        let min_cell_m = cell_lat_m.min(cell_lon_m).max(1.0);

        for ring in 0..GRID_DIM {
            if best_node != u32::MAX && (ring as f64 - 1.0).max(0.0) * min_cell_m > best_dist {
                break;
            }
            let y_lo = cy0.saturating_sub(ring);
            let y_hi = (cy0 + ring).min(GRID_DIM - 1);
            let x_lo = cx0.saturating_sub(ring);
            let x_hi = (cx0 + ring).min(GRID_DIM - 1);

            for y in y_lo..=y_hi {
                for x in x_lo..=x_hi {
                    if ring > 0 && y > y_lo && y < y_hi && x > x_lo && x < x_hi {
                        continue;
                    }
                    let cell = y * GRID_DIM + x;
                    let s = self.grid_offsets[cell] as usize;
                    let e = self.grid_offsets[cell + 1] as usize;
                    for &nid in &self.grid_nodes[s..e] {
                        let d = haversine_m(lat, lon, self.node_lat(nid), self.node_lon(nid));
                        if d < best_dist {
                            best_dist = d;
                            best_node = nid;
                        }
                    }
                }
            }
        }
        if best_node == u32::MAX {
            None
        } else {
            Some((best_node, best_dist))
        }
    }

    /// Bounded Dijkstra from `start_node` over the road+walk CSR graph up to `max_dist_m`.
    /// Returns every reachable transit stop with its exact road distance and path.
    pub fn find_reachable_stops(
        &self,
        start_node: u32,
        max_dist_m: u32,
        scratch: &mut RoadScratch,
    ) -> Vec<ReachResult> {
        scratch.clear();
        scratch.dist[start_node as usize] = 0;
        scratch.touched.push(start_node);
        scratch.heap.push(Reverse((0, start_node)));

        let mut stop_hits: Vec<(u16, u32)> = Vec::new();
        while let Some(Reverse((d, u))) = scratch.heap.pop() {
            if d != scratch.dist[u as usize] {
                continue;
            }
            if d > max_dist_m {
                break;
            }
            if self.is_stop_node(u) {
                let sidx = (u - self.road_node_count as u32) as u16;
                stop_hits.push((sidx, d));
                // Do not expand transit stops as shortcuts (only road nodes carry walks)
                if u != start_node {
                    continue;
                }
            }
            let s = self.offsets[u as usize] as usize;
            let e = self.offsets[u as usize + 1] as usize;
            for ei in s..e {
                let v = self.targets[ei];
                let nd = d + self.length_m[ei] as u32;
                if nd <= max_dist_m && nd < scratch.dist[v as usize] {
                    if scratch.dist[v as usize] == u32::MAX {
                        scratch.touched.push(v);
                    }
                    scratch.dist[v as usize] = nd;
                    scratch.prev_node[v as usize] = u;
                    scratch.prev_edge[v as usize] = ei as u32;
                    scratch.heap.push(Reverse((nd, v)));
                }
            }
        }

        let mut out = Vec::with_capacity(stop_hits.len());
        for (sidx, dist_m) in stop_hits {
            let target_node = self.stop_to_node(sidx);
            let (nodes, edges) = Self::reconstruct_path(start_node, target_node, scratch);
            out.push(ReachResult {
                stop_idx: sidx,
                dist_m,
                nodes,
                edges,
            });
        }
        out
    }

    /// Road-following A* walk shortest path between any two graph nodes.
    /// If `max_dist_m` is `Some(cap)`, aborts paths exceeding `cap`.
    pub fn shortest_walk_path(
        &self,
        src_node: u32,
        dst_node: u32,
        max_dist_m: Option<u32>,
        scratch: &mut RoadScratch,
    ) -> Option<(u32, Vec<u32>, Vec<u32>)> {
        if src_node == dst_node {
            return Some((0, vec![src_node], Vec::new()));
        }
        scratch.clear();
        let dlat = self.node_lat(dst_node);
        let dlon = self.node_lon(dst_node);
        let h0 = haversine_m(self.node_lat(src_node), self.node_lon(src_node), dlat, dlon) as u32;

        scratch.dist[src_node as usize] = 0;
        scratch.touched.push(src_node);
        scratch.heap.push(Reverse((h0, src_node)));

        while let Some(Reverse((_f, u))) = scratch.heap.pop() {
            let d = scratch.dist[u as usize];
            if u == dst_node {
                let (nodes, edges) = Self::reconstruct_path(src_node, dst_node, scratch);
                return Some((d, nodes, edges));
            }
            if let Some(cap) = max_dist_m {
                if d > cap {
                    return None;
                }
            }
            let s = self.offsets[u as usize] as usize;
            let e = self.offsets[u as usize + 1] as usize;
            for ei in s..e {
                let v = self.targets[ei];
                // Do not shortcut through unrelated transit stops
                if v != dst_node && self.is_stop_node(v) {
                    continue;
                }
                let nd = d + self.length_m[ei] as u32;
                if let Some(cap) = max_dist_m {
                    if nd > cap {
                        continue;
                    }
                }
                if nd < scratch.dist[v as usize] {
                    if scratch.dist[v as usize] == u32::MAX {
                        scratch.touched.push(v);
                    }
                    scratch.dist[v as usize] = nd;
                    scratch.prev_node[v as usize] = u;
                    scratch.prev_edge[v as usize] = ei as u32;
                    let h = haversine_m(self.node_lat(v), self.node_lon(v), dlat, dlon) as u32;
                    scratch.heap.push(Reverse((nd + h, v)));
                }
            }
        }
        None
    }

    fn reconstruct_path(src: u32, dst: u32, scratch: &RoadScratch) -> (Vec<u32>, Vec<u32>) {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut cur = dst;
        while cur != src {
            nodes.push(cur);
            let pe = scratch.prev_edge[cur as usize];
            let pn = scratch.prev_node[cur as usize];
            if pe == u32::MAX || pn == u32::MAX {
                break;
            }
            edges.push(pe);
            cur = pn;
        }
        nodes.push(src);
        nodes.reverse();
        edges.reverse();
        (nodes, edges)
    }

    /// Expand a node/edge sequence into `[lat, lon]` coordinates using delta-encoded `GeomStore`.
    pub fn expand_polyline(
        &self,
        nodes: &[u32],
        edges: &[u32],
        geom: &GeomStore,
        reverse: bool,
    ) -> Vec<[f64; 2]> {
        if nodes.is_empty() {
            return Vec::new();
        }
        let mut pts = Vec::with_capacity(nodes.len() * 2);
        if !reverse {
            pts.push([self.node_lat(nodes[0]), self.node_lon(nodes[0])]);
            for i in 0..edges.len() {
                let u = nodes[i];
                let v = nodes[i + 1];
                let ei = edges[i] as usize;
                let gref = self.geom_ref[ei];
                let rev = self.edge_rev[ei] != 0;
                if gref != GEOM_NONE {
                    geom.append_edge_interior(
                        gref,
                        self.lat_e6[u as usize],
                        self.lon_e6[u as usize],
                        self.lat_e6[v as usize],
                        self.lon_e6[v as usize],
                        rev,
                        &mut pts,
                    );
                }
                let end_pt = [self.node_lat(v), self.node_lon(v)];
                if pts.last() != Some(&end_pt) {
                    pts.push(end_pt);
                }
            }
        } else {
            pts.push([self.node_lat(*nodes.last().unwrap()), self.node_lon(*nodes.last().unwrap())]);
            for i in (0..edges.len()).rev() {
                let u = nodes[i];
                let v = nodes[i + 1];
                let ei = edges[i] as usize;
                let gref = self.geom_ref[ei];
                let rev = self.edge_rev[ei] == 0; // traversing edge backward relative to stored CSR dir
                if gref != GEOM_NONE {
                    geom.append_edge_interior(
                        gref,
                        self.lat_e6[v as usize],
                        self.lon_e6[v as usize],
                        self.lat_e6[u as usize],
                        self.lon_e6[u as usize],
                        rev,
                        &mut pts,
                    );
                }
                let end_pt = [self.node_lat(u), self.node_lon(u)];
                if pts.last() != Some(&end_pt) {
                    pts.push(end_pt);
                }
            }
        }
        pts
    }
}
