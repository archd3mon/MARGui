import type { RouteOption } from '../types';
import { formatClock, formatDistance, routeBadgeLabel } from '../utils/format';
import { IconBack, ModeIcon } from './Icons';

interface ItineraryPanelProps {
  route: RouteOption;
  highlightedLeg: number | null;
  onHighlightLeg: (idx: number | null) => void;
  onBack: () => void;
}

export function ItineraryPanel({
  route,
  highlightedLeg,
  onHighlightLeg,
  onBack,
}: ItineraryPanelProps) {
  return (
    <>
      <div className="panel-header">
        <button type="button" className="icon-btn" onClick={onBack} aria-label="Back to routes">
          <IconBack />
        </button>
        <div className="panel-title-wrap">
          <h2 className="panel-title">{route.total_time_mins} min</h2>
          <div className="panel-sub">
            {routeBadgeLabel(route.route_type)} ·{' '}
            {route.transfers === 0
              ? 'Direct'
              : `${route.transfers} transfer${route.transfers > 1 ? 's' : ''}`}{' '}
            · Walk {formatDistance(route.total_walk_m)}
          </div>
        </div>
      </div>

      <div className="card" style={{ padding: 'var(--sp-2)' }}>
        {route.legs.map((leg, idx) => {
          const isLast = idx === route.legs.length - 1;
          const active = highlightedLeg === idx;
          return (
            <div
              key={idx}
              className={`leg-item ${active ? 'active' : ''}`}
              role="button"
              tabIndex={0}
              onMouseEnter={() => onHighlightLeg(idx)}
              onMouseLeave={() => onHighlightLeg(null)}
              onClick={() => onHighlightLeg(active ? null : idx)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') onHighlightLeg(active ? null : idx);
              }}
            >
              <div className="leg-rail">
                {(() => {
                  const ll = leg.line.toLowerCase();
                  const v =
                    leg.mode === 'metro'
                      ? ll.includes('pink')
                        ? 'metro metro-pink'
                        : ll.includes('aqua')
                          ? 'metro metro-aqua'
                          : 'metro'
                      : leg.mode;
                  return (
                    <>
                      <div className={`leg-icon-wrap ${v}`}>
                        <ModeIcon mode={leg.mode} />
                      </div>
                      {!isLast && <div className={`leg-line-bar ${v}`} />}
                    </>
                  );
                })()}
              </div>

              <div className="leg-body">
                <div className="leg-title">
                  <span>
                    {leg.mode === 'walk'
                      ? 'Walk'
                      : leg.mode === 'metro'
                        ? leg.line
                        : `Bus ${leg.line}`}
                  </span>
                  <span style={{ color: 'var(--color-label2)', fontWeight: 600, fontSize: 13 }}>
                    {leg.duration_mins} min
                  </span>
                </div>
                <div className="leg-detail">
                  {leg.from_node.name} → {leg.to_node.name}
                </div>
                <div className="leg-detail">
                  {leg.mode === 'walk' ? (
                    <>{formatDistance(leg.length_m)} along roads</>
                  ) : (
                    <>
                      {leg.depart_sec !== undefined && leg.arrive_sec !== undefined && (
                        <>
                          {formatClock(leg.depart_sec)} – {formatClock(leg.arrive_sec)} ·{' '}
                        </>
                      )}
                      {leg.stops_count ? `${leg.stops_count} stops · ` : ''}
                      {formatDistance(leg.length_m)}
                      {leg.mode === 'metro' ? ' (scheduled headway assumption)' : ' (scheduled)'}
                    </>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </>
  );
}
