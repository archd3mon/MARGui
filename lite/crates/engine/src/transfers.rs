//! Direct port of `pump/backend/app/network/transfer_times.py`.

const KNOWN_TRANSFERS: &[(&str, &str, &str, f64)] = &[
    ("metro", "bus", "Swargate", 4.0),
    ("bus", "metro", "Swargate", 4.0),
    ("metro", "bus", "Shivaji Nagar", 6.0),
    ("bus", "metro", "Shivaji Nagar", 6.0),
    ("metro", "bus", "Pune Railway Station", 5.0),
    ("bus", "metro", "Pune Railway Station", 5.0),
    ("metro", "bus", "Civil Court", 3.0),
    ("bus", "metro", "Civil Court", 3.0),
    ("metro", "bus", "Nal Stop", 2.0),
    ("bus", "metro", "Nal Stop", 2.0),
    ("metro", "bus", "Deccan Gymkhana", 3.0),
    ("bus", "metro", "Deccan Gymkhana", 3.0),
];

/// Estimated transfer penalty time in minutes for known Pune hubs and mode pairs.
pub fn get_transfer_time_mins(from_mode: &str, to_mode: &str, node_name: &str) -> f64 {
    if !node_name.is_empty() {
        for &(m1, m2, hub, mins) in KNOWN_TRANSFERS {
            if m1 == from_mode && m2 == to_mode && node_name == hub {
                return mins;
            }
        }
        let lower = node_name.to_lowercase();
        for &(m1, m2, hub, mins) in KNOWN_TRANSFERS {
            if m1 == from_mode && m2 == to_mode && lower.contains(&hub.to_lowercase()) {
                return mins;
            }
        }
    }

    match (from_mode, to_mode) {
        ("metro", "metro") => 3.0,
        ("bus", "bus") => 12.0,
        ("metro", "bus") => 8.0,
        ("bus", "metro") => 6.0,
        _ => 8.0,
    }
}
