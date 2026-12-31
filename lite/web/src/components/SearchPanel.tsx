import { useEffect, useState } from 'react';
import type { ModePreferences, Place, SelectedPlace } from '../types';
import { IconChevron, IconClose, IconMetro, IconSearch, IconSwap } from './Icons';

export interface ExampleTrip {
  title: string;
  subtitle: string;
  tag: string;
  tagVariant: 'purple' | 'aqua' | 'pink';
  origin: SelectedPlace;
  destination: SelectedPlace;
  departureTime: string;
}

export const EXAMPLE_TRIPS: ExampleTrip[] = [
  {
    title: 'Shivaji Nagar → Swargate',
    subtitle: 'Purple Line vs bus',
    tag: 'Line 1',
    tagVariant: 'purple',
    origin: { label: 'Shivaji Nagar Metro', lat: 18.5325, lng: 73.8495 },
    destination: { label: 'Swargate', lat: 18.5015, lng: 73.8565 },
    departureTime: '09:15:00',
  },
  {
    title: 'Vanaz → Pune Railway Station',
    subtitle: 'East–west metro commute',
    tag: 'Line 2',
    tagVariant: 'aqua',
    origin: { label: 'Vanaz', lat: 18.5133, lng: 73.805 },
    destination: { label: 'Pune Railway Station', lat: 18.529, lng: 73.8755 },
    departureTime: '08:45:00',
  },
  {
    title: 'Hinjawadi Phase 1 → Civil Court',
    subtitle: 'New Pink Line corridor',
    tag: 'Line 3',
    tagVariant: 'pink',
    origin: { label: 'Hinjawadi Phase 1', lat: 18.590967, lng: 73.7463 },
    destination: { label: 'Civil Court', lat: 18.528, lng: 73.8555 },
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
  const [activeIdx, setActiveIdx] = useState<number>(-1);
  const [prefsOpen, setPrefsOpen] = useState(false);

  const query = activeField === 'origin' ? originText : activeField === 'dest' ? destText : '';

  useEffect(() => {
    if (!activeField || !searchReady || query.trim().length < 2) {
      setSuggestions([]);
      setActiveIdx(-1);
      return;
    }
    let cancelled = false;
    const t = window.setTimeout(() => {
      onSearchPlaces(query)
        .then((places) => {
          if (!cancelled) {
            setSuggestions(places);
            setActiveIdx(-1);
          }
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

  const selectSuggestion = (p: Place) => {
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
    setActiveIdx(-1);
  };

  const handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (suggestions.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((i) => (i + 1) % suggestions.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((i) => (i <= 0 ? suggestions.length - 1 : i - 1));
    } else if (e.key === 'Enter' && activeIdx >= 0 && suggestions[activeIdx]) {
      e.preventDefault();
      selectSuggestion(suggestions[activeIdx]);
    } else if (e.key === 'Escape') {
      setSuggestions([]);
      setActiveIdx(-1);
    }
  };

  const headwayMin = Math.round((prefs.metro_headway_sec ?? 420) / 60);
  const canRoute = coreReady && Boolean(origin) && Boolean(destination) && !routing;
  const ctaLabel = routing
    ? 'Finding routes…'
    : !coreReady
      ? 'Loading transit data…'
      : !origin || !destination
        ? 'Select origin & destination'
        : 'Find routes';

  return (
    <>
      <div className="card od-group">
        <div className="od-row">
          <span className="od-dot origin" aria-hidden="true" />
          <input
            className="od-input"
            type="text"
            placeholder={searchReady ? 'Origin stop or place' : 'Loading search…'}
            value={originText}
            aria-label="Origin"
            aria-autocomplete="list"
            aria-expanded={activeField === 'origin' && suggestions.length > 0}
            aria-activedescendant={
              activeField === 'origin' && activeIdx >= 0 ? `sugg-${activeIdx}` : undefined
            }
            onFocus={() => setActiveField('origin')}
            onBlur={() => window.setTimeout(() => setActiveField(null), 160)}
            onKeyDown={handleInputKeyDown}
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
              <IconClose size={16} />
            </button>
          )}
        </div>
        <div className="od-row">
          <span className="od-dot dest" aria-hidden="true" />
          <input
            className="od-input"
            type="text"
            placeholder={searchReady ? 'Destination stop or place' : 'Loading search…'}
            value={destText}
            aria-label="Destination"
            aria-autocomplete="list"
            aria-expanded={activeField === 'dest' && suggestions.length > 0}
            aria-activedescendant={
              activeField === 'dest' && activeIdx >= 0 ? `sugg-${activeIdx}` : undefined
            }
            onFocus={() => setActiveField('dest')}
            onBlur={() => window.setTimeout(() => setActiveField(null), 160)}
            onKeyDown={handleInputKeyDown}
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
              <IconClose size={16} />
            </button>
          )}
        </div>
        <button
          type="button"
          className="swap-btn"
          aria-label="Swap origin and destination"
          onClick={onSwap}
        >
          <IconSwap size={16} />
        </button>

        {activeField && suggestions.length > 0 && (
          <div className="suggestions" role="listbox" aria-label="Place suggestions">
            {suggestions.map((p, i) => (
              <button
                key={`${p.name}-${p.lat}-${i}`}
                id={`sugg-${i}`}
                type="button"
                className={`suggestion-item ${activeIdx === i ? 'is-active' : ''}`}
                role="option"
                aria-selected={activeIdx === i}
                onMouseDown={(e) => {
                  e.preventDefault();
                  selectSuggestion(p);
                }}
              >
                <span className="icon-tile tile-neutral" aria-hidden="true">
                  <IconSearch size={14} />
                </span>
                <span className="suggestion-copy">
                  <span className="suggestion-name">{p.name}</span>
                  <span className="suggestion-sub">{p.display_name}</span>
                </span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="controls-row">
        <label className="time-field">
          <span className="time-field-label">Depart</span>
          <input
            type="time"
            step={1}
            value={departureTime}
            aria-label="Departure time"
            onChange={(e) => onTimeChange(e.target.value || '09:00:00')}
          />
        </label>
        <button
          type="button"
          className="pref-toggle-btn"
          aria-expanded={prefsOpen}
          onClick={() => setPrefsOpen((o) => !o)}
        >
          Options <IconChevron open={prefsOpen} size={15} />
        </button>
      </div>

      {prefsOpen && (
        <div className="card prefs-panel">
          <div className="chip-group">
            <button
              type="button"
              className={`pref-chip ${prefs.prefer_metro ? 'active' : ''}`}
              aria-pressed={Boolean(prefs.prefer_metro)}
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
              aria-pressed={Boolean(prefs.prefer_bus)}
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
              aria-pressed={Boolean(prefs.avoid_walking)}
              onClick={() =>
                onPrefsChange({ ...prefs, avoid_walking: !prefs.avoid_walking })
              }
            >
              Avoid walking
            </button>
            <button
              type="button"
              className={`pref-chip ${prefs.exclude_metro ? 'active' : ''}`}
              aria-pressed={Boolean(prefs.exclude_metro)}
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
              Rush-hour bus slowdown
              <small>1.35× bus time during 08–11 &amp; 17–20 IST (off by default)</small>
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
              Assumed metro frequency: <strong>every {headwayMin} min</strong>{' '}
              <span className="muted-inline">(not live)</span>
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
        className={`primary-btn ${canRoute ? '' : 'is-inactive'}`}
        disabled={!canRoute}
        onClick={onRoute}
      >
        {ctaLabel}
      </button>

      <h2 className="examples-heading">Example trips</h2>
      <div className="examples-list">
        {EXAMPLE_TRIPS.map((ex) => (
          <button
            key={ex.title}
            type="button"
            className="example-btn"
            disabled={!coreReady || routing}
            onClick={() => onRunExample(ex)}
          >
            <span className={`icon-tile tile-${ex.tagVariant}`} aria-hidden="true">
              <IconMetro size={15} />
            </span>
            <div className="example-copy">
              <div className="example-title">{ex.title}</div>
              <div className="example-sub">{ex.subtitle}</div>
            </div>
            <span className={`example-tag tag-${ex.tagVariant}`}>{ex.tag}</span>
          </button>
        ))}
      </div>
    </>
  );
}
