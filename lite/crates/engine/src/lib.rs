pub mod format;
pub mod raptor;
pub mod road;
pub mod search;
pub mod timetable;
pub mod transfers;
pub mod types;

pub use format::{GeomStore, StringTable};
pub use raptor::{RaptorWorkspace, Router};
pub use road::RoadGraph;
pub use search::SearchIndex;
pub use timetable::{Timetable, Transfers};
pub use types::{
    EngineError, Leg, ModePreferences, NodeRef, Place, Point, RouteOption, RouteRequest,
    RouteResponse,
};

/// High-level wrapper combining the core routing engine + optional lazy search index.
pub struct MargEngine {
    pub router: Router,
    pub workspace: RaptorWorkspace,
    pub search: Option<SearchIndex>,
}

impl MargEngine {
    pub fn load_core(
        graph_bytes: &[u8],
        geom_bytes: &[u8],
        timetable_bytes: &[u8],
        transfers_bytes: &[u8],
        strings_bytes: &[u8],
    ) -> Result<Self, EngineError> {
        let graph = RoadGraph::from_bytes(graph_bytes)?;
        let geom = GeomStore::from_bytes(geom_bytes)?;
        let timetable = Timetable::from_bytes(timetable_bytes)?;
        let transfers = Transfers::from_bytes(transfers_bytes)?;
        let strings = StringTable::from_standalone_bytes(strings_bytes)?;
        let workspace =
            RaptorWorkspace::new(graph.node_count, timetable.stop_count, timetable.pattern_count);
        Ok(Self {
            router: Router {
                graph,
                geom,
                timetable,
                transfers,
                strings,
            },
            workspace,
            search: None,
        })
    }

    pub fn load_search(&mut self, search_bytes: &[u8]) -> Result<usize, EngineError> {
        let idx = SearchIndex::from_bytes(search_bytes)?;
        let count = idx.len();
        self.search = Some(idx);
        Ok(count)
    }

    pub fn route(&mut self, req: &RouteRequest) -> RouteResponse {
        self.router.route(req, &mut self.workspace)
    }

    pub fn search_places(&self, query: &str, limit: usize) -> Vec<Place> {
        match &self.search {
            Some(s) => s.search(query, limit),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiny hand-made multimodal network:
    ///   Road nodes: 0(R0), 1(R1), 2(R2), 3(R3)
    ///   Bus stops:  4=S0(A), 5=S1(B), 6=S2(C)  (stop_idx 0, 1, 2)
    ///   Metro stns: 7=M0(M_A), 8=M1(M_C)       (stop_idx 3, 4)
    ///
    ///   Bus Route 1 (express):  S0 -> S2 (300 s), trips at 09:00:00 (32400) and 09:30:00 (34200)
    ///   Bus Route 2 (local):    S0 -> S1 -> S2 (240 + 240 = 480 s), trips at 09:05:00, 09:20:00
    ///   Bus Route 3 (feeder):   S1 -> S2 (180 s), trips at 09:10:00, 09:25:00
    ///   Metro Line (Purple):    M0 -> M1 (150 s), headway 420 s from 06:00..22:00
    ///   Transfer footpath:      S1 <-> M0 (120 m)
    fn build_tiny_engine() -> MargEngine {
        let coords = vec![
            (18.5200, 73.8500), // 0: R0 (near S0 & M0)
            (18.5250, 73.8550), // 1: R1 (near S1)
            (18.5300, 73.8600), // 2: R2 (near S2 & M1)
            (18.5600, 73.9200), // 3: R3 (far away, no stops within 1.2 km)
            (18.5205, 73.8502), // 4: stop 0 = S0
            (18.5252, 73.8552), // 5: stop 1 = S1
            (18.5304, 73.8602), // 6: stop 2 = S2
            (18.5208, 73.8505), // 7: stop 3 = M0
            (18.5308, 73.8605), // 8: stop 4 = M1
        ];
        let edges = vec![
            (0, 4, 80, 1),   // R0 <-> S0
            (0, 7, 150, 1),  // R0 <-> M0
            (1, 5, 60, 1),   // R1 <-> S1
            (2, 6, 70, 1),   // R2 <-> S2
            (2, 8, 120, 1),  // R2 <-> M1
            (0, 1, 700, 0),  // road R0 <-> R1
            (1, 2, 700, 0),  // road R1 <-> R2
            (2, 3, 7000, 0), // road R2 <-> R3 (long walk, beyond 1.2km stop access)
        ];
        let graph = RoadGraph::from_edges_for_test(&coords, 4, 3, 2, &edges);

        let names = [
            "Stop A",
            "Stop B",
            "Stop C",
            "Metro A",
            "Metro C",
            "101",
            "Bus 101 Express",
            "202",
            "Bus 202 Local",
            "303",
            "Bus 303 Feeder",
            "Purple Metro",
            "Pune Metro Purple Line",
        ];
        let mut s_offsets = vec![0u32];
        let mut s_data = Vec::new();
        for name in &names {
            s_data.extend_from_slice(name.as_bytes());
            s_offsets.push(s_data.len() as u32);
        }
        // Build standalone MSTR bytes
        let mut mstr = Vec::new();
        mstr.extend_from_slice(b"MSTR");
        mstr.extend_from_slice(&1u16.to_le_bytes());
        mstr.extend_from_slice(&0u16.to_le_bytes());
        mstr.extend_from_slice(&(names.len() as u32).to_le_bytes());
        mstr.extend_from_slice(&(s_data.len() as u32).to_le_bytes());
        for o in &s_offsets {
            mstr.extend_from_slice(&o.to_le_bytes());
        }
        mstr.extend_from_slice(&s_data);
        let strings = StringTable::from_standalone_bytes(&mstr).unwrap();

        // Build timetable directly
        // Patterns: 0=Bus101 [0,2], 1=Bus202 [0,1,2], 2=Bus303 [1,2], 3=Metro [3,4]
        let timetable = Timetable {
            stop_count: 5,
            route_count: 4,
            pattern_count: 4,
            metro_default_headway_sec: 420,
            metro_service_start_sec: 6 * 3600,
            metro_service_end_sec: 22 * 3600,
            stop_name_id: vec![0, 1, 2, 3, 4],
            stop_pat_offsets: vec![0, 2, 4, 7, 8, 9],
            stop_pat_ids: vec![0, 1, 1, 2, 0, 1, 2, 3, 3],
            stop_pat_pos: vec![0, 0, 1, 0, 1, 2, 1, 0, 1],
            route_short_name_id: vec![5, 7, 9, 11],
            route_long_name_id: vec![6, 8, 10, 12],
            route_mode: vec![0, 0, 0, 1],
            pattern_mode: vec![0, 0, 0, 1],
            pattern_stop_offsets: vec![0, 2, 5, 7, 9],
            pattern_stops: vec![0, 2, 0, 1, 2, 1, 2, 3, 4],
            pattern_rel_sec: vec![0, 300, 0, 240, 480, 0, 180, 0, 150],
            pattern_trip_offsets: vec![0, 2, 4, 6, 7],
            trip_start_sec: vec![32400, 34200, 32700, 33600, 33000, 33900, 0],
            trip_route_idx: vec![0, 0, 1, 1, 2, 2, 3],
        };

        let transfers = Transfers {
            stop_count: 5,
            max_dist_m: 300,
            offsets: vec![0, 0, 1, 1, 2, 2],
            targets: vec![3, 1],
            dist_m: vec![120, 120],
        };

        let workspace = RaptorWorkspace::new(graph.node_count, 5, 4);
        MargEngine {
            router: Router {
                graph,
                geom: GeomStore::empty(),
                timetable,
                transfers,
                strings,
            },
            workspace,
            search: None,
        }
    }

    #[test]
    fn finds_bus_and_metro_with_exact_origin_coords_and_no_duplicate_walks() {
        let mut eng = build_tiny_engine();
        let src = Point {
            lat: 18.5198,
            lng: 73.8498,
        };
        let dst = Point {
            lat: 18.5302,
            lng: 73.8602,
        };
        let resp = eng.route(&RouteRequest {
            source: src,
            destination: dst,
            departure_time_sec: Some(32400), // 09:00:00
            mode_preferences: ModePreferences::default(),
        });
        assert!(resp.routes.len() >= 2, "expected multiple distinct options");
        assert!(resp.routes.len() <= 4);

        // Must have a metro option and at least one bus option
        assert!(resp.routes.iter().any(|r| r.uses_metro));
        assert!(resp.routes.iter().any(|r| !r.uses_metro));

        // Verify Origin/Destination coords are the user's points (not stop coords) & no consecutive duplicate walk legs
        for r in &resp.routes {
            let first = &r.legs[0];
            assert_eq!(first.mode, "walk");
            assert_eq!(first.from_node.name, "Origin");
            assert!((first.from_node.lat - src.lat).abs() < 1e-6);
            assert!((first.from_node.lon - src.lng).abs() < 1e-6);

            let last = r.legs.last().unwrap();
            assert_eq!(last.mode, "walk");
            assert_eq!(last.to_node.name, "Destination");
            assert!((last.to_node.lat - dst.lat).abs() < 1e-6);
            assert!((last.to_node.lon - dst.lng).abs() < 1e-6);

            for w in r.legs.windows(2) {
                assert!(
                    !(w[0].mode == "walk" && w[1].mode == "walk"),
                    "duplicate consecutive walk legs found in {}",
                    r.route_id
                );
            }
        }
    }

    #[test]
    fn departure_time_uses_seconds_not_hour_truncation() {
        let mut eng = build_tiny_engine();
        let src = Point {
            lat: 18.5200,
            lng: 73.8500,
        };
        let dst = Point {
            lat: 18.5300,
            lng: 73.8600,
        };
        // At 09:01:00 (32460), you cannot catch the 09:00:00 Bus 101 anymore;
        // earliest Bus 101 is 09:30:00 (34200).
        let resp = eng.route(&RouteRequest {
            source: src,
            destination: dst,
            departure_time_sec: Some(32460),
            mode_preferences: ModePreferences {
                prefer_bus: true,
                ..Default::default()
            },
        });
        assert_eq!(resp.departure_time_used, 32460);
        let bus101 = resp
            .routes
            .iter()
            .find(|r| r.legs.iter().any(|l| l.line == "101"));
        if let Some(r) = bus101 {
            let leg = r.legs.iter().find(|l| l.line == "101").unwrap();
            assert_eq!(leg.depart_sec, Some(34200));
        }
    }

    #[test]
    fn falls_back_to_road_following_walk_when_no_transit() {
        let mut eng = build_tiny_engine();
        // Depart at 23:30:00 (no bus or metro left) and go to R3 (no stops near R3)
        let resp = eng.route(&RouteRequest {
            source: Point {
                lat: 18.5200,
                lng: 73.8500,
            },
            destination: Point {
                lat: 18.5600,
                lng: 73.9200,
            },
            departure_time_sec: Some(23 * 3600 + 1800),
            mode_preferences: ModePreferences::default(),
        });
        assert_eq!(resp.routes.len(), 1);
        assert_eq!(resp.routes[0].route_type, "walk");
        assert!(resp.routes[0].legs[0].path.len() >= 4); // follows R0->R1->R2->R3
        assert!(!resp.warnings.is_empty());
    }

    #[test]
    fn rush_hour_slowdown_is_explicit_and_off_by_default() {
        let mut eng = build_tiny_engine();
        let req_off = RouteRequest {
            source: Point {
                lat: 18.5200,
                lng: 73.8500,
            },
            destination: Point {
                lat: 18.5300,
                lng: 73.8600,
            },
            departure_time_sec: Some(32280), // 08:58:00 (catch 09:00 bus 101)
            mode_preferences: ModePreferences {
                prefer_bus: true,
                rush_hour_slowdown: false,
                ..Default::default()
            },
        };
        let mut req_on = req_off.clone();
        req_on.mode_preferences.rush_hour_slowdown = true;

        let r_off = eng.route(&req_off);
        let r_on = eng.route(&req_on);
        let b_off = r_off
            .routes
            .iter()
            .flat_map(|r| &r.legs)
            .find(|l| l.line == "101")
            .expect("bus 101 off");
        let b_on = r_on
            .routes
            .iter()
            .flat_map(|r| &r.legs)
            .find(|l| l.line == "101")
            .expect("bus 101 on");
        assert_eq!(b_off.duration_sec, 300.0);
        assert_eq!(b_on.duration_sec, 405.0); // 300 * 1.35
    }

    #[test]
    fn metro_headway_is_configurable() {
        let mut eng = build_tiny_engine();
        let r_fast = eng.route(&RouteRequest {
            source: Point {
                lat: 18.5200,
                lng: 73.8500,
            },
            destination: Point {
                lat: 18.5300,
                lng: 73.8600,
            },
            departure_time_sec: Some(32400),
            mode_preferences: ModePreferences {
                prefer_metro: true,
                metro_headway_sec: Some(180),
                ..Default::default()
            },
        });
        let r_slow = eng.route(&RouteRequest {
            source: Point {
                lat: 18.5200,
                lng: 73.8500,
            },
            destination: Point {
                lat: 18.5300,
                lng: 73.8600,
            },
            departure_time_sec: Some(32400),
            mode_preferences: ModePreferences {
                prefer_metro: true,
                metro_headway_sec: Some(900),
                ..Default::default()
            },
        });
        let m_fast = r_fast
            .routes
            .iter()
            .find(|r| r.uses_metro)
            .unwrap()
            .legs
            .iter()
            .find(|l| l.mode == "metro")
            .unwrap()
            .depart_sec
            .unwrap();
        let m_slow = r_slow
            .routes
            .iter()
            .find(|r| r.uses_metro)
            .unwrap()
            .legs
            .iter()
            .find(|l| l.mode == "metro")
            .unwrap()
            .depart_sec
            .unwrap();
        assert!(m_slow >= m_fast);
    }

    #[test]
    fn binary_search_handles_empty_and_after_last_trip() {
        let eng = build_tiny_engine();
        assert_eq!(
            eng.router.timetable.find_earliest_trip(0, 0, 32400, 420, &[]),
            Some((32400, 0))
        );
        assert_eq!(
            eng.router.timetable.find_earliest_trip(0, 0, 32401, 420, &[]),
            Some((34200, 0))
        );
        assert_eq!(
            eng.router.timetable.find_earliest_trip(0, 0, 34201, 420, &[]),
            None
        );
        // Metro headway 420s starting 21600
        assert_eq!(
            eng.router.timetable.find_earliest_trip(3, 0, 21601, 420, &[]),
            Some((22020, 3))
        );
    }

    #[test]
    fn pink_line_non_operational_stations_are_excluded_from_packed_routing() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let data_dir = manifest_dir.join("../../data/out");
        let pink_json_path = manifest_dir.join("../../data/pink_line.json");
        if !data_dir.join("meta.json").exists() || !pink_json_path.exists() {
            return;
        }

        let pink_raw = std::fs::read_to_string(&pink_json_path).expect("read pink_line.json");
        let pink_val: serde_json::Value = serde_json::from_str(&pink_raw).expect("parse pink_line");
        let stations = pink_val["stations"].as_array().expect("stations array");
        let closed: Vec<(String, f64, f64)> = stations
            .iter()
            .filter(|s| s.get("operational").and_then(|v| v.as_bool()) == Some(false))
            .map(|s| {
                (
                    s["name"].as_str().unwrap().to_owned(),
                    s["lat"].as_f64().unwrap(),
                    s["lon"].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(closed.len(), 4, "expected 4 closed Pink Line stations");
        let closed_lower: std::collections::HashSet<String> =
            closed.iter().map(|(n, _, _)| n.to_lowercase()).collect();

        let meta_raw = std::fs::read_to_string(data_dir.join("meta.json")).expect("read meta.json");
        let meta: serde_json::Value = serde_json::from_str(&meta_raw).expect("parse meta.json");
        let read_asset = |k: &str| {
            let f = meta["assets"][k]["file"].as_str().unwrap();
            std::fs::read(data_dir.join(f)).expect("read bin asset")
        };

        let mut eng = MargEngine::from_bytes(
            &read_asset("graph"),
            &read_asset("geom"),
            &read_asset("timetable"),
            &read_asset("transfers"),
            &read_asset("strings"),
        )
        .expect("load packed engine");

        // 1. Assert no Pink Line metro pattern contains any non-operational station name
        for pid in 0..eng.router.timetable.pattern_count {
            if eng.router.timetable.pattern_mode[pid] != crate::timetable::MODE_METRO {
                continue;
            }
            for &sidx in eng.router.timetable.pat_stops(pid) {
                let name = eng
                    .router
                    .strings
                    .get(eng.router.timetable.stop_name_id[sidx as usize])
                    .to_lowercase();
                assert!(
                    !closed_lower.contains(&name),
                    "closed Pink Line station '{}' leaked into metro pattern {}",
                    name,
                    pid
                );
            }
        }

        // 2. Assert routing directly to/from every closed station never boards/alights/transfers at it
        let civil_court = Point {
            lat: 18.528000,
            lng: 73.855500,
        };
        let hinjawadi = Point {
            lat: 18.590967,
            lng: 73.746300,
        };
        for (name, lat, lon) in &closed {
            let pt = Point {
                lat: *lat,
                lng: *lon,
            };
            for (src, dst) in [(pt, civil_court), (hinjawadi, pt)] {
                let resp = eng.route(&RouteRequest {
                    source: src,
                    destination: dst,
                    departure_time_sec: Some(32400),
                    mode_preferences: ModePreferences {
                        prefer_metro: true,
                        ..Default::default()
                    },
                });
                for route in &resp.routes {
                    for leg in &route.legs {
                        if leg.mode == "metro" {
                            assert!(
                                !closed_lower.contains(&leg.from_node.name.to_lowercase()),
                                "boarded closed station '{}' (probe {})",
                                leg.from_node.name,
                                name
                            );
                            assert!(
                                !closed_lower.contains(&leg.to_node.name.to_lowercase()),
                                "alighted closed station '{}' (probe {})",
                                leg.to_node.name,
                                name
                            );
                        }
                    }
                }
            }
        }
    }
}
