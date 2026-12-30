import type { RouteOption, RouteResponse } from '../types';
import { formatClock, formatDistance, routeBadgeLabel } from '../utils/format';
import { IconBack, ModeIcon } from './Icons';

interface ResultsPanelProps {
  originLabel: string;
  destLabel: string;
  response: RouteResponse;
  selectedId: string | null;
  onSelect: (route: RouteOption) => void;
  onBack: () => void;
}

export function ResultsPanel({
  originLabel,
  destLabel,
  response,
  selectedId,
  onSelect,
  onBack,
}: ResultsPanelProps) {
  return (
    <>
      <div className="panel-header">
        <button type="button" className="icon-btn" onClick={onBack} aria-label="Back to search">
          <IconBack />
        </button>
        <div className="panel-title-wrap">
          <h2 className="panel-title">Routes</h2>
          <div className="panel-sub">
            {originLabel} → {destLabel} · {formatClock(response.departure_time_used)}
          </div>
        </div>
      </div>

      {response.warnings.map((w, i) => (
        <div key={i} className="warning-banner">
          {w}
        </div>
      ))}

      {response.routes.length === 0 ? (
        <div className="card" style={{ color: 'var(--color-label2)', fontSize: 14 }}>
          No route found between these points. Try another departure time or closer pins.
        </div>
      ) : (
        response.routes.map((r) => (
          <button
            key={r.route_id}
            type="button"
            className={`route-card ${selectedId === r.route_id ? 'selected' : ''}`}
            onClick={() => onSelect(r)}
          >
            <div className="route-card-top">
              <span className={`route-badge ${r.route_type}`}>{routeBadgeLabel(r.route_type)}</span>
              <span className="route-time">{r.total_time_mins} min</span>
            </div>

            <div className="mode-chain">
              {r.legs
                .filter((l) => l.mode !== 'walk' || r.legs.length === 1)
                .map((leg, idx) => {
                  const lineLower = leg.line.toLowerCase();
                  const variant =
                    leg.mode === 'metro'
                      ? lineLower.includes('pink')
                        ? 'metro metro-pink'
                        : lineLower.includes('aqua')
                          ? 'metro metro-aqua'
                          : 'metro'
                      : leg.mode;
                  return (
                    <span key={idx} className={`mode-pill ${variant}`}>
                      <ModeIcon mode={leg.mode} />
                      <span>{leg.mode === 'walk' ? formatDistance(leg.length_m) : leg.line}</span>
                    </span>
                  );
                })}
            </div>

            <div className="route-meta">
              <span>{r.transfers === 0 ? 'Direct' : `${r.transfers} transfer${r.transfers > 1 ? 's' : ''}`}</span>
              <span>Walk {formatDistance(r.total_walk_m)}</span>
              {r.uses_metro && <span style={{ color: 'var(--color-purple)', fontWeight: 600 }}>Metro</span>}
            </div>
          </button>
        ))
      )}
    </>
  );
}
