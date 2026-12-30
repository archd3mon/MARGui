import { useEffect, useRef, useState } from 'react';
import L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import type { Point, RouteOption, SelectedPlace } from '../types';
import { IconPin } from './Icons';

interface MapViewProps {
  origin: SelectedPlace | null;
  destination: SelectedPlace | null;
  route: RouteOption | null;
  highlightedLeg: number | null;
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

export function MapView({
  origin,
  destination,
  route,
  highlightedLeg,
  onDropPin,
}: MapViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const mapRef = useRef<L.Map | null>(null);
  const routeLayerRef = useRef<L.LayerGroup | null>(null);
  const markersLayerRef = useRef<L.LayerGroup | null>(null);
  const [draftPin, setDraftPin] = useState<Point | null>(null);

  useEffect(() => {
    if (!containerRef.current || mapRef.current) return;

    const map = L.map(containerRef.current, {
      center: PUNE_CENTER,
      zoom: 12,
      zoomControl: false,
    });

    L.tileLayer('https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png', {
      maxZoom: 19,
      attribution:
        '&copy; <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">OpenStreetMap</a> contributors',
    }).addTo(map);

    L.control.zoom({ position: 'topright' }).addTo(map);

    routeLayerRef.current = L.layerGroup().addTo(map);
    markersLayerRef.current = L.layerGroup().addTo(map);

    // Subtle Pune Metro Purple & Aqua line overlay (local static JSON)
    fetch('./data/metro_overlay.json')
      .then((r) => (r.ok ? r.json() : null))
      .then((data: MetroOverlay | null) => {
        if (!data || !mapRef.current) return;
        const overlay = L.layerGroup();
        const colors: Record<string, string> = {
          Purple: '#9B59B6',
          Aqua: '#1ABC9C',
          Pink: '#E91E63',
        };
        for (const [lineName, stations] of Object.entries(data) as [string, OverlayStation[]][]) {
          const coords = stations.map((s) => [s.lat, s.lon] as [number, number]);
          L.polyline(coords, {
            color: colors[lineName] ?? '#8E8E93',
            weight: 3,
            opacity: 0.45,
          }).addTo(overlay);
          for (const st of stations) {
            const isOpen = st.operational !== false;
            L.circleMarker([st.lat, st.lon], {
              radius: isOpen ? 3.5 : 3.5,
              fillColor: isOpen ? (colors[lineName] ?? '#8E8E93') : '#FFFFFF',
              fillOpacity: isOpen ? 0.8 : 0.9,
              color: isOpen ? '#FFFFFF' : (colors[lineName] ?? '#8E8E93'),
              weight: isOpen ? 1 : 2,
            })
              .bindTooltip(
                isOpen
                  ? `${st.name} (${lineName})`
                  : `${st.name} (${lineName} · opening early 2027)`,
                { direction: 'top' }
              )
              .addTo(overlay);
          }
        }
        overlay.addTo(map);
      })
      .catch(() => {
        // Overlay is optional; map remains usable offline.
      });

    // Long-press (touch/mouse) or right-click to drop a pin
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
      el.removeEventListener('pointerdown', onPointerDown);
      el.removeEventListener('pointermove', onPointerMove);
      el.removeEventListener('pointerup', clearPress);
      el.removeEventListener('pointercancel', clearPress);
      map.remove();
      mapRef.current = null;
    };
  }, []);

  // Update markers
  useEffect(() => {
    const group = markersLayerRef.current;
    if (!group) return;
    group.clearLayers();

    if (origin) {
      L.marker([origin.lat, origin.lng], {
        icon: L.divIcon({ className: '', html: '<div class="marg-pin origin"></div>', iconSize: [20, 20] }),
      })
        .bindTooltip(`From: ${origin.label}`)
        .addTo(group);
    }
    if (destination) {
      L.marker([destination.lat, destination.lng], {
        icon: L.divIcon({ className: '', html: '<div class="marg-pin dest"></div>', iconSize: [20, 20] }),
      })
        .bindTooltip(`To: ${destination.label}`)
        .addTo(group);
    }
    if (draftPin) {
      L.marker([draftPin.lat, draftPin.lng], {
        icon: L.divIcon({ className: '', html: '<div class="marg-pin draft"></div>', iconSize: [20, 20] }),
      }).addTo(group);
    }
  }, [origin, destination, draftPin]);

  // Draw active route polylines & fit bounds
  useEffect(() => {
    const map = mapRef.current;
    const group = routeLayerRef.current;
    if (!map || !group) return;
    group.clearLayers();

    if (!route) return;
    const allPts: [number, number][] = [];

    route.legs.forEach((leg, idx) => {
      const pts: [number, number][] =
        leg.path.length >= 2
          ? leg.path
          : [
              [leg.from_node.lat, leg.from_node.lon],
              [leg.to_node.lat, leg.to_node.lon],
            ];
      allPts.push(...pts);

      const isActive = highlightedLeg === null || highlightedLeg === idx;
      const color =
        leg.mode === 'metro'
          ? leg.line.toLowerCase().includes('aqua')
            ? '#1ABC9C'
            : leg.line.toLowerCase().includes('pink')
              ? '#E91E63'
              : '#AF52DE'
          : leg.mode === 'bus'
            ? '#007AFF'
            : '#8E8E93';
      const weight =
        highlightedLeg === idx ? 8 : leg.mode === 'metro' ? 6 : leg.mode === 'bus' ? 5 : 4;
      L.polyline(pts, {
        color,
        weight,
        dashArray: leg.mode === 'walk' ? '6, 9' : undefined,
        opacity: isActive ? 0.92 : 0.25,
        lineJoin: 'round',
        lineCap: 'round',
      }).addTo(group);
    });

    if (allPts.length >= 2 && highlightedLeg === null) {
      const mobile = window.innerWidth < 768;
      map.fitBounds(L.latLngBounds(allPts), {
        paddingTopLeft: [36, mobile ? 52 : 48],
        paddingBottomRight: [36, mobile ? Math.round(window.innerHeight * 0.50) : 48],
        maxZoom: 15,
      });
    }
  }, [route, highlightedLeg]);

  return (
    <div className="map-container">
      <div ref={containerRef} className="leaflet-map" />
      {draftPin && (
        <div className="pin-popover" role="dialog" aria-label="Dropped pin actions">
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 13, fontWeight: 600 }}>
            <IconPin />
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
