export function formatDistance(m: number): string {
  if (m >= 1000) return `${(m / 1000).toFixed(1)} km`;
  return `${Math.round(m)} m`;
}

export function formatClock(secSinceMidnight: number): string {
  const s = ((Math.round(secSinceMidnight) % 86400) + 86400) % 86400;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

export function timeInputToSeconds(value: string): number {
  const parts = value.trim().split(':').map((p) => Number.parseInt(p, 10) || 0);
  const h = Math.min(23, Math.max(0, parts[0] ?? 9));
  const m = Math.min(59, Math.max(0, parts[1] ?? 0));
  const s = Math.min(59, Math.max(0, parts[2] ?? 0));
  return h * 3600 + m * 60 + s;
}

export function formatMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function routeBadgeLabel(routeType: string): string {
  switch (routeType) {
    case 'recommended':
      return 'Recommended';
    case 'fastest':
      return 'Fastest';
    case 'least_transfers':
      return 'Fewest transfers';
    case 'least_walking':
      return 'Least walk';
    case 'walk':
      return 'Walk only';
    default:
      return 'Alternative';
  }
}

export function formatCalendarDate(yyyymmdd: string): string {
  if (!/^\d{8}$/.test(yyyymmdd)) return yyyymmdd;
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const y = yyyymmdd.slice(0, 4);
  const m = months[Number.parseInt(yyyymmdd.slice(4, 6), 10) - 1] ?? '';
  const d = Number.parseInt(yyyymmdd.slice(6, 8), 10);
  return `${d} ${m} ${y}`;
}
