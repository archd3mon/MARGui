use serde::{Deserialize, Serialize};

pub const WALK_SPEED_MPS: f64 = 1.38;
pub const MAX_ACCESS_WALK_M: u32 = 1200;
pub const MAX_TRANSFER_WALK_M: u32 = 300;
pub const RUSH_HOUR_BUS_FACTOR: f64 = 1.35;

/// Optional point in WGS84 degrees. Accepts either `lng` or `lon` when deserializing.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point {
    pub lat: f64,
    #[serde(alias = "lon")]
    pub lng: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModePreferences {
    #[serde(default)]
    pub prefer_metro: bool,
    #[serde(default)]
    pub prefer_bus: bool,
    #[serde(default)]
    pub avoid_walking: bool,
    #[serde(default)]
    pub exclude_metro: bool,
    /// Explicit, off-by-default option: scales bus in-vehicle durations by 1.35x during
    /// 08:00-11:00 and 17:00-20:00 IST.
    #[serde(default)]
    pub rush_hour_slowdown: bool,
    /// Optional override for assumed metro headway (seconds). Defaults to timetable header (420 s).
    #[serde(default)]
    pub metro_headway_sec: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteRequest {
    pub source: Point,
    pub destination: Point,
    /// Seconds since midnight IST (0..=86399+), or None to default to 09:00 (32400).
    #[serde(default)]
    pub departure_time_sec: Option<u32>,
    #[serde(default)]
    pub mode_preferences: ModePreferences,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteResponse {
    pub routes: Vec<RouteOption>,
    pub warnings: Vec<String>,
    pub departure_time_used: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteOption {
    pub route_id: String,
    pub route_type: String,
    pub total_time_mins: u32,
    pub total_time_sec: u32,
    pub transfers: u32,
    pub total_walk_m: u32,
    pub uses_metro: bool,
    pub score: f64,
    pub legs: Vec<Leg>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Leg {
    pub mode: String, // "walk" | "bus" | "metro"
    pub line: String,
    pub from_node: NodeRef,
    pub to_node: NodeRef,
    pub length_m: f64,
    pub duration_sec: f64,
    pub duration_mins: u32,
    /// Optional departure/arrival seconds since midnight for transit legs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depart_sec: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrive_sec: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops_count: Option<u32>,
    /// Polyline coordinates as `[lat, lon]` pairs.
    pub path: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeRef {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub display_name: String,
    pub lat: f64,
    pub lon: f64,
    pub kind: String,
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct EngineError(pub String);

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EngineError {}

pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6_371_000.0;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp * 0.5).sin().powi(2) + p1.cos() * p2.cos() * (dl * 0.5).sin().powi(2);
    2.0 * R * a.sqrt().atan2((1.0 - a).max(0.0).sqrt())
}

pub fn is_rush_hour(sec_of_day: u32) -> bool {
    let s = sec_of_day % 86_400;
    (8 * 3600..11 * 3600).contains(&s) || (17 * 3600..20 * 3600).contains(&s)
}
