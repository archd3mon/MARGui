import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import init, { MargWasm } from '../web/src/wasm/marg_wasm.js';

const rootDir = path.resolve(import.meta.dirname, '..');
const dataDir = path.join(rootDir, 'data', 'out');
const meta = JSON.parse(fs.readFileSync(path.join(dataDir, 'meta.json'), 'utf8'));
const read = (k) => fs.readFileSync(path.join(dataDir, meta.assets[k].file));

await init({ module_or_path: fs.readFileSync(path.join(rootDir, 'web/src/wasm/marg_wasm_bg.wasm')) });
const engine = new MargWasm(read('graph'), read('geom'), read('timetable'), read('transfers'), read('strings'));

// Mirror of computeRouteBreakdown & mergeIdenticalBusOptions from web/src/utils/format.ts
function computeBreakdown(route, requestedDepSec) {
  const raw = [];
  let cursor = requestedDepSec;
  for (let i = 0; i < route.legs.length; i++) {
    const leg = route.legs[i];
    if (leg.mode === 'walk') {
      const startSec = cursor;
      const endSec = startSec + Math.max(0, leg.duration_sec);
      raw.push({ kind: 'walk', startSec, endSec, legIndex: i });
      cursor = endSec;
    } else {
      const boardSec = leg.depart_sec !== undefined ? Math.max(cursor, leg.depart_sec) : cursor;
      if (boardSec - cursor >= 30) {
        raw.push({ kind: 'wait', startSec: cursor, endSec: boardSec });
      }
      const arriveSec =
        leg.arrive_sec !== undefined
          ? Math.max(boardSec, leg.arrive_sec)
          : boardSec + Math.max(0, leg.duration_sec);
      raw.push({ kind: 'ride', startSec: boardSec, endSec: arriveSec, legIndex: i });
      cursor = arriveSec;
    }
  }
  const boundaries = new Array(raw.length + 1);
  boundaries[0] = Math.round(raw[0].startSec / 60);
  for (let i = 0; i < raw.length; i++) {
    boundaries[i + 1] = Math.max(boundaries[i], Math.round(raw[i].endSec / 60));
  }
  const departMin = boundaries[0];
  const arriveMin = boundaries[raw.length];
  const totalMin = arriveMin - departMin;
  let walkMin = 0, waitMin = 0, rideMin = 0;
  const steps = [];
  for (let i = 0; i < raw.length; i++) {
    const startMin = boundaries[i], endMin = boundaries[i + 1], durMin = endMin - startMin;
    if (raw[i].kind === 'wait' && durMin === 0) continue;
    if (raw[i].kind === 'walk') walkMin += durMin;
    else if (raw[i].kind === 'wait') waitMin += durMin;
    else rideMin += durMin;
    steps.push({ kind: raw[i].kind, startMin, endMin, durMin });
  }
  return { departMin, arriveMin, totalMin, walkMin, waitMin, rideMin, steps };
}

function mergeBus(routes, depSec) {
  const out = [];
  const map = new Map();
  for (const r of routes) {
    const bd = computeBreakdown(r, depSec);
    const tl = r.legs.filter((l) => l.mode !== 'walk');
    const allBus = tl.length > 0 && tl.every((l) => l.mode === 'bus');
    if (allBus) {
      const stopKey = tl.map((l) => `${l.from_node.name}>${l.to_node.name}`).join('|');
      const key = `${bd.departMin}:${bd.arriveMin}:${bd.totalMin}:${r.transfers}:${Math.round(r.total_walk_m / 20)}:${stopKey}`;
      if (map.has(key)) {
        const entry = out[map.get(key)];
        for (const l of tl) if (!entry.lines.includes(l.line)) entry.lines.push(l.line);
        continue;
      }
      map.set(key, out.length);
    }
    out.push({ lines: tl.map((l) => l.line), bd });
  }
  return out;
}

const probes = [
  ['Shivaji Nagar -> Swargate', { lat: 18.5325, lng: 73.8495 }, { lat: 18.5015, lng: 73.8565 }, 9 * 3600 + 15 * 60],
  ['Vanaz -> Pune Railway Station', { lat: 18.5133, lng: 73.805 }, { lat: 18.529, lng: 73.8755 }, 8 * 3600 + 45 * 60],
  ['Hinjawadi Ph1 -> Civil Court', { lat: 18.590967, lng: 73.7463 }, { lat: 18.528, lng: 73.8555 }, 9 * 3600 + 30 * 60],
  ['Maan -> Swargate (transfer)', { lat: 18.579213, lng: 73.688016 }, { lat: 18.5015, lng: 73.8565 }, 9 * 3600],
  ['Swargate -> Hinjawadi (02:00)', { lat: 18.5015, lng: 73.8565 }, { lat: 18.590967, lng: 73.7463 }, 2 * 3600],
];

let checked = 0;
for (const [label, src, dst, dep] of probes) {
  const resp = JSON.parse(engine.route(JSON.stringify({ source: src, destination: dst, departure_time_sec: dep, mode_preferences: {} })));
  for (const r of resp.routes) {
    const bd = computeBreakdown(r, resp.departure_time_used);
    const sumSteps = bd.steps.reduce((s, x) => s + x.durMin, 0);
    assert.equal(sumSteps, bd.totalMin, `${label} ${r.route_id}: sum(steps)=${sumSteps} != total=${bd.totalMin}`);
    assert.equal(bd.walkMin + bd.waitMin + bd.rideMin, bd.totalMin, `${label} ${r.route_id}: walk+wait+ride != total`);
    for (const s of bd.steps) {
      assert.equal(s.durMin, s.endMin - s.startMin, `${label} ${r.route_id}: step durMin != end-start`);
    }
    checked++;
  }
  if (label === 'Shivaji Nagar -> Swargate') {
    const merged = mergeBus(resp.routes, resp.departure_time_used);
    console.log('  Shivaji Nagar -> Swargate merged cards:', merged.map((m) => `${m.lines.join(' · ')} (${m.bd.totalMin}m)`).join(' | '));
    const busCard = merged.find((m) => m.lines.length >= 2);
    assert.ok(busCard, 'Expected identical bus options (13, 17B, 17) to merge into one card');
    assert.equal(merged[0].bd.totalMin, 15, 'Expected Shivaji Nagar -> Swargate metro total = 15 min (09:15-09:30)');
    assert.equal(merged[0].bd.steps.map((s) => s.durMin).join('+'), '1+6+6+2', 'Expected 1+6+6+2=15 min');
  }
}

console.log(`PASS: ${checked} routes across ${probes.length} trips obey exact rounding sum invariants`);
