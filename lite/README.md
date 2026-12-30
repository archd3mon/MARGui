# Marg Lite — Serverless Pune Transit Planner (Rust + WebAssembly)

A zero-backend, static-hosted rebuild of **Marg** (Pune PMPML bus, metro, and walking route planner) compiled to WebAssembly and running inside a Web Worker. Designed as a responsive, installable PWA for desktop, mobile, and portfolio iframe embeds (`?embed=1`).

> **Static timetable disclosure:** The GTFS snapshot covers **23 Feb – 22 Aug 2026** (`calendar.txt`) and is **not live**. The date range is ignored during routing. Metro departures (Purple, Aqua, and Pink Lines) are synthesized from a configurable headway constant (default **7 min**, **06:00–22:00 IST**), labeled as an assumption in the UI.
> **Pune Metro Line 3 (Pink Line):** Commercial operations began **4 Nov 2026** (with Balewadi High Street & Balewadi Phata opening **25 Nov 2026**). All **19 operational stations** are routed and transfer seamlessly to Purple/Aqua at **Civil Court** (`metro_ix_01`); the 4 stations pending final CMRS clearance (`Baner Gaon`, `Baner Pashan Link Road`, `Bhosale Nagar (RBI)`, `Shivajinagar (Line 3)`) are drawn as hollow markers on the map overlay only and excluded from routing. Source data lives in `lite/data/pink_line.json` (station order from PMRDA / `punerimetro.in`, coordinates from OpenStreetMap).
> **No ML model:** Unlike the legacy Python backend's synthetic Random Forest regressor, Marg Lite uses real GTFS timetable times for transit and `distance / 1.38 m/s` for walking. An optional rush-hour bus slowdown (`1.35×` during `08:00–11:00` and `17:00–20:00 IST`) is explicit, visible, and **off by default**.

---

## Measured Before vs After

Legacy Python baseline figures are copied from `docs/BASELINE_PERF.md` on `marg` branch `research/revision-1`. All Marg Lite figures were measured directly from this build.

| Metric | Python Backend (`research/revision-1`) | Marg Lite (Rust + WASM) | Change |
|---|---:|---:|---:|
| Runtime | FastAPI + NetworkX + scikit-learn server | Static files + Web Worker WASM (no server) | Zero backend |
| Memory footprint | **1,148.30 MB** RSS (`psutil`) | **15.78 MB** native RSS / **13.44 MB** WASM linear memory | **~73× – 85× lower** |
| Cold start / load | **26.97 s** (Python boot → ready) | **91.9 ms** native / **173–254 ms** WASM core init+load | **>100× faster** |
| Initial download (excl. tiles, gzip-9) | N/A (server) | **2.32 MB** (core data `2.11 MB` + WASM `82.4 KB` + shell `127.8 KB`) | Budget `< 7 MB` |
| Lazy search index (gzip-9) | In-memory + SQLite (7.4 MB) | **527.9 KB** (40,356 deduped places, loaded after ready) | Loaded lazily |
| WASM binary (gzip-9) | N/A | **82.4 KB** (`200.6 KB` raw Vite asset; `68.8 KB` brotli pre-copy) | Budget `< 400 KB` |
| Mobile TTI (Chrome CDP 4G + 4× CPU) | N/A | **2.3–3.0 s** (`2,956 ms` final run) | Budget `< 5 s` |
| Query latency (p50 / p95) | Server-side | **21.2 / 32.7 ms** native (200 pairs) · **41.0 / 59.8 ms** V8 WASM (48 pairs) · **102.4 ms** cross-city on 4G+4× CPU | Budget `< 300 ms` |
| Top-route transfers (`baseline.json`, 78 cases) | **1.29** avg (101 total) | **0.28** avg (22 total) | **4.6× fewer** |

### Budget Summary

| Budget | Limit | Measured | Status |
|---|---:|---:|---|
| WASM linear memory after load + 50 queries | `< 64 MB` | **13.44 MB** (flat from core load through 50 queries) | PASS |
| Initial download excl. map tiles (gzip-9) | `< 7 MB` | **2.32 MB** | PASS |
| WASM binary (gzip-9) | `< 400 KB` | **82.4 KB** | PASS |
| TTI on throttled phone over 4G (CDP 4× CPU) | `< 5 s` | **2.96 s** (2.23–2.96 s across runs) | PASS |
| Route query on throttled phone (cross-city) | `< 300 ms` | **102.4 ms** (74.4–102.4 ms across runs) | PASS |

---

## Layout

```text
lite/
  crates/packer/      # Native CLI: neutral exports + GTFS -> compact versioned .bin assets
  crates/engine/      # Pure routing library (CSR road graph, RAPTOR, local search, bench, golden diff)
  crates/wasm/        # Thin wasm-bindgen wrapper (MargWasm)
  web/                # Vite + React + TypeScript + Leaflet PWA
  data/out/           # Content-hashed binary assets + meta.json
  docs/               # GOLDEN_COMPARISON.md + verification screenshots
  scripts/            # export_sources.py, build_wasm.sh, verify_wasm.mjs, verify_ui.py
```

---

## Packed Binary Assets (`lite/data/out/`)

| Asset | Raw | Gzip-9 | Lazy |
|---|---:|---:|---|
| `graph.7016c29b.bin` | 2,463.7 KB | 1,105.6 KB | no |
| `geom.319d122f.bin` | 882.4 KB | 681.8 KB | no |
| `timetable.0d328f14.bin` | 776.8 KB | 275.7 KB | no |
| `transfers.0b93d407.bin` | 92.1 KB | 49.5 KB | no |
| `strings.32632c27.bin` | 145.7 KB | 48.5 KB | no |
| `search.9cd8e3f7.bin` | 1,407.5 KB | 528.3 KB | yes |
| **Core total** | **4.26 MB** | **2.11 MB** | — |
| **All total (incl. search)** | **5.63 MB** | **2.63 MB** | — |

Packed in `11.02 s` from 91,732 nodes (incl. 18 new Pink Line station nodes + shared `Civil Court` interchange), 225,813 directed road+walk edges (deduplicated to 119,266 undirected edges), 55,081 trips / 2,181,080 `stop_times` rows (verified single-profile across all 1,113 patterns + 6 runtime-headway metro patterns across Purple, Aqua & Pink), 15,446 precomputed ≤300 m road-graph transfers, and 40,371 deduped searchable places.

See [docs/GOLDEN_COMPARISON.md](docs/GOLDEN_COMPARISON.md) for the full 78-case comparison against `baseline.json` (median delta `+4 min`, 0 empty results, 0 unexplained differences).

---

## Rebuild from Scratch

1. **Export neutral JSON/JSONL** (requires `networkx` + `shapely`, Rust never parses pickle):
   ```bash
   uv run --python 3.11 --with networkx --with shapely python lite/scripts/export_sources.py \
     --src-root <path-to-marg-research-revision-1> --out-dir lite/.stage \
     --pink-line lite/data/pink_line.json
   ```
2. **Pack binary assets** (asserts single-profile & zero-dwell properties loudly):
   ```bash
   cd lite
   cargo run --release -p marg-packer -- \
     --src-root <path-to-marg-research-revision-1> --stage-dir .stage --out-dir data/out
   cp data/out/* web/public/data/
   ```
3. **Run engine unit tests & benchmark**:
   ```bash
   cargo test -p marg-engine
   cargo run --release -p marg-engine --features bench --bin marg-bench -- --data-dir data/out --pairs 200
   ```
4. **Build WASM module** (requires `wasm32-unknown-unknown` target + `wasm-bindgen-cli` matching `Cargo.lock`):
   ```bash
   bash lite/scripts/build_wasm.sh
   node lite/scripts/verify_wasm.mjs
   ```
5. **Build the web PWA**:
   ```bash
   cd lite/web
   npm install
   npm run build
   npm run preview -- --port 4173
   ```

---

## Static Deployment Instructions

`lite/web/dist/` is 100% static files (`base: './'` is already configured so it works at root or a subpath).

- **Cloudflare Pages** (recommended — automatic Brotli + global edge caching):
  - Build command: `npm run build` (root directory: `lite/web`)
  - Output directory: `dist`
  - Add a `_headers` file if you want immutable long caching on `*.bin` and `/assets/*`:
    ```text
    /assets/*
      Cache-Control: public, max-age=31536000, immutable
    /data/*.bin
      Cache-Control: public, max-age=31536000, immutable
    /data/meta.json
      Cache-Control: public, max-age=300
    /sw.js
      Cache-Control: no-cache
    ```
- **GitHub Pages:** Upload `lite/web/dist/` via `actions/upload-pages-artifact` + `actions/deploy-pages`. Works cleanly under `https://<user>.github.io/<repo>/` because all paths and `sw.js` use relative `./` URLs.
- **Netlify / Vercel:** Framework `Vite`, root directory `lite/web`, build `npm run build`, publish `dist`. Ensure `.wasm` is served with `Content-Type: application/wasm` (automatic on Pages, Cloudflare, Netlify, and Vercel).
- **Portfolio iframe embed:** append `?embed=1` to hide the top header bar:
  ```html
  <iframe
    src="https://your-host.example/marg-lite/?embed=1"
    width="100%"
    height="640"
    style="border:0;border-radius:16px;"
    title="Marg Lite — Pune Transit Planner"
    loading="lazy"
  ></iframe>
  ```

---

## Known Data Limits

- **No walk connectors in source graph** for 2,499 stops: 2,442 rural GTFS stops outside the OSM road bbox, 56 inside, and 1 metro station (`metro_pu_03`, Bhosari / Nashik Phata).
- **Bus legs** draw stop-to-stop straight segments (exact stop sequence); **walk legs** follow packed delta-encoded OSM road polylines.
- **Offline tiles:** App shell, WASM, and transit/search binaries are cached in `sw.js` for offline routing; OpenStreetMap map tiles still require network access unless previously cached by the browser.
- **Attribution:** Keep OpenStreetMap and Leaflet attribution visible (always shown on both desktop and mobile).
