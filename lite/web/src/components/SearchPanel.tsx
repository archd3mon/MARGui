import { useEffect, useState } from 'react';
import type { ModePreferences, Place, SelectedPlace } from '../types';
import { formatCalendarDate } from '../utils/format';
import { IconChevron, IconClose, IconSwap } from './Icons';

export interface ExampleTrip {
  title: string;
  subtitle: string;
  tag: string;
  origin: SelectedPlace;
  destination: SelectedPlace;
  departureTime: string;
}

export const EXAMPLE_TRIPS: ExampleTrip[] = [
  {
    title: 'Shivaji Nagar → Swargate',
    subtitle: 'Purple Line metro corridor vs bus',
    tag: 'Metro',
    origin: { label: 'Shivaji Nagar Metro', lat: 18.5325, lng: 73.8495 },
    destination: { label: 'Swargate', lat: 18.5015, lng: 73.8565 },
    departureTime: '09:15:00',
  },
  {
    title: 'Vanaz → Pune Railway Station',
    subtitle: 'Aqua Line east–west commute',
    tag: 'Aqua Line',
    origin: { label: 'Vanaz', lat: 18.5133, lng: 73.8050 },
    destination: { label: 'Pune Railway Station', lat: 18.5290, lng: 73.8755 },
    departureTime: '08:45:00',
  },
  {
    title: 'Hinjawadi Phase 1 → Civil Court',
    subtitle: 'New Pink Line (Line 3) east–west corridor',
    tag: 'Pink Line',
    origin: { label: 'Hinjawadi Phase 1', lat: 18.590967, lng: 73.746300 },
    destination: { label: 'Civil Court', lat: 18.528000, lng: 73.855500 },
    departureTime: '09:30:00',
  },
];

interface SearchPanelProps {
  coreReady: boolean;
  searchReady: boolean;
  origin: SelectedPlace | null;
  destination: SelectedPlace | null;
  originText: string;
  destText: string;
  departureTime: string;
  prefs: ModePreferences;
  calendarStart: string;
  calendarEnd: string;
  routing: boolean;
  onOriginText: (v: string) => void;
  onDestText: (v: string) => void;
  onSelectOrigin: (p: SelectedPlace | null) => void;
  onSelectDest: (p: SelectedPlace | null) => void;
  onSwap: () => void;
  onTimeChange: (v: string) => void;
  onPrefsChange: (p: ModePreferences) => void;
  onSearchPlaces: (q: string) => Promise<Place[]>;
  onRoute: () => void;
  onRunExample: (ex: ExampleTrip) => void;
}

export function SearchPanel({
  coreReady,
  searchReady,
  origin,
  destination,
  originText,
  destText,
  departureTime,
  prefs,
  calendarStart,
  calendarEnd,
  routing,
  onOriginText,
  onDestText,
  onSelectOrigin,
  onSelectDest,
  onSwap,
  onTimeChange,
  onPrefsChange,
  onSearchPlaces,
  onRoute,
  onRunExample,
}: SearchPanelProps) {
  const [activeField, setActiveField] = useState<'origin' | 'dest' | null>(null);
  const [suggestions, setSuggestions] = useState<Place[]>([]);
  const [prefsOpen, setPrefsOpen] = useState(false);

  const query = activeField === 'origin' ? originText : activeField === 'dest' ? destText : '';

  useEffect(() => {
    if (!activeField || !searchReady || query.trim().length < 2) {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    const t = window.setTimeout(() => {
      onSearchPlaces(query)
        .then((places) => {
          if (!cancelled) setSuggestions(places);
        })
        .catch(() => {
          if (!cancelled) setSuggestions([]);
        });
    }, 90);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [activeField, query, searchReady, onSearchPlaces]);

  const headwayMin = Math.round((prefs.metro_headway_sec ?? 420) / 60);

  return (
    <>
      <div className="card od-group">
        <div className="od-row">
          <span className="od-dot origin" />
          <input
            className="od-input"
            type="text"
            placeholder={searchReady ? 'Origin stop or place' : 'Loading search index…'}
            value={originText}
            aria-label="Origin"
            onFocus={() => setActiveField('origin')}
            onBlur={() => window.setTimeout(() => setActiveField(null), 160)}
            onChange={(e) => {
              onOriginText(e.target.value);
              onSelectOrigin(null);
            }}
          />
          {originText && (
            <button
              type="button"
              className="clear-btn"
              aria-label="Clear origin"
              onClick={() => {
                onOriginText('');
                onSelectOrigin(null);
              }}
            >
              <IconClose />
            </button>
          )}
        </div>
        <div className="od-row">
          <span className="od-dot dest" />
          <input
            className="od-input"
            type="text"
            placeholder={searchReady ? 'Destination stop or place' : 'Loading search index…'}
            value={destText}
            aria-label="Destination"
            onFocus={() => setActiveField('dest')}
            onBlur={() => window.setTimeout(() => setActiveField(null), 160)}
            onChange={(e) => {
              onDestText(e.target.value);
              onSelectDest(null);
            }}
          />
          {destText && (
            <button
              type="button"
              className="clear-btn"
              aria-label="Clear destination"
              onClick={() => {
                onDestText('');
                onSelectDest(null);
              }}
            >
              <IconClose />
            </button>
          )}
        </div>
        <button
          type="button"
          className="swap-btn"
          aria-label="Swap origin and destination"
          onClick={onSwap}
        >
          <IconSwap />
        </button>

        {activeField && suggestions.length > 0 && (
          <div className="suggestions" role="listbox" aria-label="Local place suggestions">
            {suggestions.map((p, i) => (
              <button
                key={`${p.name}-${p.lat}-${i}`}
                type="button"
                className="suggestion-item"
                role="option"
                onMouseDown={(e) => {
                  e.preventDefault();
                  const sel: SelectedPlace = { label: p.name, lat: p.lat, lng: p.lon };
                  if (activeField === 'origin') {
                    onSelectOrigin(sel);
                    onOriginText(p.name);
                  } else {
                    onSelectDest(sel);
                    onDestText(p.name);
                  }
                  setActiveField(null);
                  setSuggestions([]);
                }}
              >
                <span className="suggestion-name">{p.name}</span>
                <span className="suggestion-sub">{p.display_name}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="controls-row">
        <label className="time-field">
          <span>Depart</span>
          <input
            type="time"
            step={1}
            value={departureTime}
            onChange={(e) => onTimeChange(e.target.value || '09:00:00')}
          />
        </label>
        <button
          type="button"
          className="pref-toggle-btn"
          aria-expanded={prefsOpen}
          onClick={() => setPrefsOpen((o) => !o)}
        >
          Options <IconChevron open={prefsOpen} />
        </button>
      </div>

      {prefsOpen && (
        <div className="card prefs-panel">
          <div className="chip-group">
            <button
              type="button"
              className={`pref-chip ${prefs.prefer_metro ? 'active' : ''}`}
              onClick={() =>
                onPrefsChange({
                  ...prefs,
                  prefer_metro: !prefs.prefer_metro,
                  prefer_bus: false,
                  exclude_metro: false,
                })
              }
            >
              Prefer metro
            </button>
            <button
              type="button"
              className={`pref-chip ${prefs.prefer_bus ? 'active' : ''}`}
              onClick={() =>
                onPrefsChange({
                  ...prefs,
                  prefer_bus: !prefs.prefer_bus,
                  prefer_metro: false,
                })
              }
            >
              Prefer bus
            </button>
            <button
              type="button"
              className={`pref-chip ${prefs.avoid_walking ? 'active' : ''}`}
              onClick={() =>
                onPrefsChange({ ...prefs, avoid_walking: !prefs.avoid_walking })
              }
            >
              Avoid walking
            </button>
            <button
              type="button"
              className={`pref-chip ${prefs.exclude_metro ? 'active' : ''}`}
              onClick={() =>
                onPrefsChange({
                  ...prefs,
                  exclude_metro: !prefs.exclude_metro,
                  prefer_metro: false,
                })
              }
            >
              Bus only
            </button>
          </div>

          <label className="switch-row">
            <span>
              Rush-hour bus slowdown (off by default)
              <small>Applies 1.35× bus time during 08–11 &amp; 17–20 IST</small>
            </span>
            <input
              type="checkbox"
              checked={Boolean(prefs.rush_hour_slowdown)}
              onChange={(e) =>
                onPrefsChange({ ...prefs, rush_hour_slowdown: e.target.checked })
              }
            />
          </label>

          <label className="headway-row">
            <span>
              Assumed metro headway: <strong>every {headwayMin} min</strong>{' '}
              <span style={{ color: 'var(--color-label2)' }}>(assumption, not live)</span>
            </span>
            <input
              type="range"
              min={3}
              max={15}
              step={1}
              value={headwayMin}
              onChange={(e) =>
                onPrefsChange({
                  ...prefs,
                  metro_headway_sec: Number(e.target.value) * 60,
                })
              }
            />
          </label>
        </div>
      )}

      <button
        type="button"
        className="primary-btn"
        disabled={!coreReady || !origin || !destination || routing}
        onClick={onRoute}
      >
        {routing ? 'Finding routes…' : !coreReady ? 'Loading engine…' : 'Find routes'}
      </button>

      <div className="section-label">Try an example trip</div>
      <div className="examples-list">
        {EXAMPLE_TRIPS.map((ex) => (
          <button
            key={ex.title}
            type="button"
            className="example-btn"
            disabled={!coreReady || routing}
            onClick={() => onRunExample(ex)}
          >
            <div>
              <div className="example-title">{ex.title}</div>
              <div className="example-sub">{ex.subtitle}</div>
            </div>
            <span className="example-tag">{ex.tag}</span>
          </button>
        ))}
      </div>

      <div className="hint-box">
        <strong>Tip:</strong> Long-press (or right-click) anywhere on the map to drop an Origin or
        Destination pin. Geocoding runs 100% locally in WebAssembly.
      </div>

      <div className="hint-box">
        <strong>Static schedule snapshot:</strong> GTFS timetable covers{' '}
        {formatCalendarDate(calendarStart)} – {formatCalendarDate(calendarEnd)} and is not live.
        Date range is ignored during routing; metro headway ({headwayMin} min) is an assumption.
      </div>
    </>
  );
}
