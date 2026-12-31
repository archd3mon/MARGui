import { useEffect, useRef } from 'react';
import type { EngineStats } from '../types';
import { formatCalendarDate, formatMb } from '../utils/format';
import { IconClose } from './Icons';

interface AboutModalProps {
  open: boolean;
  stats: EngineStats;
  headwayMin: number;
  onClose: () => void;
}

export function AboutModal({ open, stats, headwayMin, onClose }: AboutModalProps) {
  const closeBtnRef = useRef<HTMLButtonElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    openerRef.current = document.activeElement as HTMLElement | null;
    closeBtnRef.current?.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      openerRef.current?.focus();
    };
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="modal-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-dialog-title"
      >
        <div className="modal-header">
          <h2 id="about-dialog-title" className="modal-title">
            About Marg Lite
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            className="icon-btn"
            aria-label="Close about dialog"
            onClick={onClose}
          >
            <IconClose />
          </button>
        </div>

        <div className="modal-body">
          <section className="about-section">
            <h3>Schedule &amp; data limits</h3>
            <p>
              <strong>Static timetable snapshot:</strong> Bus schedules come from GTFS covering{' '}
              <strong>
                {formatCalendarDate(stats.calendarStart)} – {formatCalendarDate(stats.calendarEnd)}
              </strong>{' '}
              and are <strong>not live</strong>. The date range is ignored during routing.
            </p>
            <p>
              <strong>Assumed metro frequency:</strong> Purple, Aqua, and Pink Line departures are
              synthesized at a fixed headway (currently every <strong>{headwayMin} min</strong>,
              06:00–22:00 IST). You can adjust this inside Options.
            </p>
            <p>
              <strong>Rush-hour slowdown:</strong> Optional 1.35× bus travel time during 08:00–11:00
              and 17:00–20:00 IST is off by default.
            </p>
          </section>

          <section className="about-section">
            <h3>Pune Metro Line 3 (Pink Line)</h3>
            <p>
              Commercial service began 4 Nov 2026 (17 stations), with Balewadi High Street and
              Balewadi Phata opening 25 Nov 2026 — <strong>19 of 23 stations open</strong>.
            </p>
            <p>
              Four stations pending CMRS clearance (<em>Baner Gaon</em>,{' '}
              <em>Baner Pashan Link Road</em>, <em>Bhosale Nagar (RBI)</em>, and{' '}
              <em>Shivajinagar (Line 3)</em>) are shown as hollow rings marked &ldquo;not yet
              open&rdquo; and are excluded from routing.
            </p>
          </section>

          <section className="about-section">
            <h3>How to use the map</h3>
            <p>
              Right-click (desktop) or long-press (phone) anywhere on the map to drop an origin or
              destination pin. Map tiles load from OpenStreetMap; routing continues offline once the
              app is cached.
            </p>
          </section>

          <section className="about-section">
            <h3>Engine details</h3>
            <p>
              Zero backend: routing and geocoding run 100% locally in WebAssembly inside a Web
              Worker. No coordinates or search queries leave your browser.
            </p>
            <dl className="about-stats">
              <div>
                <dt>Graph</dt>
                <dd>{stats.nodeCount ? `${stats.nodeCount.toLocaleString()} nodes` : 'Loading…'}</dd>
              </div>
              <div>
                <dt>Stops</dt>
                <dd>{stats.stopCount ? stats.stopCount.toLocaleString() : '—'}</dd>
              </div>
              <div>
                <dt>Places</dt>
                <dd>{stats.placeCount ? stats.placeCount.toLocaleString() : '—'}</dd>
              </div>
              <div>
                <dt>Memory</dt>
                <dd>{stats.memoryBytes > 0 ? formatMb(stats.memoryBytes) : '—'}</dd>
              </div>
            </dl>
          </section>
        </div>
      </div>
    </div>
  );
}
