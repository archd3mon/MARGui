use crate::format::CursorLe;
use crate::types::EngineError;

pub const MODE_BUS: u8 = 0;
pub const MODE_METRO: u8 = 1;

pub struct Timetable {
    pub stop_count: usize,
    pub route_count: usize,
    pub pattern_count: usize,
    pub metro_default_headway_sec: u32,
    pub metro_service_start_sec: u32,
    pub metro_service_end_sec: u32,

    // Stops
    pub stop_name_id: Vec<u32>,
    pub stop_pat_offsets: Vec<u32>,
    pub stop_pat_ids: Vec<u16>,
    pub stop_pat_pos: Vec<u16>,

    // Routes
    pub route_short_name_id: Vec<u32>,
    pub route_long_name_id: Vec<u32>,
    pub route_mode: Vec<u8>,

    // Patterns (single relative time profile per pattern!)
    pub pattern_mode: Vec<u8>,
    pub pattern_stop_offsets: Vec<u32>,
    pub pattern_stops: Vec<u16>,
    pub pattern_rel_sec: Vec<u16>,
    pub pattern_trip_offsets: Vec<u32>,
    /// Sorted ascending start times per bus pattern; metro patterns store sentinel [0].
    pub trip_start_sec: Vec<u32>,
    /// Exact route_idx per trip (handles multi-route shared patterns like RATRANI 3 / 301C).
    pub trip_route_idx: Vec<u16>,
}

impl Timetable {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MTMT", 1)?;
        let stop_count = c.read_u32()? as usize;
        let route_count = c.read_u32()? as usize;
        let pattern_count = c.read_u32()? as usize;
        let total_pat_stops = c.read_u32()? as usize;
        let total_trips = c.read_u32()? as usize;
        let total_sp = c.read_u32()? as usize;
        let metro_default_headway_sec = c.read_u32()?;
        let metro_service_start_sec = c.read_u32()?;
        let metro_service_end_sec = c.read_u32()?;

        let stop_name_id = c.read_u32_vec(stop_count)?;
        let stop_pat_offsets = c.read_u32_vec(stop_count + 1)?;
        let mut stop_pat_ids = Vec::with_capacity(total_sp);
        let mut stop_pat_pos = Vec::with_capacity(total_sp);
        for _ in 0..total_sp {
            stop_pat_ids.push(c.read_u16()?);
            stop_pat_pos.push(c.read_u16()?);
        }

        let route_short_name_id = c.read_u32_vec(route_count)?;
        let route_long_name_id = c.read_u32_vec(route_count)?;
        let route_mode = c.read_u8_vec(route_count)?;

        let pattern_mode = c.read_u8_vec(pattern_count)?;
        let pattern_stop_offsets = c.read_u32_vec(pattern_count + 1)?;
        let pattern_stops = c.read_u16_vec(total_pat_stops)?;
        let pattern_rel_sec = c.read_u16_vec(total_pat_stops)?;
        let pattern_trip_offsets = c.read_u32_vec(pattern_count + 1)?;
        let trip_start_sec = c.read_u32_vec(total_trips)?;
        let trip_route_idx = c.read_u16_vec(total_trips)?;

        Ok(Self {
            stop_count,
            route_count,
            pattern_count,
            metro_default_headway_sec,
            metro_service_start_sec,
            metro_service_end_sec,
            stop_name_id,
            stop_pat_offsets,
            stop_pat_ids,
            stop_pat_pos,
            route_short_name_id,
            route_long_name_id,
            route_mode,
            pattern_mode,
            pattern_stop_offsets,
            pattern_stops,
            pattern_rel_sec,
            pattern_trip_offsets,
            trip_start_sec,
            trip_route_idx,
        })
    }

    #[inline]
    pub fn pat_stops(&self, pid: usize) -> &[u16] {
        let s = self.pattern_stop_offsets[pid] as usize;
        let e = self.pattern_stop_offsets[pid + 1] as usize;
        &self.pattern_stops[s..e]
    }

    #[inline]
    pub fn pat_rel_sec(&self, pid: usize) -> &[u16] {
        let s = self.pattern_stop_offsets[pid] as usize;
        let e = self.pattern_stop_offsets[pid + 1] as usize;
        &self.pattern_rel_sec[s..e]
    }

    /// Find the earliest catchable trip on `pid` departing at or after `min_depart_sec` from
    /// stop index `stop_pos`. Returns `(trip_start_sec, route_idx)`.
    ///
    /// - Bus patterns: binary search (`partition_point`) in O(log T).
    /// - Metro patterns: O(1) headway arithmetic using `metro_headway_sec`.
    #[inline]
    pub fn find_earliest_trip(
        &self,
        pid: usize,
        stop_pos: usize,
        min_depart_sec: u32,
        metro_headway_sec: u32,
        banned_routes: &[u16],
    ) -> Option<(u32, u16)> {
        let rel = self.pat_rel_sec(pid)[stop_pos] as u32;
        let ts = self.pattern_trip_offsets[pid] as usize;
        let te = self.pattern_trip_offsets[pid + 1] as usize;
        if ts >= te {
            return None;
        }

        if self.pattern_mode[pid] == MODE_METRO {
            let route_idx = self.trip_route_idx[ts];
            if banned_routes.contains(&route_idx) {
                return None;
            }
            let hw = metro_headway_sec.max(60);
            let min_start = min_depart_sec.saturating_sub(rel);
            let start = if min_start <= self.metro_service_start_sec {
                self.metro_service_start_sec
            } else {
                let offset = min_start - self.metro_service_start_sec;
                let k = offset.div_ceil(hw);
                self.metro_service_start_sec + k * hw
            };
            if start > self.metro_service_end_sec {
                return None;
            }
            return Some((start, route_idx));
        }

        let starts = &self.trip_start_sec[ts..te];
        let routes = &self.trip_route_idx[ts..te];
        let min_start = min_depart_sec.saturating_sub(rel);
        let mut idx = starts.partition_point(|&t0| t0 < min_start);
        while idx < starts.len() {
            let ridx = routes[idx];
            if !banned_routes.contains(&ridx) {
                return Some((starts[idx], ridx));
            }
            idx += 1;
        }
        None
    }
}

pub struct Transfers {
    pub stop_count: usize,
    pub max_dist_m: u16,
    pub offsets: Vec<u32>,
    pub targets: Vec<u16>,
    pub dist_m: Vec<u16>,
}

impl Transfers {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MTRF", 1)?;
        let stop_count = c.read_u32()? as usize;
        let transfer_count = c.read_u32()? as usize;
        let max_dist_m = c.read_u16()?;
        let _reserved = c.read_u16()?;
        let offsets = c.read_u32_vec(stop_count + 1)?;
        let targets = c.read_u16_vec(transfer_count)?;
        let dist_m = c.read_u16_vec(transfer_count)?;
        Ok(Self {
            stop_count,
            max_dist_m,
            offsets,
            targets,
            dist_m,
        })
    }

    pub fn empty(stop_count: usize) -> Self {
        Self {
            stop_count,
            max_dist_m: 0,
            offsets: vec![0; stop_count + 1],
            targets: Vec::new(),
            dist_m: Vec::new(),
        }
    }

    #[inline]
    pub fn neighbors(&self, stop_idx: u16) -> (&[u16], &[u16]) {
        let idx = stop_idx as usize;
        let s = self.offsets[idx] as usize;
        let e = self.offsets[idx + 1] as usize;
        (&self.targets[s..e], &self.dist_m[s..e])
    }
}
