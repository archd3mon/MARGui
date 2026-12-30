use crate::types::EngineError;

pub const GEOM_NONE: u32 = u32::MAX;
pub const GEOM_REVERSED_FLAG: u32 = 0x8000_0000;

pub struct CursorLe<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> CursorLe<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn expect_magic(&mut self, magic: &[u8; 4], expected_ver: u16) -> Result<u16, EngineError> {
        let got = self.read_bytes(4)?;
        if got != magic {
            return Err(EngineError(format!(
                "bad magic: expected {:?}, got {:?}",
                magic, got
            )));
        }
        let ver = self.read_u16()?;
        if ver != expected_ver {
            return Err(EngineError(format!(
                "unsupported version {ver} for {:?} (expected {expected_ver})",
                magic
            )));
        }
        self.read_u16() // flags
    }

    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], EngineError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| EngineError("cursor overflow".to_owned()))?;
        if end > self.data.len() {
            return Err(EngineError(format!(
                "unexpected EOF at {} (need {len}, len {})",
                self.pos,
                self.data.len()
            )));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, EngineError> {
        Ok(self.read_bytes(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, EngineError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u32(&mut self) -> Result<u32, EngineError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32(&mut self) -> Result<i32, EngineError> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u8_vec(&mut self, n: usize) -> Result<Vec<u8>, EngineError> {
        Ok(self.read_bytes(n)?.to_vec())
    }

    pub fn read_u16_vec(&mut self, n: usize) -> Result<Vec<u16>, EngineError> {
        let b = self.read_bytes(n * 2)?;
        let mut out = Vec::with_capacity(n);
        for c in b.chunks_exact(2) {
            out.push(u16::from_le_bytes([c[0], c[1]]));
        }
        Ok(out)
    }

    pub fn read_u32_vec(&mut self, n: usize) -> Result<Vec<u32>, EngineError> {
        let b = self.read_bytes(n * 4)?;
        let mut out = Vec::with_capacity(n);
        for c in b.chunks_exact(4) {
            out.push(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        }
        Ok(out)
    }

    pub fn read_i32_vec(&mut self, n: usize) -> Result<Vec<i32>, EngineError> {
        let b = self.read_bytes(n * 4)?;
        let mut out = Vec::with_capacity(n);
        for c in b.chunks_exact(4) {
            out.push(i32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        }
        Ok(out)
    }
}

pub fn decode_varint_zigzag(data: &[u8], cursor: &mut usize) -> i32 {
    let mut result = 0u32;
    let mut shift = 0u32;
    loop {
        let byte = data[*cursor];
        *cursor += 1;
        result |= ((byte & 0x7F) as u32) << shift;
        if (byte & 0x80) == 0 {
            break;
        }
        shift += 7;
    }
    ((result >> 1) as i32) ^ -((result & 1) as i32)
}

pub struct StringTable {
    offsets: Vec<u32>,
    data: Vec<u8>,
}

impl StringTable {
    pub fn from_standalone_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MSTR", 1)?;
        Self::read_section(&mut c)
    }

    pub fn read_section(c: &mut CursorLe<'_>) -> Result<Self, EngineError> {
        let count = c.read_u32()? as usize;
        let data_len = c.read_u32()? as usize;
        let offsets = c.read_u32_vec(count + 1)?;
        let data = c.read_u8_vec(data_len)?;
        Ok(Self { offsets, data })
    }

    pub fn empty() -> Self {
        Self {
            offsets: vec![0],
            data: Vec::new(),
        }
    }

    #[inline]
    pub fn get(&self, id: u32) -> &str {
        let idx = id as usize;
        if idx + 1 >= self.offsets.len() {
            return "";
        }
        let s = self.offsets[idx] as usize;
        let e = self.offsets[idx + 1] as usize;
        std::str::from_utf8(&self.data[s..e]).unwrap_or("")
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub struct GeomStore {
    offsets: Vec<u32>,
    data: Vec<u8>,
}

impl GeomStore {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngineError> {
        let mut c = CursorLe::new(bytes);
        c.expect_magic(b"MGEM", 1)?;
        let poly_count = c.read_u32()? as usize;
        let data_len = c.read_u32()? as usize;
        let offsets = c.read_u32_vec(poly_count + 1)?;
        let data = c.read_u8_vec(data_len)?;
        Ok(Self { offsets, data })
    }

    pub fn empty() -> Self {
        Self {
            offsets: vec![0],
            data: Vec::new(),
        }
    }

    /// Appends interior points of edge `(u -> v)` (excluding start `u` and end `v` if duplicated)
    /// into `out` as `[lat, lon]`.
    pub fn append_edge_interior(
        &self,
        geom_ref: u32,
        start_lat_e6: i32,
        start_lon_e6: i32,
        end_lat_e6: i32,
        end_lon_e6: i32,
        reverse_from_stored: bool,
        out: &mut Vec<[f64; 2]>,
    ) {
        if geom_ref == GEOM_NONE {
            return;
        }
        let stored_rev = (geom_ref & GEOM_REVERSED_FLAG) != 0;
        let poly_idx = (geom_ref & !GEOM_REVERSED_FLAG) as usize;
        if poly_idx + 1 >= self.offsets.len() {
            return;
        }
        let mut cur = self.offsets[poly_idx] as usize;
        let end = self.offsets[poly_idx + 1] as usize;
        if cur >= end {
            return;
        }

        // Stored polyline is always delta-encoded starting from the canonical (u < v) endpoint.
        let need_rev = stored_rev ^ reverse_from_stored;
        let mut lat = if need_rev { end_lat_e6 } else { start_lat_e6 };
        let mut lon = if need_rev { end_lon_e6 } else { start_lon_e6 };

        let start_out = out.len();
        while cur < end {
            let dlat = decode_varint_zigzag(&self.data, &mut cur);
            let dlon = decode_varint_zigzag(&self.data, &mut cur);
            lat += dlat;
            lon += dlon;
            out.push([lat as f64 / 1_000_000.0, lon as f64 / 1_000_000.0]);
        }
        if need_rev {
            out[start_out..].reverse();
        }
    }
}
