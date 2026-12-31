import { useCallback, useEffect, useRef, useState } from 'react';
import L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import type { Point, RouteOption, SelectedPlace } from '../types';
import { lineDisplayColor } from '../utils/format';
import {
  IconClose,
  IconLayers,
  IconLocate,
  IconMinus,
  IconPin,
  IconPlus,
  IconWifiOff,
} from './Icons';

interface MapViewProps {
  origin: SelectedPlace | null;
  destination: SelectedPlace | null;
  route: RouteOption | null;
  highlightedLeg: number | null;
  sheetSnap: number;
  isMobile: boolean;
  sidebarOpen: boolean;
  isOffline: boolean;
  onDropPin: (kind: 'origin' | 'dest', point: Point) => void;
}

const PUNE_CENTER: [number, number] = [18.5204, 73.8567];
const LONG_PRESS_MS = 520;

interface OverlayStation {
  name: string;
  lat: number;
  lon: number;
  operational?: boolean;
}

interface MetroOverlay {
  Purple: OverlayStation[];
  Aqua: OverlayStation[];
  Pink?: OverlayStation[];
}

const LINE_COLORS: Record<string, string> = {
  Purple: '#AF52DE',
  Aqua: '#1ABC9C',
  Pink: '#E91E63',
};

const DARK_LINE_COLORS: Record<string, string> = {
  Purple: '#BF5AF2',
  Aqua: '#1ABC9C',
  Pink: '#E91E63',
};

// Crisp inlined white SVG glyphs for circular map badges (consistent 2px stroke)
const GLYPH_METRO =
  '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="3" width="14" height="15" rx="4"/><path d="M5 11h14M9 18l-2 3M15 18l2 3"/></svg>';
const GLYPH_BUS =
  '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="3" width="16" height="15" rx="3"/><path d="M4 11h16M8 18v3M16 18v3"/></svg>';
const GLYPH_ORIGIN =
  '<svg width="12" height="12" viewBox="0 0 24 24" fill="#FFFFFF" stroke="none"><path d="M8 5.5v13l11-6.5Z"/></svg>';
const GLYPH_DEST =
  '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 21V4h11l-2 4.5 2 4.5H5"/></svg>';
const GLYPH_TRANSFER =
  '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M7 16V4m0 0-3 3m3-3 3 3M17 8v12m0 0 3-3m-3 3-3-3"/></svg>';

function makeBadgeIcon(bg: string, svg: string, size: number, cls = ''): L.DivIcon {
  return L.divIcon({
    className: '',
    html: `<div class="map-badge ${cls}" style="width:${size}px;height:${size}px;background:${bg}">${svg}</div>`,
    iconSize: [size, size],
    iconAnchor: [size / 2, size / 2],
  });
}

export function MapView({
  origin,
  destination,
  route,
  highlightedLeg,
  sheetSnap,
  isMobile,
  sidebarOpen,
  isOffline,
  onDropPin,
}: MapViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const mapRef = useRef<L.Map | null>(null);
  const overlayLayerRef = useRef<L.LayerGroup | null>(null);
  const routeLayerRef = useRef<L.LayerGroup | null>(null);
  const markersLayerRef = useRef<L.LayerGroup | null>(null);
  const overlayDataRef = useRef<MetroOverlay | null>(null);
  const routeBoundsRef = useRef<L.LatLngBounds | null>(null);
  const tileErrCountRef = useRef(0);

  const [draftPin, setDraftPin] = useState<Point | null>(null);
  const [legendOpen, setLegendOpen] = useState(false);
  const [tilesMissing, setTilesMissing] = useState(false);
  const [locateNote, setLocateNote] = useState<string | null>(null);
  const [zoomLevel, setZoomLevel] = useState(12);
  const [isDark, setIsDark] = useState(
    () =>
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches
  );

  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => setIsDark(e.matches);
    setIsDark(mq.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  // Draw metro overlay: quiet dots below zoom 13, circular white-glyph badges at zoom >= 13
  const renderOverlay = useCallback(
    (zoom: number, hasRoute: boolean, dark: boolean) => {
      const group = overlayLayerRef.current;
      const data = overlayDataRef.current;
      if (!group || !data) return;
      group.clearLayers();

      const palette = dark ? DARK_LINE_COLORS : LINE_COLORS;
      const lineOpacity = hasRoute ? 0.16 : 0.56;
      const lineWeight = hasRoute ? 2 : zoom >= 13 ? 3 : 2.5;
      const strokeColor = dark ? '#1E272B' : '#FFFFFF';
      const showBadges = zoom >= 13 && !hasRoute;

      for (const [lineName, stations] of Object.entries(data) as [string, OverlayStation[]][]) {
        const lineColor = palette[lineName] ?? '#8E8E93';
        const coords = stations.map((s) => [s.lat, s.lon] as [number, number]);
        L.polyline(coords, {
          color: lineColor,
          weight: lineWeight,
          opacity: lineOpacity,
          interactive: false,
        }).addTo(group);

        for (const st of stations) {
          const isOpen = st.operational !== false;
          if (!isOpen) {
            L.circleMarker([st.lat, st.lon], {
              radius: zoom >= 13 ? 6 : 3.4,
              fillColor: dark ? '#1E272B' : '#FFFFFF',
              fillOpacity: hasRoute ? 0.15 : 0.85,
              color: lineColor,
              opacity: hasRoute ? 0.25 : 0.95,
              weight: 2,
              dashArray: '2, 2',
            })
              .bindTooltip(`${st.name} (${lineName} Line · not yet open)`, { direction: 'top' })
              .addTo(group);
          } else if (showBadges) {
            L.marker([st.lat, st.lon], {
              icon: makeBadgeIcon(lineColor, GLYPH_METRO, 20, 'is-station'),
            })
              .bindTooltip(`${st.name} (${lineName} Line)`, { direction: 'top' })
              .addTo(group);
          } else {
            L.circleMarker([st.lat, st.lon], {
              radius: hasRoute ? 2.2 : zoom <= 11 ? 2.2 : 2.8,
              fillColor: lineColor,
              fillOpacity: hasRoute ? 0.20 : 0.82,
              color: strokeColor,
              opacity: hasRoute ? 0.24 : 0.90,
              weight: 1,
            })
              .bindTooltip(`${st.name} (${lineName} Line)`, { direction: 'top' })
              .addTo(group);
          }
        }
      }
    },
    []
  );

  const fitRouteBounds = useCallback(
    (bounds: L.LatLngBounds, snap: number, mobile: boolean, deskSidebarOpen: boolean) => {
      const map = mapRef.current;
      if (!map) return;
      const vh = map.getContainer().clientHeight || window.innerHeight || 700;
      const sheetPx = mobile ? Math.round(vh * Math.min(snap, 0.72)) : 0;
      const leftPad = mobile ? 36 : deskSidebarOpen ? 396 : 56;
      const rightPad = mobile ? 68 : 80;
      map.fitBounds(bounds, {
        paddingTopLeft: [leftPad, mobile ? 68 : 48],
        paddingBottomRight: [rightPad, mobile ? sheetPx + 28 : 56],
        maxZoom: 16,
        animate: !window.matchMedia('(prefers-reduced-motion: reduce)').matches,
      });
    },
    []
  );

  useEffect(() => {
    if (!containerRef.current || mapRef.current) return;

    const map = L.map(containerRef.current, {
      center: PUNE_CENTER,
      zoom: 12,
      zoomControl: false,
      attributionControl: true,
    });

    const tileLayer = L.tileLayer('https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png', {
      maxZoom: 19,
      attribution:
        '&copy; <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">OpenStreetMap</a>',
    }).addTo(map);

    tileLayer.on('tileerror', () => {
      tileErrCountRef.current += 1;
      if (tileErrCountRef.current >= 3) setTilesMissing(true);
    });
    tileLayer.on('tileload', () => {
      tileErrCountRef.current = 0;
      setTilesMissing(false);
    });

    overlayLayerRef.current = L.layerGroup().addTo(map);
    routeLayerRef.current = L.layerGroup().addTo(map);
    markersLayerRef.current = L.layerGroup().addTo(map);

    map.on('zoomend', () => setZoomLevel(map.getZoom()));

    const ro = new ResizeObserver(() => map.invalidateSize({ pan: false }));
    ro.observe(containerRef.current);

    fetch('./data/metro_overlay.json')
      .then((r) => (r.ok ? r.json() : null))
      .then((data: MetroOverlay | null) => {
        if (!data || !mapRef.current) return;
        overlayDataRef.current = data;
        renderOverlay(
          map.getZoom(),
          false,
          window.matchMedia('(prefers-color-scheme: dark)').matches
        );
      })
      .catch(() => {
        // Optional overlay; routing continues offline.
      });

    let pressTimer: number | null = null;
    let pressMoved = false;
    const clearPress = () => {
      if (pressTimer !== null) {
        window.clearTimeout(pressTimer);
        pressTimer = null;
      }
    };

    map.on('contextmenu', (e: L.LeafletMouseEvent) => {
      setDraftPin({ lat: e.latlng.lat, lng: e.latlng.lng });
    });

    const el = map.getContainer();
    const onPointerDown = (ev: PointerEvent) => {
      if (ev.button !== 0) return;
      pressMoved = false;
      clearPress();
      const rect = el.getBoundingClientRect();
      const pt = L.point(ev.clientX - rect.left, ev.clientY - rect.top);
      pressTimer = window.setTimeout(() => {
        if (!pressMoved) {
          const ll = map.containerPointToLatLng(pt);
          setDraftPin({ lat: ll.lat, lng: ll.lng });
        }
      }, LONG_PRESS_MS);
    };
    const onPointerMove = () => {
      pressMoved = true;
      clearPress();
    };
    el.addEventListener('pointerdown', onPointerDown);
    el.addEventListener('pointermove', onPointerMove);
    el.addEventListener('pointerup', clearPress);
    el.addEventListener('pointercancel', clearPress);

    mapRef.current = map;

    return () => {
      clearPress();
      ro.disconnect();
      el.removeEventListener('pointerdown', onPointerDown);
      el.removeEventListener('pointermove', onPointerMove);
      el.removeEventListener('pointerup', clearPress);
      el.removeEventListener('pointercancel', clearPress);
      map.remove();
      mapRef.current = null;
    };
  }, [renderOverlay]);

  useEffect(() => {
    if (!isOffline) tileErrCountRef.current = 0;
  }, [isOffline]);

  useEffect(() => {
    renderOverlay(zoomLevel, Boolean(route), isDark);
  }, [zoomLevel, route, isDark, renderOverlay]);

  // Refit active route when sidebar opens/collapses or sheet snaps
  useEffect(() => {
    if (routeBoundsRef.current && highlightedLeg === null) {
      fitRouteBounds(routeBoundsRef.current, sheetSnap, isMobile, sidebarOpen);
    }
  }, [sidebarOpen, sheetSnap, isMobile, highlightedLeg, fitRouteBounds]);

  // Circular badge markers with white glyphs for origin, destination, and draft pins
  useEffect(() => {
    const group = markersLayerRef.current;
    if (!group) return;
    group.clearLayers();

    if (origin) {
      L.marker([origin.lat, origin.lng], {
        icon: makeBadgeIcon('#34C759', GLYPH_ORIGIN, 22, 'is-endpoint'),
        zIndexOffset: 600,
      })
        .bindTooltip(`From: ${origin.label}`, { direction: 'top' })
        .addTo(group);
    }
    if (destination) {
      L.marker([destination.lat, destination.lng], {
        icon: makeBadgeIcon('#D9261C', GLYPH_DEST, 22, 'is-endpoint'),
        zIndexOffset: 600,
      })
        .bindTooltip(`To: ${destination.label}`, { direction: 'top' })
        .addTo(group);
    }
    if (draftPin) {
      L.marker([draftPin.lat, draftPin.lng], {
        icon: makeBadgeIcon('#FF9500', '', 22, 'is-draft'),
        zIndexOffset: 700,
      }).addTo(group);
    }
  }, [origin, destination, draftPin]);

  // Draw transit legs first, then crisp dotted/dashed walk legs ON TOP so they are always visible
  useEffect(() => {
    const map = mapRef.current;
    const group = routeLayerRef.current;
    if (!map || !group) return;
    group.clearLayers();

    if (!route) {
      routeBoundsRef.current = null;
      return;
    }

    const allPts: [number, number][] = [];
    const casingColor = isDark ? 'rgba(16, 22, 25, 0.92)' : 'rgba(255, 255, 255, 0.94)';
    const walkColor = isDark ? '#F4F6F7' : '#2C2C30';
    const walkCasing = isDark ? 'rgba(16, 22, 25, 0.96)' : 'rgba(255, 255, 255, 0.98)';

    const transitLegs: { leg: RouteOption['legs'][number]; idx: number }[] = [];
    const walkLegs: { leg: RouteOption['legs'][number]; idx: number }[] = [];

    route.legs.forEach((leg, idx) => {
      if (leg.mode === 'walk') walkLegs.push({ leg, idx });
      else transitLegs.push({ leg, idx });
    });

    const stopsSeen: {
      lat: number;
      lon: number;
      label: string;
      color: string;
      mode: 'bus' | 'metro';
      isTransfer: boolean;
    }[] = [];

    for (const { leg, idx } of transitLegs) {
      const pts: [number, number][] =
        leg.path.length >= 2
          ? leg.path
          : [
              [leg.from_node.lat, leg.from_node.lon],
              [leg.to_node.lat, leg.to_node.lon],
            ];
      allPts.push(...pts);

      const isActive = highlightedLeg === null || highlightedLeg === idx;
      let color = lineDisplayColor(leg.mode, leg.line);
      if (isDark) {
        if (leg.mode === 'metro' && !leg.line.toLowerCase().includes('aqua') && !leg.line.toLowerCase().includes('pink')) {
          color = '#BF5AF2';
        } else if (leg.mode === 'bus') {
          color = '#0A84FF';
        }
      }
      const weight = highlightedLeg === idx ? 7.5 : leg.mode === 'metro' ? 5.5 : 5;

      if (isActive) {
        L.polyline(pts, {
          color: casingColor,
          weight: weight + 4,
          opacity: 0.96,
          lineJoin: 'round',
          lineCap: 'round',
          interactive: false,
        }).addTo(group);
      }

      L.polyline(pts, {
        color,
        weight,
        opacity: isActive ? 0.98 : 0.22,
        lineJoin: 'round',
        lineCap: 'round',
      })
        .bindTooltip(
          `${leg.mode === 'metro' ? leg.line : `Bus ${leg.line}`}: ${leg.from_node.name} → ${leg.to_node.name}`,
          { sticky: true }
        )
        .addTo(group);

      const modeName = leg.mode === 'metro' ? leg.line : `Bus ${leg.line}`;
      const prev = stopsSeen[stopsSeen.length - 1];
      const isTransfer =
        prev !== undefined &&
        Math.abs(prev.lat - leg.from_node.lat) < 0.002 &&
        Math.abs(prev.lon - leg.from_node.lon) < 0.002;
      if (isTransfer && prev) {
        prev.isTransfer = true;
        prev.label = `Transfer at ${leg.from_node.name} (${modeName})`;
      } else {
        stopsSeen.push({
          lat: leg.from_node.lat,
          lon: leg.from_node.lon,
          label: `Board ${modeName}: ${leg.from_node.name}`,
          color,
          mode: leg.mode === 'metro' ? 'metro' : 'bus',
          isTransfer: false,
        });
      }
      stopsSeen.push({
        lat: leg.to_node.lat,
        lon: leg.to_node.lon,
        label: `Alight ${modeName}: ${leg.to_node.name}`,
        color,
        mode: leg.mode === 'metro' ? 'metro' : 'bus',
        isTransfer: false,
      });
    }

    // Crisp dotted/dashed walk paths layered ON TOP of transit casing so dashes never hide
    for (const { leg, idx } of walkLegs) {
      const pts: [number, number][] =
        leg.path.length >= 2
          ? leg.path
          : [
              [leg.from_node.lat, leg.from_node.lon],
              [leg.to_node.lat, leg.to_node.lon],
            ];
      allPts.push(...pts);

      const isActive = highlightedLeg === null || highlightedLeg === idx;
      if (isActive) {
        L.polyline(pts, {
          color: walkCasing,
          weight: 8,
          opacity: 0.96,
          dashArray: '1, 10',
          lineCap: 'round',
          lineJoin: 'round',
          interactive: false,
        }).addTo(group);
      }

      L.polyline(pts, {
        color: walkColor,
        weight: highlightedLeg === idx ? 5.5 : 4.5,
        opacity: isActive ? 0.98 : 0.28,
        dashArray: '1, 10',
        lineCap: 'round',
        lineJoin: 'round',
      })
        .bindTooltip(`Walk (${Math.round(leg.length_m)} m)`, { sticky: true })
        .addTo(group);
    }

    // Boarding / alighting / transfer circular badges with white glyphs
    for (const st of stopsSeen) {
      const icon = st.isTransfer
        ? makeBadgeIcon('#3A454B', GLYPH_TRANSFER, 25, 'is-transfer')
        : makeBadgeIcon(
            st.color,
            st.mode === 'metro' ? GLYPH_METRO : GLYPH_BUS,
            22,
            'is-stop'
          );
      L.marker([st.lat, st.lon], { icon, zIndexOffset: 500 })
        .bindTooltip(st.label, { direction: 'top' })
        .addTo(group);
    }

    // Smoothly zoom to highlighted leg when user explicitly clicks a leg (great for inspecting walk legs)
    if (allPts.length >= 2) {
      const bounds = L.latLngBounds(allPts);
      routeBoundsRef.current = bounds;
      if (highlightedLeg !== null) {
        const leg = route.legs[highlightedLeg];
        if (leg) {
          const lPts: [number, number][] =
            leg.path.length >= 2
              ? leg.path
              : [
                  [leg.from_node.lat, leg.from_node.lon],
                  [leg.to_node.lat, leg.to_node.lon],
                ];
          fitRouteBounds(L.latLngBounds(lPts), sheetSnap, isMobile, sidebarOpen);
        }
      } else {
        fitRouteBounds(bounds, sheetSnap, isMobile, sidebarOpen);
      }
    }
  }, [route, highlightedLeg, isDark, fitRouteBounds, sheetSnap, isMobile, sidebarOpen]);

  const handleLocate = () => {
    setLocateNote(null);
    if (route && routeBoundsRef.current) {
      fitRouteBounds(routeBoundsRef.current, sheetSnap, isMobile, sidebarOpen);
      return;
    }
    if (!navigator.geolocation) {
      setLocateNote('Location unavailable in this browser');
      window.setTimeout(() => setLocateNote(null), 2600);
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        mapRef.current?.setView([pos.coords.latitude, pos.coords.longitude], 15, {
          animate: !window.matchMedia('(prefers-reduced-motion: reduce)').matches,
        });
      },
      () => {
        setLocateNote('Location permission denied');
        window.setTimeout(() => setLocateNote(null), 2600);
      },
      { timeout: 6000 }
    );
  };

  const showTileNotice = isOffline || tilesMissing;

  return (
    <div className="map-container">
      <div ref={containerRef} className="leaflet-map" />

      {showTileNotice && (
        <div className="map-offline-pill" role="status">
          <IconWifiOff size={14} />
          <span>Offline — cached routing still works</span>
        </div>
      )}

      {locateNote && (
        <div className="map-toast" role="status">
          {locateNote}
        </div>
      )}

      {/* Pill 1 (top-right): Layers + Locate */}
      <div className="map-pill map-pill-top" role="group" aria-label="Map layers and location">
        <button
          type="button"
          className={`map-pill-btn ${legendOpen ? 'active' : ''}`}
          aria-expanded={legendOpen}
          aria-controls="map-legend-panel"
          aria-label="Toggle map legend"
          title="Legend"
          onClick={() => setLegendOpen((o) => !o)}
        >
          <IconLayers size={18} />
        </button>
        <span className="map-pill-divider" aria-hidden="true" />
        <button
          type="button"
          className="map-pill-btn"
          aria-label={route ? 'Fit selected route on map' : 'Center on my location'}
          title={route ? 'Fit route' : 'Locate me'}
          onClick={handleLocate}
        >
          <IconLocate size={17} />
        </button>
      </div>

      {/* Pill 2 (bottom-right): Zoom In + Zoom Out */}
      <div className="map-pill map-pill-bottom" role="group" aria-label="Map zoom">
        <button
          type="button"
          className="map-pill-btn"
          aria-label="Zoom in"
          title="Zoom in"
          onClick={() => mapRef.current?.zoomIn()}
        >
          <IconPlus size={18} />
        </button>
        <span className="map-pill-divider" aria-hidden="true" />
        <button
          type="button"
          className="map-pill-btn"
          aria-label="Zoom out"
          title="Zoom out"
          onClick={() => mapRef.current?.zoomOut()}
        >
          <IconMinus size={18} />
        </button>
      </div>

      {legendOpen && (
        <div
          id="map-legend-panel"
          className="map-legend"
          role="region"
          aria-label="Transit map legend"
        >
          <div className="map-legend-head">
            <span>Legend</span>
            <button
              type="button"
              className="map-legend-close"
              aria-label="Close legend"
              onClick={() => setLegendOpen(false)}
            >
              <IconClose size={16} />
            </button>
          </div>
          <ul className="map-legend-list">
            <li>
              <span className="lg-swatch lg-purple" aria-hidden="true" />
              <span>Purple Line (Line 1)</span>
            </li>
            <li>
              <span className="lg-swatch lg-aqua" aria-hidden="true" />
              <span>Aqua Line (Line 2)</span>
            </li>
            <li>
              <span className="lg-swatch lg-pink" aria-hidden="true" />
              <span>Pink Line (Line 3)</span>
            </li>
            <li>
              <span className="lg-ring-closed" aria-hidden="true" />
              <span>Not yet open station</span>
            </li>
            <li>
              <span className="lg-swatch lg-bus" aria-hidden="true" />
              <span>PMPML bus leg</span>
            </li>
            <li>
              <span className="lg-dots-walk" aria-hidden="true" />
              <span>Walk leg</span>
            </li>
          </ul>
        </div>
      )}

      {draftPin && (
        <div className="pin-popover" role="dialog" aria-label="Dropped pin actions">
          <div className="pin-popover-coords">
            <IconPin size={15} />
            <span>
              {draftPin.lat.toFixed(4)}, {draftPin.lng.toFixed(4)}
            </span>
          </div>
          <div className="pin-popover-actions">
            <button
              type="button"
              className="pin-btn origin"
              onClick={() => {
                onDropPin('origin', draftPin);
                setDraftPin(null);
              }}
            >
              Set Origin
            </button>
            <button
              type="button"
              className="pin-btn dest"
              onClick={() => {
                onDropPin('dest', draftPin);
                setDraftPin(null);
              }}
            >
              Set Dest
            </button>
            <button
              type="button"
              className="pin-btn cancel"
              onClick={() => setDraftPin(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
