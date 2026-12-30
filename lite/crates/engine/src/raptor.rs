use crate::format::{GeomStore, StringTable};
use crate::road::{ReachResult, RoadGraph, RoadScratch};
use crate::timetable::{Timetable, Transfers, MODE_METRO};
use crate::transfers::get_transfer_time_mins;
use crate::types::{
    haversine_m, is_rush_hour, Leg, ModePreferences, NodeRef, Point, RouteOption, RouteRequest,
    RouteResponse, MAX_ACCESS_WALK_M, RUSH_HOUR_BUS_FACTOR, WALK_SPEED_MPS,
};
use std::collections::HashMap;

const MAX_ROUNDS: usize = 5; // up to 4 transfers (5 transit legs)
const MIN_TRANSFER_BUFFER_SEC: u32 = 60;
const MAX_RESULTS: usize = 4;
const INF: u32 = u32::MAX / 2;

#[derive(Clone, Copy)]
enum Pointer {
    None,
    Origin {
        access_idx: u16,
    },
    Transit {
        pattern_id: u16,
        board_stop: u16,
        board_pos: u16,
        alight_pos: u16,
        trip_start_sec: u32,
        route_idx: u16,
    },
    WalkTransfer {
        from_stop: u16,
        dist_m: u16,
    },
}

#[derive(Clone)]
struct RawJourney {
    arrival_sec: u32,
    transfers: u32,
    first_route_idx: Option<u16>,
    signature: Vec<(u8, u16, u16, u16)>, // (mode, route_idx, board_stop, alight_stop)
    legs: Vec<Leg>,
}

pub struct RaptorWorkspace {
    earliest: Vec<Vec<u32>>,   // [round][stop_idx]
    ptrs: Vec<Vec<Pointer>>,   // [round][stop_idx]
    best_any: Vec<u32>,        // best arrival across rounds <= k
    marked_transit: Vec<bool>, // stops improved by origin/transit in current round
    marked_list: Vec<u16>,
    next_transit_stops: Vec<u16>,
    pat_start_pos: Vec<u16>, // pattern_id -> earliest marked stop_pos
    pat_touched: Vec<u16>,
    road_scratch: RoadScratch,
}

impl RaptorWorkspace {
    pub fn new(node_count: usize, stop_count: usize, pattern_count: usize) -> Self {
        Self {
            earliest: vec![vec![INF; stop_count]; MAX_ROUNDS + 1],
            ptrs: vec![vec![Pointer::None; stop_count]; MAX_ROUNDS + 1],
            best_any: vec![INF; stop_count],
            marked_transit: vec![false; stop_count],
            marked_list: Vec::with_capacity(256),
            next_transit_stops: Vec::with_capacity(256),
            pat_start_pos: vec![u16::MAX; pattern_count],
            pat_touched: Vec::with_capacity(256),
            road_scratch: RoadScratch::new(node_count),
        }
    }

    fn reset(&mut self, stop_count: usize) {
        for r in 0..=MAX_ROUNDS {
            self.earliest[r][..stop_count].fill(INF);
            self.ptrs[r][..stop_count].fill(Pointer::None);
        }
        self.best_any[..stop_count].fill(INF);
        self.marked_transit[..stop_count].fill(false);
        self.marked_list.clear();
        self.next_transit_stops.clear();
        self.pat_touched.clear();
    }
}

pub struct Router {
    pub graph: RoadGraph,
    pub geom: GeomStore,
    pub timetable: Timetable,
    pub transfers: Transfers,
    pub strings: StringTable,
}

impl Router {
    pub fn route(&self, req: &RouteRequest, ws: &mut RaptorWorkspace) -> RouteResponse {
        let dep_sec = req.departure_time_sec.unwrap_or(9 * 3600);
        let prefs = &req.mode_preferences;
        let metro_hw = prefs
            .metro_headway_sec
            .unwrap_or(self.timetable.metro_default_headway_sec)
            .max(60);
        let mut warnings = Vec::new();

        if prefs.rush_hour_slowdown && is_rush_hour(dep_sec) {
            warnings.push(
                "Rush-hour bus slowdown active (1.35x bus in-vehicle time, 08:00-11:00 / 17:00-20:00 IST)."
                    .to_owned(),
            );
        }

        let Some((src_node, src_snap_m)) = self
            .graph
            .snap_nearest_road_node(req.source.lat, req.source.lng)
        else {
            warnings.push("No road network nodes loaded.".to_owned());
            return RouteResponse {
                routes: Vec::new(),
                warnings,
                departure_time_used: dep_sec,
            };
        };
        let Some((dst_node, dst_snap_m)) = self
            .graph
            .snap_nearest_road_node(req.destination.lat, req.destination.lng)
        else {
            warnings.push("No road network nodes loaded.".to_owned());
            return RouteResponse {
                routes: Vec::new(),
                warnings,
                departure_time_used: dep_sec,
            };
        };

        if src_snap_m > 1500.0 {
            warnings.push(format!(
                "Origin is {:.1} km from the Pune road graph; snapped to nearest road.",
                src_snap_m / 1000.0
            ));
        }
        if dst_snap_m > 1500.0 {
            warnings.push(format!(
                "Destination is {:.1} km from the Pune road graph; snapped to nearest road.",
                dst_snap_m / 1000.0
            ));
        }

        // Exact road-distance access & egress (up to 1.2 km)
        let access_stops =
            self.graph
                .find_reachable_stops(src_node, MAX_ACCESS_WALK_M, &mut ws.road_scratch);
        let egress_stops =
            self.graph
                .find_reachable_stops(dst_node, MAX_ACCESS_WALK_M, &mut ws.road_scratch);

        // Build fast lookup for egress stop -> index in `egress_stops`
        let mut egress_map: HashMap<u16, usize> = HashMap::with_capacity(egress_stops.len());
        for (i, eg) in egress_stops.iter().enumerate() {
            egress_map.insert(eg.stop_idx, i);
        }

        let mut journeys: Vec<RawJourney> = Vec::new();
        let mut seen_sigs: Vec<Vec<(u8, u16, u16, u16)>> = Vec::new();
        let mut banned_first_routes: Vec<u16> = Vec::new();

        if !access_stops.is_empty() && !egress_stops.is_empty() {
            // Pass 0: unconstrained Pareto set; passes 1..=3: cumulatively ban first-used route
            for _pass in 0..4 {
                let pass_journeys = self.run_raptor_pareto(
                    req,
                    dep_sec,
                    metro_hw,
                    prefs.rush_hour_slowdown,
                    prefs.exclude_metro,
                    &access_stops,
                    &egress_stops,
                    &egress_map,
                    src_snap_m,
                    dst_snap_m,
                    &banned_first_routes,
                    ws,
                );
                let mut best_first_route = None;
                for j in pass_journeys {
                    if best_first_route.is_none() {
                        best_first_route = j.first_route_idx;
                    }
                    if !seen_sigs.contains(&j.signature) {
                        seen_sigs.push(j.signature.clone());
                        journeys.push(j);
                    }
                }
                if let Some(fr) = best_first_route {
                    if !banned_first_routes.contains(&fr) {
                        banned_first_routes.push(fr);
                    } else {
                        break;
                    }
                } else {
                    break;
                }
                if journeys.len() >= MAX_RESULTS * 2 {
                    break;
                }
            }
        } else if access_stops.is_empty() || egress_stops.is_empty() {
            warnings.push(
                "No transit stop reachable within 1.2 km walking distance on roads.".to_owned(),
            );
        }

        // Direct road-following walking route: always returned if no transit option exists,
        // or if the walk itself is very short (< 1.5 km road distance).
        let straight_m = haversine_m(
            req.source.lat,
            req.source.lng,
            req.destination.lat,
            req.destination.lng,
        );
        let need_walk_fallback = journeys.is_empty() || straight_m < 1200.0;
        let walk_fallback = if need_walk_fallback {
            self.build_direct_walk_option(
                req.source,
                req.destination,
                src_node,
                dst_node,
                src_snap_m,
                dst_snap_m,
                ws,
            )
        } else {
            None
        };

        if journeys.is_empty() {
            if let Some(w_opt) = walk_fallback {
                warnings.push(
                    "No transit route found at the requested time; showing a road-following walking route."
                        .to_owned(),
                );
                return RouteResponse {
                    routes: vec![w_opt],
                    warnings,
                    departure_time_used: dep_sec,
                };
            }
            warnings.push("No route could be found between the selected points.".to_owned());
            return RouteResponse {
                routes: Vec::new(),
                warnings,
                departure_time_used: dep_sec,
            };
        }

        // Score, rank, assign labels, and cap at MAX_RESULTS (4)
        let mut ranked = self.score_and_rank(journeys, dep_sec, prefs);
        if let Some(w_opt) = walk_fallback {
            let best_transit_sec = ranked.first().map(|r| r.total_time_sec).unwrap_or(INF);
            if w_opt.total_time_sec <= best_transit_sec && ranked.len() < MAX_RESULTS {
                ranked.push(w_opt);
            }
        }
        ranked.truncate(MAX_RESULTS);

        RouteResponse {
            routes: ranked,
            warnings,
            departure_time_used: dep_sec,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_raptor_pareto(
        &self,
        req: &RouteRequest,
        dep_sec: u32,
        metro_hw: u32,
        rush_hour_slowdown: bool,
        exclude_metro: bool,
        access_stops: &[ReachResult],
        egress_stops: &[ReachResult],
        egress_map: &HashMap<u16, usize>,
        src_snap_m: f64,
        dst_snap_m: f64,
        banned_routes: &[u16],
        ws: &mut RaptorWorkspace,
    ) -> Vec<RawJourney> {
        let stop_count = self.timetable.stop_count;
        ws.reset(stop_count);

        // Round 0: exact origin road walk to each accessible stop
        for (idx, acc) in access_stops.iter().enumerate() {
            let walk_m = src_snap_m + acc.dist_m as f64;
            let walk_sec = (walk_m / WALK_SPEED_MPS).round() as u32;
            let arr = dep_sec + walk_sec;
            let s = acc.stop_idx as usize;
            if arr < ws.earliest[0][s] {
                ws.earliest[0][s] = arr;
                ws.best_any[s] = arr;
                ws.ptrs[0][s] = Pointer::Origin {
                    access_idx: idx as u16,
                };
                if !ws.marked_transit[s] {
                    ws.marked_transit[s] = true;
                    ws.marked_list.push(acc.stop_idx);
                }
            }
        }

        let mut best_target_arr = INF;
        let mut round_best_dest: Vec<(usize, u16, u32)> = Vec::with_capacity(MAX_ROUNDS);

        for k in 1..=MAX_ROUNDS {
            // 1. Collect patterns serving stops marked in previous round
            ws.pat_touched.clear();
            for &stop_idx in &ws.marked_list {
                let s = stop_idx as usize;
                let ps = self.timetable.stop_pat_offsets[s] as usize;
                let pe = self.timetable.stop_pat_offsets[s + 1] as usize;
                for i in ps..pe {
                    let pid = self.timetable.stop_pat_ids[i];
                    let pos = self.timetable.stop_pat_pos[i];
                    let cur = ws.pat_start_pos[pid as usize];
                    if cur == u16::MAX {
                        ws.pat_start_pos[pid as usize] = pos;
                        ws.pat_touched.push(pid);
                    } else if pos < cur {
                        ws.pat_start_pos[pid as usize] = pos;
                    }
                }
            }

            // Reset marks for round k
            for &s in &ws.marked_list {
                ws.marked_transit[s as usize] = false;
            }
            ws.marked_list.clear();
            ws.next_transit_stops.clear();

            // 2. Scan each touched pattern
            for idx in 0..ws.pat_touched.len() {
                let pid = ws.pat_touched[idx] as usize;
                let start_pos = ws.pat_start_pos[pid] as usize;
                ws.pat_start_pos[pid] = u16::MAX;

                let p_stops = self.timetable.pat_stops(pid);
                let p_rel = self.timetable.pat_rel_sec(pid);
                let is_metro = self.timetable.pattern_mode[pid] == MODE_METRO;
                if exclude_metro && is_metro {
                    continue;
                }
                let wait_buffer = if k > 1 { MIN_TRANSFER_BUFFER_SEC } else { 0 };

                let mut active_trip: Option<(u32, u16, u16, u16)> = None; // (trip_start, route_idx, board_stop, board_pos)

                for i in start_pos..p_stops.len() {
                    let stop = p_stops[i];
                    let s = stop as usize;

                    // 2a. Improve arrival at `stop` if currently riding a trip
                    if let Some((trip_start, route_idx, board_stop, board_pos)) = active_trip {
                        let raw_ride = (p_rel[i] - p_rel[board_pos as usize]) as f64;
                        let board_dep = trip_start + p_rel[board_pos as usize] as u32;
                        let ride_sec = if !is_metro && rush_hour_slowdown && is_rush_hour(board_dep)
                        {
                            (raw_ride * RUSH_HOUR_BUS_FACTOR).round() as u32
                        } else {
                            raw_ride as u32
                        };
                        let arr = board_dep + ride_sec;
                        if arr < ws.best_any[s] && arr < best_target_arr {
                            ws.earliest[k][s] = arr;
                            ws.best_any[s] = arr;
                            ws.ptrs[k][s] = Pointer::Transit {
                                pattern_id: pid as u16,
                                board_stop,
                                board_pos,
                                alight_pos: i as u16,
                                trip_start_sec: trip_start,
                                route_idx,
                            };
                            if !ws.marked_transit[s] {
                                ws.marked_transit[s] = true;
                                ws.marked_list.push(stop);
                                ws.next_transit_stops.push(stop);
                            }
                        }
                    }

                    // 2b. Try boarding an earlier catchable trip at `stop` from round k-1
                    let prev_arr = ws.earliest[k - 1][s];
                    if prev_arr < INF {
                        let min_dep = prev_arr + wait_buffer;
                        let can_improve = match active_trip {
                            None => true,
                            Some((cur_start, _, _, _)) => min_dep <= cur_start + p_rel[i] as u32,
                        };
                        if can_improve {
                            if let Some((cand_start, cand_route)) = self
                                .timetable
                                .find_earliest_trip(pid, i, min_dep, metro_hw, banned_routes)
                            {
                                let replace = match active_trip {
                                    None => true,
                                    Some((cur_start, _, _, _)) => cand_start < cur_start,
                                };
                                if replace {
                                    active_trip = Some((cand_start, cand_route, stop, i as u16));
                                }
                            }
                        }
                    }
                }
            }

            if ws.next_transit_stops.is_empty() {
                break;
            }

            // 3. Relax precomputed footpaths (≤ 300 m) only from stops reached by transit this round
            //    (prevents double-walking stop -> walk -> stop -> walk -> stop).
            let transit_count = ws.next_transit_stops.len();
            for ti in 0..transit_count {
                let from_stop = ws.next_transit_stops[ti];
                let from_arr = ws.earliest[k][from_stop as usize];
                if from_arr >= INF {
                    continue;
                }
                let (targets, dists) = self.transfers.neighbors(from_stop);
                for j in 0..targets.len() {
                    let to_stop = targets[j];
                    let dist_m = dists[j];
                    let walk_sec = (dist_m as f64 / WALK_SPEED_MPS).round() as u32;
                    let arr = from_arr + walk_sec;
                    let ts = to_stop as usize;
                    if arr < ws.best_any[ts] && arr < best_target_arr {
                        ws.earliest[k][ts] = arr;
                        ws.best_any[ts] = arr;
                        ws.ptrs[k][ts] = Pointer::WalkTransfer { from_stop, dist_m };
                        if !ws.marked_transit[ts] {
                            ws.marked_transit[ts] = true;
                            ws.marked_list.push(to_stop);
                        }
                    }
                }
            }

            // 4. Evaluate best destination arrival in round k (including egress walk)
            let mut round_best_s = u16::MAX;
            let mut round_best_arr = best_target_arr;
            for &s_u16 in &ws.marked_list {
                if let Some(&eg_i) = egress_map.get(&s_u16) {
                    let eg = &egress_stops[eg_i];
                    let eg_walk_m = eg.dist_m as f64 + dst_snap_m;
                    let eg_sec = (eg_walk_m / WALK_SPEED_MPS).round() as u32;
                    let total_arr = ws.earliest[k][s_u16 as usize] + eg_sec;
                    if total_arr < round_best_arr {
                        round_best_arr = total_arr;
                        round_best_s = s_u16;
                    }
                }
            }
            if round_best_s != u16::MAX {
                best_target_arr = round_best_arr;
                round_best_dest.push((k, round_best_s, round_best_arr));
            }
        }

        // Keep strict Pareto set over (arrival_time, transfers = k - 1).
        // Because rounds are ascending in k, any later round kept strictly beat earlier arrivals.
        let mut out = Vec::with_capacity(round_best_dest.len());
        for (k, dest_stop, total_arr) in round_best_dest {
            if let Some(j) = self.reconstruct_journey(
                req,
                k,
                dest_stop,
                total_arr,
                access_stops,
                egress_stops,
                egress_map,
                src_snap_m,
                dst_snap_m,
                rush_hour_slowdown,
                ws,
            ) {
                out.push(j);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn reconstruct_journey(
        &self,
        req: &RouteRequest,
        start_k: usize,
        dest_stop: u16,
        total_arr: u32,
        access_stops: &[ReachResult],
        egress_stops: &[ReachResult],
        egress_map: &HashMap<u16, usize>,
        src_snap_m: f64,
        dst_snap_m: f64,
        rush_hour_slowdown: bool,
        ws: &mut RaptorWorkspace,
    ) -> Option<RawJourney> {
        let mut legs: Vec<Leg> = Vec::new();
        let mut signature: Vec<(u8, u16, u16, u16)> = Vec::new();

        // Final egress walk leg (alighting stop -> snapped dst road -> exact destination coord)
        let eg_i = *egress_map.get(&dest_stop)?;
        let eg = &egress_stops[eg_i];
        let eg_len_m = eg.dist_m as f64 + dst_snap_m;
        if eg_len_m > 1.0 {
            let mut path = self
                .graph
                .expand_polyline(&eg.nodes, &eg.edges, &self.geom, true);
            let dst_pt = [req.destination.lat, req.destination.lng];
            if path.last() != Some(&dst_pt) {
                path.push(dst_pt);
            }
            let dur = eg_len_m / WALK_SPEED_MPS;
            legs.push(Leg {
                mode: "walk".to_owned(),
                line: String::new(),
                from_node: self.stop_ref(dest_stop),
                to_node: NodeRef {
                    name: "Destination".to_owned(),
                    lat: req.destination.lat,
                    lon: req.destination.lng,
                },
                length_m: round1(eg_len_m),
                duration_sec: round1(dur),
                duration_mins: (dur / 60.0).ceil().max(1.0) as u32,
                depart_sec: None,
                arrive_sec: None,
                stops_count: None,
                path,
            });
        }

        // Trace back pointers (storing pattern_id directly — zero linear search!)
        let mut curr_stop = dest_stop;
        let mut curr_k = start_k;
        let mut guard = 0usize;

        while guard < 16 {
            guard += 1;
            let ptr = ws.ptrs[curr_k][curr_stop as usize];
            match ptr {
                Pointer::None => return None,
                Pointer::Origin { access_idx } => {
                    let acc = &access_stops[access_idx as usize];
                    let acc_len_m = src_snap_m + acc.dist_m as f64;
                    if acc_len_m > 1.0 {
                        let mut path = Vec::with_capacity(acc.nodes.len() + 2);
                        let src_pt = [req.source.lat, req.source.lng];
                        path.push(src_pt);
                        let road_pts =
                            self.graph
                                .expand_polyline(&acc.nodes, &acc.edges, &self.geom, false);
                        for pt in road_pts {
                            if path.last() != Some(&pt) {
                                path.push(pt);
                            }
                        }
                        let dur = acc_len_m / WALK_SPEED_MPS;
                        legs.push(Leg {
                            mode: "walk".to_owned(),
                            line: String::new(),
                            from_node: NodeRef {
                                name: "Origin".to_owned(),
                                lat: req.source.lat,
                                lon: req.source.lng,
                            },
                            to_node: self.stop_ref(curr_stop),
                            length_m: round1(acc_len_m),
                            duration_sec: round1(dur),
                            duration_mins: (dur / 60.0).ceil().max(1.0) as u32,
                            depart_sec: None,
                            arrive_sec: None,
                            stops_count: None,
                            path,
                        });
                    }
                    break;
                }
                Pointer::WalkTransfer { from_stop, dist_m } => {
                    let from_node = self.graph.stop_to_node(from_stop);
                    let to_node = self.graph.stop_to_node(curr_stop);
                    let (len_m, path) = if let Some((d, nodes, edges)) =
                        self.graph.shortest_walk_path(
                            from_node,
                            to_node,
                            Some(dist_m as u32 + 50),
                            &mut ws.road_scratch,
                        ) {
                        (
                            d as f64,
                            self.graph
                                .expand_polyline(&nodes, &edges, &self.geom, false),
                        )
                    } else {
                        let a = self.stop_ref(from_stop);
                        let b = self.stop_ref(curr_stop);
                        (dist_m as f64, vec![[a.lat, a.lon], [b.lat, b.lon]])
                    };
                    let dur = len_m / WALK_SPEED_MPS;
                    legs.push(Leg {
                        mode: "walk".to_owned(),
                        line: String::new(),
                        from_node: self.stop_ref(from_stop),
                        to_node: self.stop_ref(curr_stop),
                        length_m: round1(len_m),
                        duration_sec: round1(dur),
                        duration_mins: (dur / 60.0).ceil().max(1.0) as u32,
                        depart_sec: None,
                        arrive_sec: None,
                        stops_count: None,
                        path,
                    });
                    curr_stop = from_stop;
                }
                Pointer::Transit {
                    pattern_id,
                    board_stop,
                    board_pos,
                    alight_pos,
                    trip_start_sec,
                    route_idx,
                } => {
                    let pid = pattern_id as usize;
                    let p_stops = self.timetable.pat_stops(pid);
                    let p_rel = self.timetable.pat_rel_sec(pid);
                    let is_metro = self.timetable.pattern_mode[pid] == MODE_METRO;
                    let mode_u8 = u8::from(is_metro);

                    let b_pos = board_pos as usize;
                    let a_pos = alight_pos as usize;
                    let dep_t = trip_start_sec + p_rel[b_pos] as u32;
                    let raw_ride = (p_rel[a_pos] - p_rel[b_pos]) as f64;
                    let ride_sec = if !is_metro && rush_hour_slowdown && is_rush_hour(dep_t) {
                        (raw_ride * RUSH_HOUR_BUS_FACTOR).round()
                    } else {
                        raw_ride
                    };
                    let arr_t = dep_t + ride_sec as u32;

                    // Polyline & length along actual stop sequence
                    let mut path: Vec<[f64; 2]> = Vec::with_capacity(a_pos - b_pos + 1);
                    let mut length_m = 0.0f64;
                    for &sidx in &p_stops[b_pos..=a_pos] {
                        let n = self.graph.stop_to_node(sidx);
                        let pt = [self.graph.node_lat(n), self.graph.node_lon(n)];
                        if let Some(&prev) = path.last() {
                            length_m += haversine_m(prev[0], prev[1], pt[0], pt[1]);
                        }
                        path.push(pt);
                    }

                    let line_id = self.timetable.route_short_name_id[route_idx as usize];
                    let line = self.strings.get(line_id).to_owned();

                    signature.push((mode_u8, route_idx, board_stop, curr_stop));
                    legs.push(Leg {
                        mode: if is_metro { "metro" } else { "bus" }.to_owned(),
                        line,
                        from_node: self.stop_ref(board_stop),
                        to_node: self.stop_ref(curr_stop),
                        length_m: round1(length_m),
                        duration_sec: round1(ride_sec),
                        duration_mins: (ride_sec / 60.0).ceil().max(1.0) as u32,
                        depart_sec: Some(dep_t),
                        arrive_sec: Some(arr_t),
                        stops_count: Some((a_pos - b_pos + 1) as u32),
                        path,
                    });

                    curr_stop = board_stop;
                    if curr_k == 0 {
                        return None;
                    }
                    curr_k -= 1;
                }
            }
        }

        legs.reverse();
        signature.reverse();
        if signature.is_empty() {
            return None;
        }
        let first_route_idx = Some(signature[0].1);
        let transfers = signature.len().saturating_sub(1) as u32;

        Some(RawJourney {
            arrival_sec: total_arr,
            transfers,
            first_route_idx,
            signature,
            legs,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_direct_walk_option(
        &self,
        source: Point,
        destination: Point,
        src_node: u32,
        dst_node: u32,
        src_snap_m: f64,
        dst_snap_m: f64,
        ws: &mut RaptorWorkspace,
    ) -> Option<RouteOption> {
        let (road_m, mut path) = if let Some((d, nodes, edges)) =
            self.graph
                .shortest_walk_path(src_node, dst_node, None, &mut ws.road_scratch)
        {
            (
                d as f64,
                self.graph
                    .expand_polyline(&nodes, &edges, &self.geom, false),
            )
        } else {
            return None;
        };
        let src_pt = [source.lat, source.lng];
        let dst_pt = [destination.lat, destination.lng];
        if path.first() != Some(&src_pt) {
            path.insert(0, src_pt);
        }
        if path.last() != Some(&dst_pt) {
            path.push(dst_pt);
        }
        let total_m = src_snap_m + road_m + dst_snap_m;
        let dur = total_m / WALK_SPEED_MPS;
        let total_mins = (dur / 60.0).ceil().max(1.0) as u32;

        Some(RouteOption {
            route_id: "walk_direct".to_owned(),
            route_type: "walk".to_owned(),
            total_time_mins: total_mins,
            total_time_sec: dur.round() as u32,
            transfers: 0,
            total_walk_m: total_m.round() as u32,
            uses_metro: false,
            score: round2(dur / 60.0),
            legs: vec![Leg {
                mode: "walk".to_owned(),
                line: String::new(),
                from_node: NodeRef {
                    name: "Origin".to_owned(),
                    lat: source.lat,
                    lon: source.lng,
                },
                to_node: NodeRef {
                    name: "Destination".to_owned(),
                    lat: destination.lat,
                    lon: destination.lng,
                },
                length_m: round1(total_m),
                duration_sec: round1(dur),
                duration_mins: total_mins,
                depart_sec: None,
                arrive_sec: None,
                stops_count: None,
                path,
            }],
        })
    }

    fn score_and_rank(
        &self,
        journeys: Vec<RawJourney>,
        dep_sec: u32,
        prefs: &ModePreferences,
    ) -> Vec<RouteOption> {
        let (bus_pen, metro_pen, walk_pen_unit) = {
            let mut bp = 4.0;
            let mut mp = 0.5;
            let mut wp = 8.0;
            if prefs.prefer_metro {
                mp = 0.0;
                bp = 8.0;
            }
            if prefs.prefer_bus {
                bp = 0.0;
                mp = 8.0;
            }
            if prefs.avoid_walking {
                wp = 24.0;
            }
            (bp, mp, wp)
        };

        let mut options: Vec<RouteOption> = journeys
            .into_iter()
            .enumerate()
            .map(|(i, j)| {
                let total_time_sec = j.arrival_sec.saturating_sub(dep_sec);
                let total_time_mins_f = total_time_sec as f64 / 60.0;
                let mut total_walk_m = 0.0f64;
                let mut total_dist_m = 0.0f64;
                let mut uses_metro = false;
                let mut mode_pen = 0.0f64;
                let mut transfer_pen = 0.0f64;
                let mut last_mode: Option<&str> = None;

                for leg in &j.legs {
                    total_dist_m += leg.length_m;
                    match leg.mode.as_str() {
                        "walk" => {
                            total_walk_m += leg.length_m;
                            mode_pen += walk_pen_unit;
                        }
                        "metro" => {
                            uses_metro = true;
                            mode_pen += metro_pen;
                            if let Some(pm) = last_mode {
                                transfer_pen +=
                                    get_transfer_time_mins(pm, "metro", &leg.from_node.name);
                            }
                            last_mode = Some("metro");
                        }
                        _ => {
                            mode_pen += bus_pen;
                            if let Some(pm) = last_mode {
                                transfer_pen +=
                                    get_transfer_time_mins(pm, "bus", &leg.from_node.name);
                            }
                            last_mode = Some("bus");
                        }
                    }
                }

                if total_dist_m < 5000.0 && j.transfers >= 1 {
                    transfer_pen += j.transfers as f64 * 15.0;
                }
                let walk_excess_pen = if total_walk_m > 800.0 {
                    ((total_walk_m - 800.0) / 1000.0) * 12.0
                } else {
                    0.0
                };
                let comfort = (if uses_metro && !prefs.prefer_bus {
                    -15.0
                } else {
                    0.0
                }) + (if j.transfers == 0 { -20.0 } else { 0.0 });

                let score = total_time_mins_f + transfer_pen + mode_pen + walk_excess_pen + comfort;

                // Deterministic route ID from signature
                let sig_tag = j
                    .signature
                    .iter()
                    .map(|(m, r, _, _)| format!("{}{}", if *m == 1 { "m" } else { "b" }, r))
                    .collect::<Vec<_>>()
                    .join("-");
                RouteOption {
                    route_id: format!("r{}_{}", i + 1, sig_tag),
                    route_type: String::new(),
                    total_time_mins: total_time_mins_f.ceil().max(1.0) as u32,
                    total_time_sec,
                    transfers: j.transfers,
                    total_walk_m: total_walk_m.round() as u32,
                    uses_metro,
                    score: round2(score),
                    legs: j.legs,
                }
            })
            .collect();

        options.sort_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.total_time_sec.cmp(&b.total_time_sec))
                .then_with(|| a.route_id.cmp(&b.route_id))
        });

        if !options.is_empty() {
            // Metro promotion (matching ranker.py) when not explicitly preferring bus
            if !prefs.prefer_bus {
                let fastest_min = options.iter().map(|r| r.total_time_mins).min().unwrap();
                if let Some(pos) = options
                    .iter()
                    .position(|r| r.uses_metro && r.total_time_mins <= fastest_min + 15)
                {
                    let promoted = options.remove(pos);
                    options.insert(0, promoted);
                }
            }

            options[0].route_type = "recommended".to_owned();
            if let Some(idx) = options
                .iter()
                .enumerate()
                .min_by_key(|(_, r)| r.total_time_sec)
                .map(|(i, _)| i)
            {
                if options[idx].route_type.is_empty() {
                    options[idx].route_type = "fastest".to_owned();
                }
            }
            if let Some(idx) = options
                .iter()
                .enumerate()
                .min_by_key(|(_, r)| (r.transfers, r.total_time_sec))
                .map(|(i, _)| i)
            {
                if options[idx].route_type.is_empty() {
                    options[idx].route_type = "least_transfers".to_owned();
                }
            }
            if let Some(idx) = options
                .iter()
                .enumerate()
                .min_by_key(|(_, r)| (r.total_walk_m, r.total_time_sec))
                .map(|(i, _)| i)
            {
                if options[idx].route_type.is_empty() {
                    options[idx].route_type = "least_walking".to_owned();
                }
            }
            for r in &mut options {
                if r.route_type.is_empty() {
                    r.route_type = "alternative".to_owned();
                }
            }
        }
        options
    }

    fn stop_ref(&self, stop_idx: u16) -> NodeRef {
        let n = self.graph.stop_to_node(stop_idx);
        let nid = self.timetable.stop_name_id[stop_idx as usize];
        NodeRef {
            name: self.strings.get(nid).to_owned(),
            lat: self.graph.node_lat(n),
            lon: self.graph.node_lon(n),
        }
    }
}

#[inline]
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
