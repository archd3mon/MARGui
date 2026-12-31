import type { RouteOption } from '../types';
import {
  computeRouteBreakdown,
  formatClockMin,
  formatDistance,
  formatMins,
  lineColorVariant,
} from '../utils/format';
import { IconBack, IconClock, IconEdit, ModeIcon } from './Icons';

interface ItineraryPanelProps {
  originLabel: string;
  destLabel: string;
  departureTimeSec: number;
  route: RouteOption;
  highlightedLeg: number | null;
  onHighlightLeg: (idx: number | null) => void;
  onBack: () => void;
  onEditTrip: () => void;
}

export function ItineraryPanel({
  originLabel,
  destLabel,
  departureTimeSec,
  route,
  highlightedLeg,
  onHighlightLeg,
  onBack,
  onEditTrip,
}: ItineraryPanelProps) {
  const bd = computeRouteBreakdown(route, departureTimeSec);
  const firstTransitLeg = route.legs.find((l) => l.mode !== 'walk');
  const rideDotVariant = firstTransitLeg
    ? lineColorVariant(firstTransitLeg.mode, firstTransitLeg.line)
    : 'bus';
  const barSummary = `Walk ${formatMins(bd.walkMin)}, wait ${formatMins(bd.waitMin)}, ride ${formatMins(bd.rideMin)}`;

  return (
    <>
      <div className="trip-header">
        <button type="button" className="icon-btn" onClick={onBack} aria-label="Back to routes">
          <IconBack size={18} />
        </button>
        <div className="trip-header-copy">
          <div className="trip-header-route">
            <span className="trip-place">{originLabel}</span>
            <span className="trip-arrow" aria-hidden="true">→</span>
            <span className="trip-place">{destLabel}</span>
          </div>
          <div className="trip-header-meta">
            {formatClockMin(bd.departMin)} – {formatClockMin(bd.arriveMin)} · {bd.totalMin} min
          </div>
        </div>
        <button type="button" className="edit-trip-btn" onClick={onEditTrip} aria-label="Edit trip">
          <IconEdit size={14} />
          <span>Edit</span>
        </button>
      </div>

      <div className="summary-strip">
        <div className="summary-top">
          <span className="summary-total">{bd.totalMin} min total</span>
          <span className="summary-sub">
            {route.transfers === 0
              ? 'Direct'
              : `${route.transfers} transfer${route.transfers > 1 ? 's' : ''}`}{' '}
            · Walk {formatDistance(route.total_walk_m)}
          </span>
        </div>
        <div className="duration-bar" role="img" aria-label={barSummary}>
          {bd.segments.map((seg, sIdx) => (
            <span
              key={sIdx}
              className={`dur-seg seg-${seg.kind} ${seg.kind === 'ride' ? `var-${seg.variant}` : ''}`}
              style={{ flexGrow: Math.max(seg.durSec, 30) }}
              title={`${seg.label} (${seg.durMin === 0 ? '< 1 min' : `${seg.durMin} min`})`}
            />
          ))}
        </div>
        <div className="bar-legend" aria-hidden="true">
          <span>
            <i className="bar-dot seg-walk" /> Walk {formatMins(bd.walkMin)}
          </span>
          {bd.waitMin > 0 && (
            <span>
              <i className="bar-dot seg-wait" /> Wait {formatMins(bd.waitMin)}
            </span>
          )}
          <span>
            <i className={`bar-dot seg-ride var-${rideDotVariant}`} /> Ride {formatMins(bd.rideMin)}
          </span>
        </div>
      </div>

      <div className="itinerary-card">
        {bd.steps.map((step, sIdx) => {
          const isLast = sIdx === bd.steps.length - 1;
          const durLabel = step.durMin === 0 ? '< 1 min' : `${step.durMin} min`;

          if (step.kind === 'wait') {
            return (
              <div key={`wait-${sIdx}`} className="wait-row">
                <div className="wait-rail">
                  <span className="wait-icon" aria-hidden="true">
                    <IconClock size={14} />
                  </span>
                  {!isLast && <span className="wait-bar" />}
                </div>
                <div className="wait-body">
                  <span>
                    Wait at <strong>{step.waitAtName}</strong>
                  </span>
                  <span className="wait-dur">{durLabel}</span>
                </div>
              </div>
            );
          }

          const leg = step.leg!;
          const legIdx = step.legIndex ?? sIdx;
          const active = highlightedLeg === legIdx;
          const variant = step.variant;

          return (
            <button
              key={`leg-${sIdx}`}
              type="button"
              className={`leg-item ${active ? 'active' : ''}`}
              aria-pressed={active}
              onClick={() => onHighlightLeg(active ? null : legIdx)}
            >
              <div className="leg-rail">
                <div className={`leg-icon-tile ${variant}`}>
                  <ModeIcon mode={leg.mode} size={15} />
                </div>
                {!isLast && <div className={`leg-line-bar ${variant}`} />}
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
                  <span className="leg-dur">{durLabel}</span>
                </div>
                <div className="leg-detail">
                  {leg.from_node.name} → {leg.to_node.name}
                </div>
                <div className="leg-detail">
                  {leg.mode === 'walk' ? (
                    <>
                      {formatClockMin(step.startMin)} – {formatClockMin(step.endMin)} ·{' '}
                      {formatDistance(leg.length_m)} along roads
                    </>
                  ) : (
                    <>
                      {formatClockMin(step.startMin)} – {formatClockMin(step.endMin)} ·{' '}
                      {leg.stops_count ? `${leg.stops_count} stops · ` : ''}
                      {formatDistance(leg.length_m)}
                      {leg.mode === 'metro' ? ' · Headway assumption' : ' · Scheduled'}
                    </>
                  )}
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </>
  );
}
