use marg_engine::{MargEngine, RouteRequest};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct MargWasm {
    engine: MargEngine,
}

#[wasm_bindgen]
impl MargWasm {
    #[wasm_bindgen(constructor)]
    pub fn new(
        graph: &[u8],
        geom: &[u8],
        timetable: &[u8],
        transfers: &[u8],
        strings: &[u8],
    ) -> Result<MargWasm, JsValue> {
        let engine = MargEngine::load_core(graph, geom, timetable, transfers, strings)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self { engine })
    }

    pub fn load_search(&mut self, search_bytes: &[u8]) -> Result<u32, JsValue> {
        self.engine
            .load_search(search_bytes)
            .map(|n| n as u32)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn search_loaded(&self) -> bool {
        self.engine.search.is_some()
    }

    pub fn place_count(&self) -> u32 {
        self.engine.search.as_ref().map(|s| s.len() as u32).unwrap_or(0)
    }

    pub fn stop_count(&self) -> u32 {
        self.engine.router.timetable.stop_count as u32
    }

    pub fn pattern_count(&self) -> u32 {
        self.engine.router.timetable.pattern_count as u32
    }

    pub fn node_count(&self) -> u32 {
        self.engine.router.graph.node_count as u32
    }

    pub fn search(&self, query: &str, limit: usize) -> String {
        let places = self.engine.search_places(query, limit);
        serde_json::to_string(&places).unwrap_or_else(|_| "[]".to_owned())
    }

    pub fn route(&mut self, request_json: &str) -> Result<String, JsValue> {
        let req: RouteRequest = serde_json::from_str(request_json)
            .map_err(|e| JsValue::from_str(&format!("invalid request: {e}")))?;
        let resp = self.engine.route(&req);
        serde_json::to_string(&resp).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Return current WASM linear memory size in bytes.
    pub fn memory_bytes(&self) -> usize {
        #[cfg(target_arch = "wasm32")]
        {
            core::arch::wasm32::memory_size(0) * 65_536
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            0
        }
    }
}
