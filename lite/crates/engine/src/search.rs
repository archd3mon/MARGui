use crate::format::{CursorLe, StringTable};
use crate::types::{EngineError, Place};

const KIND_LANDMARK: u8 = 0;
const KIND_METRO: u8 = 1;
const KIND_BUS_STOP: u8 = 2;

pub struct SearchIndex {
    lat_e6: Vec<i32>,
    lon_e6: Vec<i32>,
    name_id: Vec<u32>,
    alt_id: Vec<u32>,
    kind: Vec<u8>,
    importance: Vec<u8>,
    type_id: Vec<u16>,
    types: StringTable,
    strings: StringTable,
    /// Pre-lowercased names parallel to entries for zero-alloc prefix binary search & substring scan.
    lower_names: Vec<String>,
}

impl SearchIndex {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MSRH", 1)?;
        let n = c.read_u32()? as usize;
        let lat_e6 = c.read_i32_vec(n)?;
        let lon_e6 = c.read_i32_vec(n)?;
        let name_id = c.read_u32_vec(n)?;
        let alt_id = c.read_u32_vec(n)?;
        let kind = c.read_u8_vec(n)?;
        let importance = c.read_u8_vec(n)?;
        let type_id = c.read_u16_vec(n)?;
        let types = StringTable::read_section(&mut c)?;
        let strings = StringTable::read_section(&mut c)?;

        let mut lower_names = Vec::with_capacity(n);
        for &nid in &name_id {
            lower_names.push(strings.get(nid).to_lowercase());
        }

        Ok(Self {
            lat_e6,
            lon_e6,
            name_id,
            alt_id,
            kind,
            importance,
            type_id,
            types,
            strings,
            lower_names,
        })
    }

    pub fn len(&self) -> usize {
        self.lat_e6.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lat_e6.is_empty()
    }

    /// Local search: binary-search exact/prefix matches, then word-prefix & substring/alt scan.
    /// Zero network calls.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Place> {
        let q = query.trim().to_lowercase();
        if q.is_empty() || limit == 0 || self.is_empty() {
            return Vec::new();
        }
        let tokens: Vec<&str> = q.split_whitespace().collect();

        // Scored candidates: (score, index)
        let mut hits: Vec<(f32, usize)> = Vec::with_capacity(64);

        // 1. Fast binary search for prefix range on sorted `lower_names`
        let start_idx = self.lower_names.partition_point(|n| n.as_str() < q.as_str());
        let mut seen_prefix_end = start_idx;
        while seen_prefix_end < self.lower_names.len()
            && self.lower_names[seen_prefix_end].starts_with(&q)
        {
            let i = seen_prefix_end;
            let exact = self.lower_names[i].len() == q.len();
            let base = if exact { 100.0 } else { 88.0 };
            hits.push((self.boost(base, i), i));
            seen_prefix_end += 1;
        }

        // 2. If not enough strong hits, scan all entries for word-prefix, substring, or alt match
        if hits.len() < limit * 4 {
            for (i, lname) in self.lower_names.iter().enumerate() {
                if i >= start_idx && i < seen_prefix_end {
                    continue;
                }
                let mut matched = false;
                let mut base = 0.0f32;
                if let Some(pos) = lname.find(&q) {
                    matched = true;
                    let word_boundary = pos == 0
                        || lname.as_bytes()[pos - 1] == b' '
                        || lname.as_bytes()[pos - 1] == b'('
                        || lname.as_bytes()[pos - 1] == b'-';
                    base = if word_boundary { 76.0 } else { 62.0 };
                } else if tokens.len() > 1 && tokens.iter().all(|t| lname.contains(t)) {
                    matched = true;
                    base = 66.0;
                } else {
                    let aid = self.alt_id[i];
                    if aid != u32::MAX {
                        let alt_l = self.strings.get(aid).to_lowercase();
                        if alt_l.contains(&q)
                            || (tokens.len() > 1 && tokens.iter().all(|t| alt_l.contains(t)))
                        {
                            matched = true;
                            base = 58.0;
                        }
                    }
                }
                if matched {
                    hits.push((self.boost(base, i), i));
                }
            }
        }

        hits.sort_unstable_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| self.lower_names[a.1].len().cmp(&self.lower_names[b.1].len()))
                .then_with(|| a.1.cmp(&b.1))
        });

        let mut out = Vec::with_capacity(limit.min(hits.len()));
        for (score, i) in hits.into_iter().take(limit) {
            let name = self.strings.get(self.name_id[i]).to_owned();
            let tlabel = self.types.get(self.type_id[i] as u32);
            let display_name = match self.kind[i] {
                KIND_METRO => format!("{name} Metro Station"),
                KIND_BUS_STOP => format!("{name} (Bus Stop)"),
                KIND_LANDMARK => {
                    let aid = self.alt_id[i];
                    if aid != u32::MAX {
                        let alt = self.strings.get(aid);
                        if !alt.is_empty() && alt.len() <= 60 {
                            format!("{name} — {alt}")
                        } else {
                            name.clone()
                        }
                    } else {
                        name.clone()
                    }
                }
                _ => {
                    if tlabel.is_empty() || tlabel == "other" {
                        name.clone()
                    } else {
                        format!("{name} ({})", tlabel.replace('_', " "))
                    }
                }
            };
            out.push(Place {
                name,
                display_name,
                lat: self.lat_e6[i] as f64 / 1_000_000.0,
                lon: self.lon_e6[i] as f64 / 1_000_000.0,
                kind: tlabel.to_owned(),
                score,
            });
        }
        out
    }

    #[inline]
    fn boost(&self, base: f32, i: usize) -> f32 {
        let imp_bonus = (self.importance[i] as f32 / 255.0) * 14.0;
        let kind_bonus = match self.kind[i] {
            KIND_LANDMARK => 8.0,
            KIND_METRO => 10.0,
            KIND_BUS_STOP => 4.0,
            _ => 0.0,
        };
        // Slight preference for shorter exactish names
        let len_pen = (self.lower_names[i].len() as f32 * 0.08).min(4.0);
        base + imp_bonus + kind_bonus - len_pen
    }
}
