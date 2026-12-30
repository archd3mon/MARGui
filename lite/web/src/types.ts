export interface Point {
  lat: number;
  lng: number;
}

export interface Place {
  name: string;
  display_name: string;
  lat: number;
  lon: number;
  kind: string;
  score: number;
}

export interface NodeRef {
  name: string;
  lat: number;
  lon: number;
}

export interface Leg {
  mode: 'walk' | 'bus' | 'metro';
  line: string;
  from_node: NodeRef;
  to_node: NodeRef;
  length_m: number;
  duration_sec: number;
  duration_mins: number;
  depart_sec?: number;
  arrive_sec?: number;
  stops_count?: number;
  path: [number, number][];
}

export interface RouteOption {
  route_id: string;
  route_type: string;
  total_time_mins: number;
  total_time_sec: number;
  transfers: number;
  total_walk_m: number;
  uses_metro: boolean;
  score: number;
  legs: Leg[];
}

export interface ModePreferences {
  prefer_metro?: boolean;
  prefer_bus?: boolean;
  avoid_walking?: boolean;
  exclude_metro?: boolean;
  rush_hour_slowdown?: boolean;
  metro_headway_sec?: number;
}

export interface RouteRequest {
  source: Point;
  destination: Point;
  departure_time_sec: number;
  mode_preferences: ModePreferences;
}

export interface RouteResponse {
  routes: RouteOption[];
  warnings: string[];
  departure_time_used: number;
}

export interface SelectedPlace {
  label: string;
  lat: number;
  lng: number;
}

export interface EngineStats {
  coreReady: boolean;
  searchReady: boolean;
  placeCount: number;
  loadCoreMs: number;
  loadSearchMs: number;
  lastQueryMs: number | null;
  lastSearchMs: number | null;
  memoryBytes: number;
  stopCount: number;
  patternCount: number;
  nodeCount: number;
  calendarStart: string;
  calendarEnd: string;
  defaultMetroHeadwaySec: number;
}

export type WorkerResponse =
  | { type: 'progress'; message: string }
  | { type: 'ready'; stats: EngineStats }
  | { type: 'search-ready'; stats: EngineStats }
  | { type: 'search-result'; id: number; places: Place[]; durationMs: number }
  | { type: 'route-result'; id: number; response: RouteResponse; durationMs: number; memoryBytes: number }
  | { type: 'error'; id?: number; message: string };
