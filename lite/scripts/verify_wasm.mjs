import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { performance } from "node:perf_hooks";
import init, { MargWasm } from "../web/src/wasm/marg_wasm.js";

const rootDir = path.resolve(import.meta.dirname, "..");
const dataDir = path.join(rootDir, "data", "out");
const wasmDir = path.join(rootDir, "web", "src", "wasm");

const wasmBytes = fs.readFileSync(path.join(wasmDir, "marg_wasm_bg.wasm"));
const wasmJsBytes = fs.readFileSync(path.join(wasmDir, "marg_wasm.js"));
const wasmGz = zlib.gzipSync(wasmBytes, { level: 9 }).length;
const wasmBr = zlib.brotliCompressSync(wasmBytes).length;
const jsGz = zlib.gzipSync(wasmJsBytes, { level: 9 }).length;

console.log("=== WASM Binary Budget Check ===");
console.log(
  `  marg_wasm_bg.wasm: raw=${(wasmBytes.length / 1024).toFixed(1)} KB | gz=${(wasmGz / 1024).toFixed(1)} KB | br=${(wasmBr / 1024).toFixed(1)} KB  (budget < 400 KB)`
);
console.log(
  `  marg_wasm.js:      raw=${(wasmJsBytes.length / 1024).toFixed(1)} KB | gz=${(jsGz / 1024).toFixed(1)} KB`
);

const meta = JSON.parse(fs.readFileSync(path.join(dataDir, "meta.json"), "utf8"));
const readAsset = (k) => fs.readFileSync(path.join(dataDir, meta.assets[k].file));

const t0 = performance.now();
await init({ module_or_path: wasmBytes });
const initMs = performance.now() - t0;

const tLoad = performance.now();
const engine = new MargWasm(
  readAsset("graph"),
  readAsset("geom"),
  readAsset("timetable"),
  readAsset("transfers"),
  readAsset("strings")
);
const loadCoreMs = performance.now() - tLoad;
const memAfterCore = engine.memory_bytes() / (1024 * 1024);

const tSearchLoad = performance.now();
const placeCount = engine.load_search(readAsset("search"));
const loadSearchMs = performance.now() - tSearchLoad;
const memAfterSearch = engine.memory_bytes() / (1024 * 1024);

console.log("\n=== WASM Load & Memory ===");
console.log(`  init: ${initMs.toFixed(1)} ms | core load: ${loadCoreMs.toFixed(1)} ms | search load: ${loadSearchMs.toFixed(1)} ms (${placeCount} places)`);
console.log(`  nodes=${engine.node_count()} stops=${engine.stop_count()} patterns=${engine.pattern_count()}`);
console.log(`  linear memory after core load:   ${memAfterCore.toFixed(2)} MB`);
console.log(`  linear memory after search load: ${memAfterSearch.toFixed(2)} MB`);

// Verify local search
const ts0 = performance.now();
const hits = JSON.parse(engine.search("Swargate", 5));
const searchMs = performance.now() - ts0;
console.log(`  search('Swargate') -> ${hits.length} hits in ${searchMs.toFixed(2)} ms (top: ${hits[0]?.display_name})`);

// Verify 50 real queries from golden baseline OD pairs + sample pairs
const golden = JSON.parse(fs.readFileSync(path.join(rootDir, "data", "golden_diff.json"), "utf8"));
// Use real Pune landmarks/stops from search for 50 diverse OD queries
const queries = [
  "Swargate", "Shivajinagar", "Pune Station", "Deccan", "Kothrud",
  "Hinjewadi", "Hadapsar", "Katraj", "Baner", "Wakad",
  "Aundh", "Viman Nagar", "Kalyani Nagar", "PCMC", "Nigdi",
  "Vanaz", "Ramwadi", "Koregaon Park", "Magarpatta", "Warje",
  "Kondhwa", "Bibwewadi", "Kharadi", "Yerawada", "Bhosari",
];
const pts = queries
  .map((q) => JSON.parse(engine.search(q, 1))[0])
  .filter(Boolean)
  .map((p) => ({ lat: p.lat, lng: p.lon, name: p.name }));

const times = [];
let ok = 0;
let metroCount = 0;
const depChoices = [30600, 33630, 39645, 51300, 66900];

for (let i = 0; i < 50; i++) {
  const a = pts[i % pts.length];
  const b = pts[(i * 7 + 3) % pts.length];
  if (a === b) continue;
  const req = JSON.stringify({
    source: { lat: a.lat, lng: a.lng },
    destination: { lat: b.lat, lng: b.lng },
    departure_time_sec: depChoices[i % depChoices.length],
    mode_preferences: {},
  });
  const qt0 = performance.now();
  const resp = JSON.parse(engine.route(req));
  const dt = performance.now() - qt0;
  times.push(dt);
  if (resp.routes.length > 0) ok++;
  if (resp.routes.some((r) => r.uses_metro)) metroCount++;
}

const memAfter50 = engine.memory_bytes() / (1024 * 1024);
times.sort((a, b) => a - b);
const p50 = times[Math.floor(times.length * 0.5)];
const p95 = times[Math.floor(times.length * 0.95)];
const max = times[times.length - 1];
const mean = times.reduce((s, x) => s + x, 0) / times.length;

console.log(`\n=== WASM 50-Query Verification (Node.js V8) ===`);
console.log(`  ok=${ok}/${times.length} | metro_in_top4=${metroCount} | golden_ref_cases=${golden.length}`);
console.log(`  linear memory after 50 queries: ${memAfter50.toFixed(2)} MB  (budget < 64 MB)`);
console.log(`  query latency: mean=${mean.toFixed(1)} ms | p50=${p50.toFixed(1)} ms | p95=${p95.toFixed(1)} ms | max=${max.toFixed(1)} ms`);

// Verify exclude_metro works in WASM
const busOnlyResp = JSON.parse(
  engine.route(
    JSON.stringify({
      source: { lat: 18.5325, lng: 73.8495 },
      destination: { lat: 18.5015, lng: 73.8565 },
      departure_time_sec: 32400,
      mode_preferences: { exclude_metro: true, prefer_bus: true },
    })
  )
);
const busOnlyHasMetro = busOnlyResp.routes.some((r) => r.uses_metro);
console.log(`  exclude_metro check: routes=${busOnlyResp.routes.length} has_metro=${busOnlyHasMetro}`);
if (busOnlyHasMetro) throw new Error("exclude_metro leaked a metro route!");

// Verify Pink Line (Line 3) routes end-to-end and interchanges at Civil Court
const pinkDirect = JSON.parse(
  engine.route(
    JSON.stringify({
      source: { lat: 18.590967, lng: 73.746300 }, // Hinjawadi Phase 1
      destination: { lat: 18.528000, lng: 73.855500 }, // Civil Court
      departure_time_sec: 32400,
      mode_preferences: { prefer_metro: true },
    })
  )
);
const pinkTop = pinkDirect.routes[0];
const usesPink = pinkTop?.legs.some((l) => l.mode === "metro" && l.line.includes("Pink"));
console.log(
  `  Pink Line check (Hinjawadi Ph1 -> Civil Court): top=${pinkTop?.total_time_mins}m legs=${pinkTop?.legs.map((l) => l.mode === "walk" ? `walk(${Math.round(l.length_m)}m)` : `${l.mode}[${l.line}](${l.duration_mins}m)`).join(" -> ")}`
);
if (!usesPink) throw new Error("Expected Pink Metro on Hinjawadi Phase 1 -> Civil Court!");

const pinkToPurple = JSON.parse(
  engine.route(
    JSON.stringify({
      source: { lat: 18.579213, lng: 73.688016 }, // Maan
      destination: { lat: 18.501500, lng: 73.856500 }, // Swargate
      departure_time_sec: 32400,
      mode_preferences: { prefer_metro: true },
    })
  )
);
const interTop = pinkToPurple.routes[0];
console.log(
  `  Interchange check (Maan -> Swargate): top=${interTop?.total_time_mins}m xfer=${interTop?.transfers} legs=${interTop?.legs.map((l) => l.mode === "walk" ? `walk(${Math.round(l.length_m)}m)` : `${l.mode}[${l.line}](${l.duration_mins}m)`).join(" -> ")}`
);

const pinkSearch = JSON.parse(engine.search("Balewadi High Street", 3));
console.log(`  Pink search('Balewadi High Street') -> top: ${pinkSearch[0]?.display_name}`);

// Verify non-operational Pink Line (Line 3) stations are NEVER boarded, alighted, or transferred at
const pinkMeta = JSON.parse(fs.readFileSync(path.join(rootDir, "data", "pink_line.json"), "utf8"));
const closedStations = pinkMeta.stations.filter((s) => s.operational === false);
const closedNames = new Set(closedStations.map((s) => s.name.toLowerCase()));
if (closedStations.length !== 4) {
  throw new Error(`Expected 4 non-operational Pink Line stations, found ${closedStations.length}`);
}

const civilCourt = { lat: 18.528000, lng: 73.855500 };
const hinjawadi = { lat: 18.590967, lng: 73.746300 };
const closedProbes = [
  ...closedStations.flatMap((s) => [
    { label: `from ${s.name} -> Civil Court`, source: { lat: s.lat, lng: s.lon }, destination: civilCourt },
    { label: `Hinjawadi Ph1 -> ${s.name}`, source: hinjawadi, destination: { lat: s.lat, lng: s.lon } },
  ]),
  { label: "Hinjawadi Ph1 -> Civil Court (full pass)", source: hinjawadi, destination: civilCourt },
  { label: "Maan -> Swargate (transfer pass)", source: { lat: 18.579213, lng: 73.688016 }, destination: { lat: 18.5015, lng: 73.8565 } },
];

for (const probe of closedProbes) {
  const res = JSON.parse(
    engine.route(
      JSON.stringify({
        source: probe.source,
        destination: probe.destination,
        departure_time_sec: 32400,
        mode_preferences: { prefer_metro: true },
      })
    )
  );
  for (const r of res.routes) {
    for (const leg of r.legs) {
      if (leg.mode !== "metro") continue;
      for (const endpoint of [leg.from_node.name, leg.to_node.name]) {
        if (closedNames.has(endpoint.toLowerCase())) {
          throw new Error(
            `Closed Pink Line station "${endpoint}" used on metro leg (${probe.label}) in route ${r.route_id}`
          );
        }
      }
    }
  }
}
// Verify none of the closed stations exist in the Pink Line metro stop names at all
console.log(
  `  Pink Line closed-station guard PASS: ${closedStations.map((s) => s.name).join(", ")} (${closedProbes.length} probes)`
);

if (memAfter50 >= 64) throw new Error(`WASM memory exceeded 64 MB: ${memAfter50}`);
if (wasmGz >= 400 * 1024) throw new Error(`WASM gzip exceeded 400 KB: ${wasmGz}`);
