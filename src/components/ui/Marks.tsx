import { Star } from 'lucide-react'
import type { ColorLabel } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { useT } from '@/lib/i18n'

export const LABEL_COLOR: Record<Exclude<ColorLabel, 'none'>, string> = {
  red: '#ef4444',
  yellow: '#eab308',
  green: '#22c55e',
  blue: '#3b82f6',
  purple: '#a855f7',
}

export function LabelSwatch({ label, size = 8, className }: { label: ColorLabel; size?: number; className?: string }) {
  if (label === 'none') return null
  return <span aria-hidden className={cn('inline-block shrink-0 rounded-[3px]', className)} style={{ width: size, height: size, background: LABEL_COLOR[label] }} />
}

/** Compact read-only star rating. */
export function StarsBadge({ rating, className }: { rating: number; className?: string }) {
  const t = useT()
  if (rating <= 0) return null
  return (
    <span className={cn('inline-flex items-center gap-0.5 text-[#eab308]', className)} title={t('marks.stars', { count: rating })}>
      <Star className="size-3 fill-current" strokeWidth={0} aria-hidden />
      <span className="tabular text-[11px] font-medium">{rating}</span>
    </span>
  )
}
