import type { ReactNode } from 'react';
import { IconWarning, IconWifiOff } from './Icons';

interface NoticeBannerProps {
  tone?: 'warning' | 'offline' | 'info';
  title?: string;
  children: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
}

export function NoticeBanner({
  tone = 'warning',
  title,
  children,
  actionLabel,
  onAction,
}: NoticeBannerProps) {
  return (
    <div className={`notice-banner tone-${tone}`} role="status">
      <div className="notice-icon">
        {tone === 'offline' ? <IconWifiOff /> : <IconWarning />}
      </div>
      <div className="notice-content">
        {title && <div className="notice-title">{title}</div>}
        <div className="notice-text">{children}</div>
        {actionLabel && onAction && (
          <button type="button" className="notice-action-btn" onClick={onAction}>
            {actionLabel}
          </button>
        )}
      </div>
    </div>
  );
}

interface EmptyStateProps {
  title: string;
  description: string;
  actionLabel?: string;
  onAction?: () => void;
}

export function EmptyStateCard({
  title,
  description,
  actionLabel,
  onAction,
}: EmptyStateProps) {
  return (
    <div className="empty-state">
      <div className="empty-state-title">{title}</div>
      <p className="empty-state-desc">{description}</p>
      {actionLabel && onAction && (
        <button type="button" className="secondary-btn" onClick={onAction}>
          {actionLabel}
        </button>
      )}
    </div>
  );
}

export function RouteSkeletons() {
  return (
    <div className="skeleton-stack" aria-busy="true" aria-label="Finding routes">
      {[0, 1, 2].map((i) => (
        <div key={i} className="route-skeleton">
          <div className="skel-row">
            <span className="skel-line skel-w-45" />
            <span className="skel-line skel-w-20" />
          </div>
          <div className="skel-row">
            <span className="skel-pill" />
            <span className="skel-pill short" />
          </div>
          <span className="skel-bar" />
          <span className="skel-line skel-w-60" />
        </div>
      ))}
    </div>
  );
}
