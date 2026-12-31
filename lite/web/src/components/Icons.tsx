/* Single consistent Lucide-style vector icon set (24×24 viewBox, 1.85px stroke) */
const base = {
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.85,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  'aria-hidden': true,
};

export function IconMargMark({ size = 20 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <rect width="24" height="24" rx="6" fill="var(--color-blue-cta)" />
      <path
        d="M7 17 C7 11.5, 17 12.5, 17 7"
        stroke="#FFFFFF"
        strokeWidth="2.2"
        strokeLinecap="round"
      />
      <circle cx="7" cy="17" r="2.2" fill="#FFFFFF" />
      <circle cx="17" cy="7" r="2.2" fill="#FFFFFF" />
    </svg>
  );
}

export function IconSearch({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </svg>
  );
}

export function IconSwap({ size = 17 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M7 16V4m0 0-3 3m3-3 3 3" />
      <path d="M17 8v12m0 0 3-3m-3 3-3-3" />
    </svg>
  );
}

export function IconBack({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="m15 18-6-6 6-6" />
    </svg>
  );
}

export function IconBus({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <rect x="4" y="3" width="16" height="15" rx="3" />
      <path d="M4 11h16M8 18v3M16 18v3M8.5 14.5h.01M15.5 14.5h.01" />
    </svg>
  );
}

export function IconMetro({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <rect x="5" y="3" width="14" height="15" rx="4" />
      <path d="M5 11h14M9 18l-2 3M15 18l2 3M9.5 14.5h.01M14.5 14.5h.01" />
    </svg>
  );
}

export function IconWalk({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <circle cx="13" cy="4.5" r="2" />
      <path d="m9 21 2.5-6 3 2.5V21M8 12l3.5-3 3.5 1.5 2 3M11.5 9l-1 5" />
    </svg>
  );
}

export function IconClock({ size = 15 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </svg>
  );
}

export function IconClose({ size = 17 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M6 6l12 12M18 6 6 18" />
    </svg>
  );
}

export function IconChevron({ open, size = 15 }: { open: boolean; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      {...base}
      className={open ? 'chevron-rotated' : undefined}
    >
      <path d="m6 9 6 6 6-6" />
    </svg>
  );
}

export function IconPin({ size = 15 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M12 22s7-6.2 7-12a7 7 0 1 0-14 0c0 5.8 7 12 7 12z" />
      <circle cx="12" cy="10" r="2.5" />
    </svg>
  );
}

export function IconInfo({ size = 17 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    </svg>
  );
}

export function IconEdit({ size = 15 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M12 20h9" />
      <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />
    </svg>
  );
}

export function IconLayers({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="m12 3-9 5 9 5 9-5-9-5Z" />
      <path d="m3 12 9 5 9-5" />
      <path d="m3 16 9 5 9-5" />
    </svg>
  );
}

export function IconLocate({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M21 3 3 10.5l7.5 3L13.5 21 21 3Z" />
    </svg>
  );
}

export function IconPlus({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M12 5v14M5 12h14" />
    </svg>
  );
}

export function IconMinus({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M5 12h14" />
    </svg>
  );
}

export function IconWifiOff({ size = 15 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="m2 2 20 20" />
      <path d="M8.5 16.5a5 5 0 0 1 7 0" />
      <path d="M5 12.9a10 10 0 0 1 5.2-2.7" />
      <path d="M19 12.9a10 10 0 0 0-2-1.5" />
      <path d="M12 20h.01" />
    </svg>
  );
}

export function IconWarning({ size = 15 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
      <path d="M12 9v4M12 17h.01" />
    </svg>
  );
}

export function IconSidebarCollapse({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <path d="M9 4v16" />
      <path d="m14 9-3 3 3 3" />
    </svg>
  );
}

export function IconSidebarExpand({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} {...base}>
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <path d="M9 4v16" />
      <path d="m12 9 3 3-3 3" />
    </svg>
  );
}

export function ModeIcon({ mode, size = 15 }: { mode: 'walk' | 'bus' | 'metro'; size?: number }) {
  if (mode === 'metro') return <IconMetro size={size} />;
  if (mode === 'bus') return <IconBus size={size} />;
  return <IconWalk size={size} />;
}
