import type { RouteOption, RouteResponse } from '../types';
import {
  deriveRouteBadge,
  detectFarFromTransit,
  detectLateNightGap,
  formatClock,
  formatClockMin,
  formatDistance,
  formatMins,
  lineColorVariant,
  mergeIdenticalBusOptions,
} from '../utils/format';
import { IconBack, IconEdit, ModeIcon } from './Icons';
import { EmptyStateCard, NoticeBanner, RouteSkeletons } from './StateNotice';

interface ResultsPanelProps {
  originLabel: string;
  destLabel: string;
  response: RouteResponse | null;
  routing: boolean;
  selectedId: string | null;
  onSelect: (route: RouteOption) => void;
  onBack: () => void;
  onTryDaytime: () => void;
}

export function ResultsPanel({
  originLabel,
  destLabel,
  response,
  routing,
  selectedId,
  onSelect,
  onBack,
  onTryDaytime,
}: ResultsPanelProps) {
  const lateNightGapMin = response ? detectLateNightGap(response) : null;
  const farFromTransit = response ? detectFarFromTransit(response) : false;
  const mergedRoutes = response
    ? mergeIdenticalBusOptions(response.routes, response.departure_time_used)
    : [];

  return (
    <>
      <div className="trip-header">
        <button type="button" className="icon-btn" onClick={onBack} aria-label="Back to search">
          <IconBack size={18} />
        </button>
        <div className="trip-header-copy">
          <div className="trip-header-route">
            <span className="trip-place">{originLabel}</span>
            <span className="trip-arrow" aria-hidden="true">→</span>
            <span className="trip-place">{destLabel}</span>
          </div>
          {response && (
            <div className="trip-header-meta">
              Depart {formatClock(response.departure_time_used)} · Scheduled times
            </div>
          )}
        </div>
        <button type="button" className="edit-trip-btn" onClick={onBack} aria-label="Edit trip">
          <IconEdit size={14} />
          <span>Edit</span>
        </button>
      </div>

      {routing && <RouteSkeletons />}

      {!routing && response && (
        <>
          {lateNightGapMin !== null && (
            <NoticeBanner
              tone="warning"
              title="No immediate service at this hour"
              actionLabel="Try 09:15"
              onAction={onTryDaytime}
            >
              First scheduled departure is after a{' '}
              <strong>{formatMins(lateNightGapMin)}</strong> wait (metro runs roughly
              06:00–22:00 IST).
            </NoticeBanner>
          )}

          {farFromTransit && (
            <NoticeBanner tone="warning" title="Far from transit network">
              One or both pins are outside normal walking range of Pune bus/metro stops.
            </NoticeBanner>
          )}

          {response.warnings
            .filter(
              (w) =>
                !farFromTransit ||
                !/no transit stop reachable|from the pune road graph|snapped to nearest road/i.test(w)
            )
            .map((w, i) => (
              <NoticeBanner key={i} tone="info">
                {w}
              </NoticeBanner>
            ))}

          {mergedRoutes.length === 0 ? (
            <EmptyStateCard
              title="No routes found"
              description="Try moving pins closer to a road or stop, or picking a daytime departure."
              actionLabel="Edit trip"
              onAction={onBack}
            />
          ) : (
            <div className="routes-list">
              {mergedRoutes.map((merged, idx) => {
                const r = merged.primary;
                const bd = merged.breakdown;
                const badge = deriveRouteBadge(merged, idx, mergedRoutes);
                const isSelected = merged.variants.some((v) => v.route_id === selectedId);
                const transitLegs = r.legs.filter((l) => l.mode !== 'walk' || r.legs.length === 1);
                const isMergedBus = merged.variants.length > 1;
                const barSummary = `Walk ${formatMins(bd.walkMin)}, wait ${formatMins(bd.waitMin)}, ride ${formatMins(bd.rideMin)}`;

                return (
                  <button
                    key={r.route_id}
                    type="button"
                    className={`route-card ${isSelected ? 'selected' : ''}`}
                    onClick={() => onSelect(r)}
                  >
                    <div className="route-card-top">
                      <div className="route-clock-group">
                        <span className="route-clock-range">
                          {formatClockMin(bd.departMin)} – {formatClockMin(bd.arriveMin)}
                        </span>
                        {badge && (
                          <span className={`route-badge tone-${badge.tone}`}>{badge.label}</span>
                        )}
                      </div>
                      <span className="route-time">{bd.totalMin} min</span>
                    </div>

                    <div className="mode-chain">
                      {isMergedBus ? (
                        <span className="mode-pill bus">
                          <ModeIcon mode="bus" size={14} />
                          <span>{merged.mergedLines.join(' · ')}</span>
                        </span>
                      ) : (
                        transitLegs.map((leg, legIdx) => {
                          const variant = lineColorVariant(leg.mode, leg.line);
                          return (
                            <span key={legIdx} className={`mode-pill ${variant}`}>
                              <ModeIcon mode={leg.mode} size={14} />
                              <span>
                                {leg.mode === 'walk' ? formatDistance(leg.length_m) : leg.line}
                              </span>
                            </span>
                          );
                        })
                      )}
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

                    <div className="route-meta">
                      <span>
                        {r.transfers === 0
                          ? 'Direct'
                          : `${r.transfers} transfer${r.transfers > 1 ? 's' : ''}`}
                      </span>
                      <span>Walk {formatDistance(r.total_walk_m)}</span>
                      {bd.waitMin > 0 && <span>Wait {formatMins(bd.waitMin)}</span>}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </>
      )}
    </>
  );
}
