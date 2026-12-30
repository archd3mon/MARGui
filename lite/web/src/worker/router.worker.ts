/// <reference lib="webworker" />
import initWasm, { MargWasm } from '../wasm/marg_wasm.js';
import type { EngineStats, RouteRequest, WorkerResponse } from '../types';

interface MetaManifest {
  assets: Record<string, { file: string; raw_bytes: number; gzip_bytes: number; lazy: boolean }>;
  timetable: {
    calendar_start: string;
    calendar_end: string;
    default_metro_headway_sec: number;
  };
}

let engine: MargWasm | null = null;
let stats: EngineStats = {
  coreReady: false,
  searchReady: false,
  placeCount: 0,
  loadCoreMs: 0,
  loadSearchMs: 0,
  lastQueryMs: null,
  lastSearchMs: null,
  memoryBytes: 0,
  stopCount: 0,
  patternCount: 0,
  nodeCount: 0,
  calendarStart: '20260223',
  calendarEnd: '20260822',
  defaultMetroHeadwaySec: 420,
};

function post(msg: WorkerResponse): void {
  self.postMessage(msg);
}

async function fetchBytes(url: string): Promise<Uint8Array> {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Failed to fetch ${url}: ${res.status}`);
  return new Uint8Array(await res.arrayBuffer());
}

async function bootstrap(dataRoot: string): Promise<void> {
  const t0 = performance.now();
  const resolvedRoot = dataRoot;

  post({ type: 'progress', message: 'Loading routing data...' });
  const metaRes = await fetch(`${resolvedRoot}meta.json`);
  if (!metaRes.ok) throw new Error(`Failed to load meta.json (${metaRes.status})`);
  const meta: MetaManifest = await metaRes.json();

  stats.calendarStart = meta.timetable.calendar_start;
  stats.calendarEnd = meta.timetable.calendar_end;
  stats.defaultMetroHeadwaySec = meta.timetable.default_metro_headway_sec;

  const [_, graph, geom, timetable, transfers, strings] = await Promise.all([
    initWasm(),
    fetchBytes(`${resolvedRoot}${meta.assets.graph.file}`),
    fetchBytes(`${resolvedRoot}${meta.assets.geom.file}`),
    fetchBytes(`${resolvedRoot}${meta.assets.timetable.file}`),
    fetchBytes(`${resolvedRoot}${meta.assets.transfers.file}`),
    fetchBytes(`${resolvedRoot}${meta.assets.strings.file}`),
  ]);

  post({ type: 'progress', message: 'Initializing WASM router...' });
  engine = new MargWasm(graph, geom, timetable, transfers, strings);
  stats.coreReady = true;
  stats.loadCoreMs = Math.round(performance.now() - t0);
  stats.memoryBytes = engine.memory_bytes();
  stats.stopCount = engine.stop_count();
  stats.patternCount = engine.pattern_count();
  stats.nodeCount = engine.node_count();

  post({ type: 'ready', stats: { ...stats } });

  // Lazily fetch & load the 40k-place search index AFTER map & router are usable
  const ts = performance.now();
  try {
    const searchBytes = await fetchBytes(`${resolvedRoot}${meta.assets.search.file}`);
    const count = engine.load_search(searchBytes);
    stats.searchReady = true;
    stats.placeCount = count;
    stats.loadSearchMs = Math.round(performance.now() - ts);
    stats.memoryBytes = engine.memory_bytes();
    post({ type: 'search-ready', stats: { ...stats } });
  } catch (err) {
    post({
      type: 'error',
      message: `Search index failed to load: ${err instanceof Error ? err.message : String(err)}`,
    });
  }
}

let started = false;

self.onmessage = (event: MessageEvent) => {
  const msg = event.data as
    | { type: 'init'; dataRoot: string }
    | { type: 'search'; id: number; query: string; limit: number }
    | { type: 'route'; id: number; request: RouteRequest };

  if (msg.type === 'init') {
    if (started) return;
    started = true;
    bootstrap(msg.dataRoot).catch((err) => {
      post({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    });
    return;
  }

  if (!engine) {
    post({ type: 'error', id: msg.id, message: 'Engine is still loading' });
    return;
  }

  if (msg.type === 'search') {
    const t0 = performance.now();
    const raw = engine.search(msg.query, msg.limit);
    const dt = performance.now() - t0;
    stats.lastSearchMs = dt;
    post({
      type: 'search-result',
      id: msg.id,
      places: JSON.parse(raw),
      durationMs: dt,
    });
    return;
  }

  if (msg.type === 'route') {
    try {
      const t0 = performance.now();
      const raw = engine.route(JSON.stringify(msg.request));
      const dt = performance.now() - t0;
      const mem = engine.memory_bytes();
      stats.lastQueryMs = dt;
      stats.memoryBytes = mem;
      post({
        type: 'route-result',
        id: msg.id,
        response: JSON.parse(raw),
        durationMs: dt,
        memoryBytes: mem,
      });
    } catch (err) {
      post({
        type: 'error',
        id: msg.id,
        message: err instanceof Error ? err.message : String(err),
      });
    }
  }
};
