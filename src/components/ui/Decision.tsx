import { BadgeCheck, CircleHelp, CircleX, Heart, type LucideIcon } from 'lucide-react'
import type { FinalDecision, PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'

export const DECISION_TEXT: Record<FinalDecision, string> = {
  selected: 'text-[#dfa24e]',
  alternative: 'text-rose-400',
  toReview: 'text-amber-300',
  rejected: 'text-default-400',
}

export const DECISION_BG: Record<FinalDecision, string> = {
  selected: 'bg-[#dfa24e]',
  alternative: 'bg-rose-400',
  toReview: 'bg-amber-300',
  rejected: 'bg-default-500',
}

export const DECISION_ICON: Record<FinalDecision, LucideIcon> = {
  selected: BadgeCheck,
  alternative: Heart,
  toReview: CircleHelp,
  rejected: CircleX,
}

export function isUserDecision(photo: PhotoView): boolean {
  return photo.mark.flag !== 'none'
}

/**
 * Distinct shape-coded category icon so the 4 selection buckets never clash
 * with the 5 Lightroom color label swatches (red/yellow/green/blue/purple).
 * User-adjusted photos render with a crisp filled accent; AI proposals stay light.
 */
export function DecisionDot({
  decision,
  user = false,
  pending = false,
  size = 12,
  className,
}: {
  decision: FinalDecision
  user?: boolean
  pending?: boolean
  size?: number
  className?: string
}) {
  if (pending) {
    const dotSize = Math.max(6, Math.round(size * 0.7))
    return (
      <span
        aria-hidden
        className={cn('inline-block shrink-0 rounded-full bg-default-300 animate-pulse-soft', className)}
        style={{ width: dotSize, height: dotSize }}
      />
    )
  }
  const Icon = DECISION_ICON[decision]
  const iconSize = Math.max(12, size <= 8 ? size + 5 : size)
  const filled = decision === 'alternative' && user
  return (
    <Icon
      aria-hidden
      className={cn(
        'shrink-0',
        DECISION_TEXT[decision],
        filled && 'fill-current',
        user ? 'opacity-100 drop-shadow-[0_0_4px_rgba(0,0,0,0.45)]' : 'opacity-85',
        className,
      )}
      style={{ width: iconSize, height: iconSize }}
      strokeWidth={user ? 2.4 : 2}
    />
  )
}
