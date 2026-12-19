import type { AiChanges, MonthStats, RejectionKey, SpeedStats, StatsDetail } from '@/lib/contract'

export const SHOOTS_SHOWN = 8

export interface MonthBar {
  year: number
  month: number
  photos: number
  selected: number
}

export function monthWindow(months: readonly MonthStats[]): MonthBar[] {
  if (!months.length) return []
  const index = (key: string) => {
    const [y, m] = key.split('-').map(Number)
    return y * 12 + (m - 1)
  }
  const keys = months.map((m) => index(m.month))
  const last = Math.max(...keys)
  const span = last - Math.min(...keys) + 1
  const count = Math.min(12, Math.max(6, span))
  const byIndex = new Map(months.map((m) => [index(m.month), m]))
  return Array.from({ length: count }, (_, i) => {
    const at = last - count + 1 + i
    const m = byIndex.get(at)
    return { year: Math.floor(at / 12), month: (at % 12) + 1, photos: m?.photos ?? 0, selected: m?.selected ?? 0 }
  })
}

export function busiestMonth(bars: readonly MonthBar[]): number {
  let best = -1
  bars.forEach((b, i) => {
    if (b.photos > 0 && (best < 0 || b.photos > bars[best].photos)) best = i
  })
  return best
}

export function share(part: number, total: number): number | null {
  return total > 0 ? part / total : null
}

export function photosPerSecond(speed: SpeedStats): number | null {
  return speed.durationMs > 0 && speed.photos > 0 ? speed.photos / (speed.durationMs / 1000) : null
}

export function changedShare(changes: AiChanges): number | null {
  return share(changes.rescued + changes.dropped, changes.calls)
}

export function rejectionRows(rejections: StatsDetail['rejections']): { key: RejectionKey; count: number }[] {
  const rank = (key: RejectionKey) => (key === 'byYou' ? 2 : key === 'other' ? 1 : 0)
  return (Object.entries(rejections) as [RejectionKey, number][])
    .filter(([, count]) => count > 0)
    .map(([key, count]) => ({ key, count }))
    .sort((a, b) => rank(a.key) - rank(b.key) || b.count - a.count)
}
