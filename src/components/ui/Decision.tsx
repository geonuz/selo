import { Bookmark, CheckCircle2, CircleDashed, MinusCircle, type LucideIcon } from 'lucide-react'
import type { FinalDecision, PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'

export const DECISION_TEXT: Record<FinalDecision, string> = {
  selected: 'text-[#dfa24e]',
  alternative: 'text-sky-300',
  toReview: 'text-amber-300/90',
  rejected: 'text-default-400',
}

export const DECISION_BG: Record<FinalDecision, string> = {
  selected: 'bg-[#dfa24e]',
  alternative: 'bg-sky-300',
  toReview: 'bg-amber-300',
  rejected: 'bg-default-500',
}

export const DECISION_ICON: Record<FinalDecision, LucideIcon> = {
  selected: CheckCircle2,
  alternative: Bookmark,
  toReview: CircleDashed,
  rejected: MinusCircle,
}

export function isUserDecision(photo: PhotoView): boolean {
  return photo.mark.flag !== 'none'
}

/**
 * Shape-coded editorial status icon so the 4 curation states stay visually distinct
 * from the 5 Lightroom color label swatches (red/yellow/green/blue/purple).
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
        user ? 'opacity-100 drop-shadow-[0_0_4px_rgba(0,0,0,0.45)]' : 'opacity-80',
        className,
      )}
      style={{ width: iconSize, height: iconSize }}
      strokeWidth={user ? 2.3 : 1.9}
    />
  )
}
