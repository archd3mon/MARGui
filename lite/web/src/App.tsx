import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AboutModal } from './components/AboutModal';
import {
  IconInfo,
  IconMargMark,
  IconSidebarCollapse,
  IconSidebarExpand,
} from './components/Icons';
import { ItineraryPanel } from './components/ItineraryPanel';
import { MapView } from './components/MapView';
import { ResultsPanel } from './components/ResultsPanel';
import { type ExampleTrip, SearchPanel } from './components/SearchPanel';
import { NoticeBanner } from './components/StateNotice';
import type {
  EngineStats,
  ModePreferences,
  Place,
  Point,
  RouteOption,
  RouteResponse,
  SelectedPlace,
} from './types';
import { timeInputToSeconds } from './utils/format';
import { RouterClient } from './worker/client';

type View = 'search' | 'results' | 'itinerary';
const SHEET_SNAPS = [0.14, 0.5, 0.92] as const;
const SNAP_LABELS = ['Peek', 'Half', 'Full'] as const;

export function App() {
  const isEmbed = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    return params.get('embed') === '1';
  }, []);

  const clientRef = useRef<RouterClient | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [isOffline, setIsOffline] = useState(
    () => typeof navigator !== 'undefined' && !navigator.onLine
  );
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
  const didDragRef = useRef(false);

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
    const goOnline = () => setIsOffline(false);
    const goOffline = () => setIsOffline(true);
    window.addEventListener('online', goOnline);
    window.addEventListener('offline', goOffline);
    return () => {
      window.removeEventListener('online', goOnline);
      window.removeEventListener('offline', goOffline);
    };
  }, []);

  useEffect(() => {
    const client = new RouterClient({
      onProgress: () => undefined,
      onReady: (s) => setStats(s),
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
      setView('results');
      setSheetSnap(SHEET_SNAPS[1]);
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

  const handleTryDaytime = () => {
    const nextTime = '09:15:00';
    setDepartureTime(nextTime);
    if (origin && destination) {
      void runRoute(origin, destination, nextTime, prefs);
    }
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

  // Bottom sheet drag handlers + single-pointer / keyboard snap cycle
  const onHandlePointerDown = (e: React.PointerEvent<HTMLButtonElement>) => {
    dragStartY.current = e.clientY;
    dragBaseSnap.current = sheetSnap;
    didDragRef.current = false;
    setDragOffsetPx(0);
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onHandlePointerMove = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (dragOffsetPx === null) return;
    const dy = e.clientY - dragStartY.current;
    if (Math.abs(dy) > 6) didDragRef.current = true;
    setDragOffsetPx(dy);
  };

  const finishDrag = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (dragOffsetPx === null) return;
    if (didDragRef.current) {
      const vh = window.innerHeight || 700;
      const currentFrac = dragBaseSnap.current - dragOffsetPx / vh;
      let closest: number = SHEET_SNAPS[0];
      for (const s of SHEET_SNAPS) {
        if (Math.abs(s - currentFrac) < Math.abs(closest - currentFrac)) {
          closest = s;
        }
      }
      setSheetSnap(closest);
    }
    setDragOffsetPx(null);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const cycleSheetSnap = () => {
    if (didDragRef.current) {
      didDragRef.current = false;
      return;
    }
    const idx = SHEET_SNAPS.indexOf(sheetSnap as (typeof SHEET_SNAPS)[number]);
    const nextIdx = (idx + 1) % SHEET_SNAPS.length;
    setSheetSnap(SHEET_SNAPS[nextIdx]);
  };

  const sheetSnapIdx = Math.max(0, SHEET_SNAPS.indexOf(sheetSnap as (typeof SHEET_SNAPS)[number]));
  const nextSnapLabel = SNAP_LABELS[(sheetSnapIdx + 1) % SHEET_SNAPS.length];

  const sheetHeightStyle =
    dragOffsetPx !== null
      ? `clamp(14%, calc(${dragBaseSnap.current * 100}% - ${dragOffsetPx}px), 92%)`
      : `${sheetSnap * 100}%`;

  useEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, [view]);

  const headwayMin = Math.round((prefs.metro_headway_sec ?? 420) / 60);

  return (
    <div className="app-shell">
      <MapView
        origin={origin}
        destination={destination}
        route={selectedRoute}
        highlightedLeg={highlightedLeg}
        sheetSnap={sheetSnap}
        isMobile={isMobile}
        sidebarOpen={!isMobile && !sidebarCollapsed}
        isOffline={isOffline}
        onDropPin={handleDropPin}
      />

      {/* Mobile-only small floating About button */}
      {isMobile && (
        <button
          type="button"
          className="mobile-about-fab"
          aria-label="About this demo"
          title="About this demo"
          onClick={() => setAboutOpen(true)}
        >
          <IconInfo size={18} />
        </button>
      )}

      {/* Desktop collapsed expand button */}
      {!isMobile && sidebarCollapsed && (
        <button
          type="button"
          className="sidebar-expand-fab"
          aria-label="Open Marg sidebar"
          onClick={() => setSidebarCollapsed(false)}
        >
          <IconMargMark size={20} />
          <span className="expand-label">Marg</span>
          <IconSidebarExpand size={18} />
        </button>
      )}

      {/* Floating Desktop Sidebar / Mobile Bottom Sheet */}
      {(!sidebarCollapsed || isMobile) && (
        <aside
          className={`sidebar ${dragOffsetPx !== null ? 'dragging' : ''} ${
            isMobile && sheetSnap <= SHEET_SNAPS[0] ? 'is-peek' : ''
          }`}
          style={isMobile ? { height: sheetHeightStyle } : undefined}
          aria-label="Trip planner"
        >
          {/* Mobile grab handle + single-pointer / keyboard snap cycle */}
          <button
            type="button"
            className="sheet-handle-area"
            aria-label={`Resize panel (${SNAP_LABELS[sheetSnapIdx]} view; tap for ${nextSnapLabel})`}
            onPointerDown={onHandlePointerDown}
            onPointerMove={onHandlePointerMove}
            onPointerUp={finishDrag}
            onPointerCancel={finishDrag}
            onLostPointerCapture={finishDrag}
            onClick={cycleSheetSnap}
          >
            <span className="sheet-handle" aria-hidden="true" />
            <span className="sheet-snap-hint" aria-hidden="true">
              {SNAP_LABELS[sheetSnapIdx]} · Tap for {nextSnapLabel}
            </span>
          </button>

          {/* Desktop internal sidebar brand row (NOT a full-width topbar) */}
          {!isMobile && (
            <div className="sidebar-brand-row">
              <div className="sidebar-brand">
                <IconMargMark size={22} />
                <span className="sidebar-wordmark">Marg</span>
              </div>
              <button
                type="button"
                className="sidebar-collapse-btn"
                aria-label="Collapse sidebar"
                title="Collapse sidebar"
                onClick={() => setSidebarCollapsed(true)}
              >
                <IconSidebarCollapse size={18} />
              </button>
            </div>
          )}

          <div ref={scrollRef} className="panel-scroll">
            {errorMsg && (
              <NoticeBanner tone="warning" title="Something went wrong">
                {errorMsg}
              </NoticeBanner>
            )}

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

            {view === 'results' && (
              <ResultsPanel
                originLabel={origin?.label ?? 'Origin'}
                destLabel={destination?.label ?? 'Destination'}
                response={response}
                routing={routing}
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
                onTryDaytime={handleTryDaytime}
              />
            )}

            {view === 'itinerary' && selectedRoute && (
              <ItineraryPanel
                originLabel={origin?.label ?? 'Origin'}
                destLabel={destination?.label ?? 'Destination'}
                departureTimeSec={response?.departure_time_used ?? timeInputToSeconds(departureTime)}
                route={selectedRoute}
                highlightedLeg={highlightedLeg}
                onHighlightLeg={setHighlightedLeg}
                onBack={() => {
                  setHighlightedLeg(null);
                  setView('results');
                }}
                onEditTrip={() => {
                  setHighlightedLeg(null);
                  setView('search');
                }}
              />
            )}
          </div>

          {/* Desktop left-aligned clean two-line About footer (no memory stats) */}
          {!isMobile && (
            <div className="sidebar-footer">
              <button
                type="button"
                className="sidebar-about-btn"
                onClick={() => setAboutOpen(true)}
              >
                <span className="sidebar-about-title">About this demo</span>
                <span className="sidebar-about-sub">Static timetable · Not live</span>
              </button>
            </div>
          )}
        </aside>
      )}

      {isEmbed && !isMobile && sidebarCollapsed && (
        <span className="sr-only">Marg Lite embed mode</span>
      )}

      <AboutModal
        open={aboutOpen}
        stats={stats}
        headwayMin={headwayMin}
        onClose={() => setAboutOpen(false)}
      />
    </div>
  );
}
