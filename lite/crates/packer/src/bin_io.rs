use flate2::{write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

pub struct BufWriterLe {
    pub buf: Vec<u8>,
}

impl BufWriterLe {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub fn write_bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_varint_zigzag(&mut self, v: i32) {
        let zz = ((v << 1) ^ (v >> 31)) as u32;
        let mut n = zz;
        while n >= 0x80 {
            self.buf.push(((n as u8) & 0x7F) | 0x80);
            n >>= 7;
        }
        self.buf.push(n as u8);
    }
}

pub struct StringInterner {
    map: HashMap<String, u32>,
    offsets: Vec<u32>,
    data: Vec<u8>,
}

impl StringInterner {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            offsets: vec![0],
            data: Vec::new(),
        }
    }

    pub fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.map.get(s) {
            return id;
        }
        let id = (self.offsets.len() - 1) as u32;
        self.data.extend_from_slice(s.as_bytes());
        self.offsets.push(self.data.len() as u32);
        self.map.insert(s.to_owned(), id);
        id
    }

    pub fn count(&self) -> usize {
        self.offsets.len() - 1
    }

    pub fn data_len(&self) -> usize {
        self.data.len()
    }

    pub fn write_section(&self, w: &mut BufWriterLe) {
        w.write_u32(self.count() as u32);
        w.write_u32(self.data.len() as u32);
        for &off in &self.offsets {
            w.write_u32(off);
        }
        w.write_bytes(&self.data);
    }

    pub fn to_standalone_bin(&self) -> Vec<u8> {
        let mut w = BufWriterLe::with_capacity(16 + self.offsets.len() * 4 + self.data.len());
        w.write_bytes(b"MSTR");
        w.write_u16(1); // version
        w.write_u16(0); // flags
        self.write_section(&mut w);
        w.buf
    }
}

pub struct WrittenAsset {
    pub logical_name: String,
    pub filename: String,
    pub sha8: String,
    pub raw_bytes: usize,
    pub gzip_bytes: usize,
}

pub fn write_versioned_asset(
    out_dir: &Path,
    logical_name: &str,
    data: &[u8],
) -> Result<WrittenAsset, String> {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let sha8 = format!(
        "{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    );
    let filename = format!("{logical_name}.{sha8}.bin");
    let path = out_dir.join(&filename);
    fs::write(&path, data).map_err(|e| format!("write {}: {e}", path.display()))?;

    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    gz.write_all(data)
        .map_err(|e| format!("gzip {logical_name}: {e}"))?;
    let gz_bytes = gz
        .finish()
        .map_err(|e| format!("gzip finish {logical_name}: {e}"))?;

    Ok(WrittenAsset {
        logical_name: logical_name.to_owned(),
        filename,
        sha8,
        raw_bytes: data.len(),
        gzip_bytes: gz_bytes.len(),
    })
}
