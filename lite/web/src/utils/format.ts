import type { Leg, RouteOption, RouteResponse } from '../types';

export type LineVariant = 'walk' | 'bus' | 'metro' | 'metro-aqua' | 'metro-pink';

export function formatDistance(m: number): string {
  if (m >= 1000) return `${(m / 1000).toFixed(1)} km`;
  return `${Math.round(m)} m`;
}

export function formatClock(secSinceMidnight: number): string {
  return formatClockMin(Math.round(secSinceMidnight / 60));
}

export function formatClockMin(minSinceMidnight: number): string {
  const mTotal = ((Math.round(minSinceMidnight) % 1440) + 1440) % 1440;
  const h = Math.floor(mTotal / 60);
  const m = mTotal % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

export function formatMins(mins: number): string {
  const v = Math.max(0, Math.round(mins));
  if (v >= 60) {
    const h = Math.floor(v / 60);
    const m = v % 60;
    return m === 0 ? `${h} h` : `${h} h ${m} min`;
  }
  return `${v} min`;
}

export function formatDurationShort(sec: number): string {
  return formatMins(Math.round(sec / 60));
}

export function timeInputToSeconds(value: string): number {
  const parts = value.trim().split(':').map((p) => Number.parseInt(p, 10) || 0);
  const h = Math.min(23, Math.max(0, parts[0] ?? 9));
  const m = Math.min(59, Math.max(0, parts[1] ?? 0));
  const s = Math.min(59, Math.max(0, parts[2] ?? 0));
  return h * 3600 + m * 60 + s;
}

export function formatMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatCalendarDate(yyyymmdd: string): string {
  if (!/^\d{8}$/.test(yyyymmdd)) return yyyymmdd;
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const y = yyyymmdd.slice(0, 4);
  const m = months[Number.parseInt(yyyymmdd.slice(4, 6), 10) - 1] ?? '';
  const d = Number.parseInt(yyyymmdd.slice(6, 8), 10);
  return `${d} ${m} ${y}`;
}

export function lineColorVariant(mode: Leg['mode'], line: string): LineVariant {
  if (mode !== 'metro') return mode;
  const lower = line.toLowerCase();
  if (lower.includes('pink')) return 'metro-pink';
  if (lower.includes('aqua')) return 'metro-aqua';
  return 'metro';
}

export function lineDisplayColor(mode: Leg['mode'], line: string): string {
  const v = lineColorVariant(mode, line);
  if (v === 'metro-pink') return '#E91E63';
  if (v === 'metro-aqua') return '#1ABC9C';
  if (v === 'metro') return '#AF52DE';
  if (v === 'bus') return '#007AFF';
  return '#8E8E93';
}

export interface TimelineStep {
  kind: 'walk' | 'wait' | 'ride';
  startMin: number;
  endMin: number;
  durMin: number;
  durSec: number;
  variant: LineVariant;
  label: string;
  legIndex?: number;
  leg?: Leg;
  waitAtName?: string;
}

export interface RouteBreakdown {
  departMin: number;
  arriveMin: number;
  totalMin: number;
  walkMin: number;
  waitMin: number;
  rideMin: number;
  firstWaitMin: number;
  steps: TimelineStep[];
  segments: TimelineStep[];
  legBounds: { startMin: number; endMin: number; durMin: number }[];
}

/**
 * Single-rounding telescoping timeline calculation.
 * Works strictly in seconds, rounds each boundary timestamp ONCE to whole minutes,
 * and derives every displayed duration as (endMin - startMin).
 *
 * Guaranteed invariants:
 *   sum(steps.map(s => s.durMin)) === totalMin === arriveMin - departMin
 *   walkMin + waitMin + rideMin === totalMin
 *   for every transit leg: legBounds[i].durMin === legBounds[i].endMin - legBounds[i].startMin
 */
export function computeRouteBreakdown(route: RouteOption, requestedDepSec: number): RouteBreakdown {
  const legs = route.legs;
  interface RawStep {
    kind: 'walk' | 'wait' | 'ride';
    startSec: number;
    endSec: number;
    variant: LineVariant;
    label: string;
    legIndex?: number;
    leg?: Leg;
    waitAtName?: string;
  }

  const raw: RawStep[] = [];
  let cursor = requestedDepSec;

  for (let i = 0; i < legs.length; i++) {
    const leg = legs[i];
    if (leg.mode === 'walk') {
      const startSec = cursor;
      const endSec = startSec + Math.max(0, leg.duration_sec);
      raw.push({
        kind: 'walk',
        startSec,
        endSec,
        variant: 'walk',
        label: 'Walk',
        legIndex: i,
        leg,
      });
      cursor = endSec;
    } else {
      const boardSec = leg.depart_sec !== undefined ? Math.max(cursor, leg.depart_sec) : cursor;
      const waitSec = boardSec - cursor;
      if (waitSec >= 30) {
        raw.push({
          kind: 'wait',
          startSec: cursor,
          endSec: boardSec,
          variant: 'walk',
          label: `Wait at ${leg.from_node.name}`,
          waitAtName: leg.from_node.name,
        });
      }
      const arriveSec =
        leg.arrive_sec !== undefined
          ? Math.max(boardSec, leg.arrive_sec)
          : boardSec + Math.max(0, leg.duration_sec);
      raw.push({
        kind: 'ride',
        startSec: boardSec,
        endSec: arriveSec,
        variant: lineColorVariant(leg.mode, leg.line),
        label: leg.mode === 'metro' ? leg.line : `Bus ${leg.line}`,
        legIndex: i,
        leg,
      });
      cursor = arriveSec;
    }
  }

  // Fallback if route somehow had zero legs
  if (raw.length === 0) {
    const endSec = requestedDepSec + Math.max(0, route.total_time_sec);
    const dMin = Math.round(requestedDepSec / 60);
    const aMin = Math.max(dMin, Math.round(endSec / 60));
    return {
      departMin: dMin,
      arriveMin: aMin,
      totalMin: aMin - dMin,
      walkMin: 0,
      waitMin: 0,
      rideMin: 0,
      firstWaitMin: 0,
      steps: [],
      segments: [],
      legBounds: [],
    };
  }

  // Round each boundary timestamp ONCE, enforcing non-decreasing monotonicity
  const boundaries: number[] = new Array(raw.length + 1);
  boundaries[0] = Math.round(raw[0].startSec / 60);
  for (let i = 0; i < raw.length; i++) {
    const roundedEnd = Math.round(raw[i].endSec / 60);
    boundaries[i + 1] = Math.max(boundaries[i], roundedEnd);
  }

  const departMin = boundaries[0];
  const arriveMin = boundaries[raw.length];
  const totalMin = arriveMin - departMin;

  const legBounds: { startMin: number; endMin: number; durMin: number }[] = legs.map(() => ({
    startMin: departMin,
    endMin: departMin,
    durMin: 0,
  }));

  const steps: TimelineStep[] = [];
  let walkMin = 0;
  let waitMin = 0;
  let rideMin = 0;
  let firstWaitMin = 0;

  for (let i = 0; i < raw.length; i++) {
    const r = raw[i];
    const startMin = boundaries[i];
    const endMin = boundaries[i + 1];
    const durMin = endMin - startMin;
    const durSec = Math.max(0, r.endSec - r.startSec);

    if (r.kind === 'wait' && durMin === 0) {
      // Omit zero-minute wait rows (they contribute 0 to both total and legend)
      continue;
    }

    if (r.kind === 'walk') walkMin += durMin;
    else if (r.kind === 'wait') {
      waitMin += durMin;
      if (firstWaitMin === 0 && durMin > 0) firstWaitMin = durMin;
    } else rideMin += durMin;

    if (r.legIndex !== undefined) {
      legBounds[r.legIndex] = { startMin, endMin, durMin };
    }

    steps.push({
      kind: r.kind,
      startMin,
      endMin,
      durMin,
      durSec,
      variant: r.variant,
      label: r.label,
      legIndex: r.legIndex,
      leg: r.leg,
      waitAtName: r.waitAtName,
    });
  }

  const segments = steps.filter((s) => s.durSec > 0 || s.durMin > 0);

  return {
    departMin,
    arriveMin,
    totalMin,
    walkMin,
    waitMin,
    rideMin,
    firstWaitMin,
    steps,
    segments,
    legBounds,
  };
}

export interface MergedRoute {
  primary: RouteOption;
  variants: RouteOption[];
  mergedLines: string[];
  breakdown: RouteBreakdown;
}

/**
 * Merges identical bus-only options (same depart/arrive minutes, totalMin,
 * transfers, rounded walk distance, and boarding/alighting stop pair) into one card,
 * e.g. "13 · 17B · 17".
 */
export function mergeIdenticalBusOptions(
  routes: RouteOption[],
  requestedDepSec: number
): MergedRoute[] {
  const out: MergedRoute[] = [];
  const keyToIdx = new Map<string, number>();

  for (const r of routes) {
    const bd = computeRouteBreakdown(r, requestedDepSec);
    const transitLegs = r.legs.filter((l) => l.mode !== 'walk');
    const isAllBus = transitLegs.length > 0 && transitLegs.every((l) => l.mode === 'bus');

    if (isAllBus) {
      const stopKey = transitLegs
        .map((l) => `${l.from_node.name}>${l.to_node.name}`)
        .join('|');
      const key = `${bd.departMin}:${bd.arriveMin}:${bd.totalMin}:${r.transfers}:${Math.round(r.total_walk_m / 20)}:${stopKey}`;
      const existingIdx = keyToIdx.get(key);
      if (existingIdx !== undefined) {
        const entry = out[existingIdx];
        entry.variants.push(r);
        for (const l of transitLegs) {
          if (l.line && !entry.mergedLines.includes(l.line)) {
            entry.mergedLines.push(l.line);
          }
        }
        continue;
      }
      keyToIdx.set(key, out.length);
    }

    const lines: string[] = [];
    for (const l of transitLegs) {
      if (l.line && !lines.includes(l.line)) lines.push(l.line);
    }
    out.push({
      primary: r,
      variants: [r],
      mergedLines: lines,
      breakdown: bd,
    });
  }

  return out;
}

export interface RouteBadge {
  label: string;
  tone: 'blue' | 'green' | 'purple' | 'orange' | 'neutral';
}

export function deriveRouteBadge(
  merged: MergedRoute,
  index: number,
  allMerged: MergedRoute[]
): RouteBadge | null {
  const route = merged.primary;
  if (index === 0 || route.route_type === 'recommended') {
    return { label: 'Recommended', tone: 'blue' };
  }
  if (route.route_type === 'walk') {
    return { label: 'Walk only', tone: 'neutral' };
  }
  const top = allMerged[0];
  if (!top) return null;

  const diffMin = merged.breakdown.totalMin - top.breakdown.totalMin;

  if (route.route_type === 'fastest' && diffMin < 0) {
    return { label: `Fastest · ${Math.abs(diffMin)} min faster`, tone: 'green' };
  }
  if (route.route_type === 'fastest') {
    return { label: 'Fastest', tone: 'green' };
  }
  if (diffMin < 0) {
    return { label: `${Math.abs(diffMin)} min faster`, tone: 'green' };
  }
  if (route.transfers < top.primary.transfers) {
    return { label: 'Fewer transfers', tone: 'purple' };
  }
  if (route.total_walk_m < top.primary.total_walk_m - 100) {
    return { label: 'Less walking', tone: 'orange' };
  }
  if (top.primary.uses_metro && !route.uses_metro) {
    return { label: diffMin > 0 ? `Bus only · +${diffMin} min` : 'Bus only', tone: 'neutral' };
  }
  if (diffMin > 0) {
    return { label: `+${diffMin} min`, tone: 'neutral' };
  }
  return null;
}

export function detectLateNightGap(response: RouteResponse): number | null {
  if (response.routes.length === 0) return null;
  const transitRoutes = response.routes.filter((r) => r.route_type !== 'walk');
  if (transitRoutes.length === 0) return null;
  const waits = transitRoutes
    .map((r) => computeRouteBreakdown(r, response.departure_time_used).firstWaitMin)
    .filter((w) => w > 0);
  if (waits.length === 0) return null;
  const minWait = Math.min(...waits);
  return minWait >= 45 ? minWait : null;
}

export function detectFarFromTransit(response: RouteResponse): boolean {
  return response.warnings.some((w) =>
    /no transit stop reachable|from the pune road graph|snapped to nearest road/i.test(w)
  );
}
