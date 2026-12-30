import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ItineraryPanel } from './components/ItineraryPanel';
import { MapView } from './components/MapView';
import { ResultsPanel } from './components/ResultsPanel';
import { type ExampleTrip, SearchPanel } from './components/SearchPanel';
import type {
  EngineStats,
  ModePreferences,
  Place,
  Point,
  RouteOption,
  RouteResponse,
  SelectedPlace,
} from './types';
import { formatMb, timeInputToSeconds } from './utils/format';
import { RouterClient } from './worker/client';

type View = 'search' | 'results' | 'itinerary';
const SHEET_SNAPS = [0.14, 0.5, 0.92] as const;

export function App() {
  const isEmbed = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get('embed') === '1';
  }, []);

  const clientRef = useRef<RouterClient | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [progress, setProgress] = useState('Starting worker…');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [stats, setStats] = useState<EngineStats>({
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
  });

  const [view, setView] = useState<View>('search');
  const [origin, setOrigin] = useState<SelectedPlace | null>(null);
  const [destination, setDestination] = useState<SelectedPlace | null>(null);
  const [originText, setOriginText] = useState('');
  const [destText, setDestText] = useState('');
  const [departureTime, setDepartureTime] = useState('09:15:00');
  const [prefs, setPrefs] = useState<ModePreferences>({
    rush_hour_slowdown: false,
    metro_headway_sec: 420,
  });
  const [routing, setRouting] = useState(false);
  const [response, setResponse] = useState<RouteResponse | null>(null);
  const [selectedRoute, setSelectedRoute] = useState<RouteOption | null>(null);
  const [highlightedLeg, setHighlightedLeg] = useState<number | null>(null);

  // Mobile draggable bottom sheet state (snap fractions from tokens.json: 0.14 / 0.5 / 0.92)
  const [sheetSnap, setSheetSnap] = useState<number>(SHEET_SNAPS[1]);
  const [dragOffsetPx, setDragOffsetPx] = useState<number | null>(null);
  const dragStartY = useRef(0);
  const dragBaseSnap = useRef<number>(SHEET_SNAPS[1]);

  useEffect(() => {
    const client = new RouterClient({
      onProgress: (m) => setProgress(m),
      onReady: (s) => {
        setStats(s);
        setProgress('Ready');
      },
      onSearchReady: (s) => setStats(s),
      onError: (m) => setErrorMsg(m),
    });
    clientRef.current = client;
    return () => {
      client.dispose();
      clientRef.current = null;
    };
  }, []);

  const searchPlaces = useCallback(async (q: string): Promise<Place[]> => {
    if (!clientRef.current) return [];
    const res = await clientRef.current.search(q, 6);
    setStats((prev) => ({ ...prev, lastSearchMs: res.durationMs }));
    return res.places;
  }, []);

  const runRoute = useCallback(
    async (src: SelectedPlace, dst: SelectedPlace, timeStr: string, p: ModePreferences) => {
      if (!clientRef.current) return;
      setRouting(true);
      setErrorMsg(null);
      setHighlightedLeg(null);
      try {
        const res = await clientRef.current.route({
          source: { lat: src.lat, lng: src.lng },
          destination: { lat: dst.lat, lng: dst.lng },
          departure_time_sec: timeInputToSeconds(timeStr),
          mode_preferences: p,
        });
        setResponse(res.response);
        setSelectedRoute(res.response.routes[0] ?? null);
        setStats((prev) => ({
          ...prev,
          lastQueryMs: res.durationMs,
          memoryBytes: res.memoryBytes,
        }));
        setView('results');
        setSheetSnap(SHEET_SNAPS[1]);
      } catch (err) {
        setErrorMsg(err instanceof Error ? err.message : String(err));
      } finally {
        setRouting(false);
      }
    },
    []
  );

  const handleRunExample = (ex: ExampleTrip) => {
    setOrigin(ex.origin);
    setDestination(ex.destination);
    setOriginText(ex.origin.label);
    setDestText(ex.destination.label);
    setDepartureTime(ex.departureTime);
    void runRoute(ex.origin, ex.destination, ex.departureTime, prefs);
  };

  const handleSwap = () => {
    setOrigin(destination);
    setDestination(origin);
    setOriginText(destText);
    setDestText(originText);
  };

  const handleDropPin = (kind: 'origin' | 'dest', point: Point) => {
    const label = `${point.lat.toFixed(4)}, ${point.lng.toFixed(4)}`;
    const sel: SelectedPlace = { label, lat: point.lat, lng: point.lng };
    if (kind === 'origin') {
      setOrigin(sel);
      setOriginText(label);
    } else {
      setDestination(sel);
      setDestText(label);
    }
  };

  // Bottom sheet drag handlers
  const onHandlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    dragStartY.current = e.clientY;
    dragBaseSnap.current = sheetSnap;
    setDragOffsetPx(0);
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onHandlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (dragOffsetPx === null) return;
    setDragOffsetPx(e.clientY - dragStartY.current);
  };

  const onHandlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (dragOffsetPx === null) return;
    const vh = window.innerHeight || 700;
    const currentFrac = dragBaseSnap.current - dragOffsetPx / vh;
    let closest: number = SHEET_SNAPS[0];
    for (const s of SHEET_SNAPS) {
      if (Math.abs(s - currentFrac) < Math.abs(closest - currentFrac)) {
        closest = s;
      }
    }
    setSheetSnap(closest);
    setDragOffsetPx(null);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  // Sheet CSS height relative to main-area so engine-stats stays visible at every snap
  const sheetHeightStyle =
    dragOffsetPx !== null
      ? `clamp(14%, calc(${dragBaseSnap.current * 100}% - ${dragOffsetPx}px), 92%)`
      : `${sheetSnap * 100}%`;

  const [isMobile, setIsMobile] = useState(
    () => typeof window !== 'undefined' && window.innerWidth < 768
  );
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 767px)');
    const onChange = (e: MediaQueryListEvent) => setIsMobile(e.matches);
    setIsMobile(mq.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  useEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, [view]);

  return (
    <div className="app-shell">
      {!isEmbed && (
        <header className="topbar">
          <div className="brand">
            <img src="./icons/icon.svg" alt="" className="brand-mark" />
            <span className="brand-title">Marg Lite</span>
            <span className="brand-badge">Pune · WASM</span>
          </div>
          <div className="topbar-meta">
            <span className="hide-sm">Zero backend · Static GTFS (23 Feb – 22 Aug 2026)</span>
            <span>
              <span className={`status-dot ${errorMsg ? 'err' : stats.coreReady ? 'ok' : 'loading'}`} />
              {stats.coreReady ? 'Offline-ready' : progress}
            </span>
          </div>
        </header>
      )}

      <div className="main-area">
        <aside
          className={`sidebar ${dragOffsetPx !== null ? 'dragging' : ''}`}
          style={isMobile ? { height: sheetHeightStyle } : undefined}
        >
          <div
            className="sheet-handle-area"
            role="button"
            tabIndex={0}
            aria-label="Drag bottom sheet"
            onPointerDown={onHandlePointerDown}
            onPointerMove={onHandlePointerMove}
            onPointerUp={onHandlePointerUp}
            onClick={() => {
              const nextIdx = (SHEET_SNAPS.indexOf(sheetSnap as (typeof SHEET_SNAPS)[number]) + 1) % SHEET_SNAPS.length;
              setSheetSnap(SHEET_SNAPS[nextIdx]);
            }}
          >
            <div className="sheet-handle" />
          </div>

          <div ref={scrollRef} className="panel-scroll">
            {errorMsg && <div className="warning-banner">{errorMsg}</div>}

            {view === 'search' && (
              <SearchPanel
                coreReady={stats.coreReady}
                searchReady={stats.searchReady}
                origin={origin}
                destination={destination}
                originText={originText}
                destText={destText}
                departureTime={departureTime}
                prefs={prefs}
                calendarStart={stats.calendarStart}
                calendarEnd={stats.calendarEnd}
                routing={routing}
                onOriginText={setOriginText}
                onDestText={setDestText}
                onSelectOrigin={setOrigin}
                onSelectDest={setDestination}
                onSwap={handleSwap}
                onTimeChange={setDepartureTime}
                onPrefsChange={setPrefs}
                onSearchPlaces={searchPlaces}
                onRoute={() => {
                  if (origin && destination) {
                    void runRoute(origin, destination, departureTime, prefs);
                  }
                }}
                onRunExample={handleRunExample}
              />
            )}

            {view === 'results' && response && (
              <ResultsPanel
                originLabel={origin?.label ?? 'Origin'}
                destLabel={destination?.label ?? 'Destination'}
                response={response}
                selectedId={selectedRoute?.route_id ?? null}
                onSelect={(r) => {
                  setSelectedRoute(r);
                  setHighlightedLeg(null);
                  setView('itinerary');
                }}
                onBack={() => {
                  setHighlightedLeg(null);
                  setView('search');
                }}
              />
            )}

            {view === 'itinerary' && selectedRoute && (
              <ItineraryPanel
                route={selectedRoute}
                highlightedLeg={highlightedLeg}
                onHighlightLeg={setHighlightedLeg}
                onBack={() => {
                  setHighlightedLeg(null);
                  setView('results');
                }}
              />
            )}
          </div>

          <footer className="engine-stats" aria-label="Engine statistics">
            <span>
              <span className={`status-dot ${stats.coreReady ? 'ok' : 'loading'}`} />
              {stats.lastQueryMs !== null
                ? `Query ${stats.lastQueryMs.toFixed(1)} ms`
                : stats.coreReady
                  ? `Load ${stats.loadCoreMs} ms`
                  : progress}
            </span>
            <span>
              {stats.memoryBytes > 0 ? `WASM ${formatMb(stats.memoryBytes)}` : '—'}
              {stats.searchReady ? ` · ${Math.round(stats.placeCount / 1000)}k places` : ''}
            </span>
          </footer>
        </aside>

        <MapView
          origin={origin}
          destination={destination}
          route={selectedRoute}
          highlightedLeg={highlightedLeg}
          onDropPin={handleDropPin}
        />

        {isEmbed && (
          <div className="embed-pill">Marg Lite · Pune WASM</div>
        )}
      </div>
    </div>
  );
}
