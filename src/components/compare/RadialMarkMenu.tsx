import { DECISION_ICON } from '@/components/ui/Decision'
import { cn } from '@/lib/cn'
import type { FinalDecision } from '@/lib/contract'
import { useT } from '@/lib/i18n'

export const CROSS_DEADZONE = 22

export interface CrossMenuSession {
  index: number
  photoId: string
  /** Screen position where the gesture started (used to compute dx/dy). */
  originX: number
  originY: number
  /** Clamped visual centre of the cross menu inside the viewport. */
  centerX: number
  centerY: number
  /** Current pointer offset from origin. */
  dx: number
  dy: number
  /** Whether the visual overlay is open (held >= 140ms or dragged >= deadzone). */
  visible: boolean
}

/**
 * Resolves a 4-way cardinal cross gesture into one of the 4 curation tiers:
 * - Up (North)    -> selected (`선택`)
 * - Right (East)  -> alternative (`후보`)
 * - Left (West)   -> toReview (`보류`)
 * - Down (South)  -> rejected (`제외`)
 * Returns `null` inside the centre deadzone (cancel / no change).
 */
export function resolveCrossDirection(dx: number, dy: number, deadzone = CROSS_DEADZONE): FinalDecision | null {
  if (Math.hypot(dx, dy) < deadzone) return null
  if (Math.abs(dy) >= Math.abs(dx)) {
    return dy < 0 ? 'selected' : 'rejected'
  }
  return dx > 0 ? 'alternative' : 'toReview'
}

const PETALS: readonly {
  tier: FinalDecision
  offsetX: number
  offsetY: number
  activeClass: string
  ringColor: string
}[] = [
  {
    tier: 'selected',
    offsetX: 0,
    offsetY: -76,
    activeClass: 'bg-[#dfa24e] text-[#16110b] ring-2 ring-[#f5d7a3] scale-110 shadow-[0_8px_24px_rgba(223,162,78,0.45)]',
    ringColor: '#dfa24e',
  },
  {
    tier: 'alternative',
    offsetX: 88,
    offsetY: 0,
    activeClass: 'bg-sky-400 text-[#071a26] ring-2 ring-sky-200 scale-110 shadow-[0_8px_24px_rgba(56,189,248,0.4)]',
    ringColor: '#38bdf8',
  },
  {
    tier: 'toReview',
    offsetX: -88,
    offsetY: 0,
    activeClass: 'bg-amber-400 text-[#1c1404] ring-2 ring-amber-200 scale-110 shadow-[0_8px_24px_rgba(251,191,36,0.4)]',
    ringColor: '#fbbf24',
  },
  {
    tier: 'rejected',
    offsetX: 0,
    offsetY: 76,
    activeClass: 'bg-rose-500 text-white ring-2 ring-rose-300 scale-110 shadow-[0_8px_24px_rgba(244,63,94,0.45)]',
    ringColor: '#f43f5e',
  },
]

const STROKE_COLOR: Record<FinalDecision, string> = {
  selected: '#dfa24e',
  alternative: '#38bdf8',
  toReview: '#fbbf24',
  rejected: '#f43f5e',
}

/**
 * 4-way cross marking menu rendered while holding number key `1`–`4`
 * (or press-and-holding a pane's `1`–`4` badge) in CompareView.
 */
export function RadialMarkMenu({
  session,
  currentDecision,
}: {
  session: CrossMenuSession
  currentDecision: FinalDecision
}) {
  const t = useT()
  if (!session.visible) return null

  const hovered = resolveCrossDirection(session.dx, session.dy)
  const dist = Math.hypot(session.dx, session.dy)
  const clampedDist = Math.min(58, dist)
  const ux = dist > 0 ? (session.dx / dist) * clampedDist : 0
  const uy = dist > 0 ? (session.dy / dist) * clampedDist : 0
  const lineColor = hovered ? STROKE_COLOR[hovered] : 'rgba(255,255,255,0.35)'

  return (
    <div className="pointer-events-none fixed inset-0 z-50 select-none" aria-hidden>
      <div
        className="absolute"
        style={{
          left: session.centerX,
          top: session.centerY,
        }}
      >
        {/* Subtle cross guide ring & live vector from centre to cursor */}
        <svg
          width="220"
          height="220"
          viewBox="-110 -110 220 220"
          className="absolute -left-[110px] -top-[110px] overflow-visible"
        >
          <circle cx="0" cy="0" r="76" fill="none" stroke="rgba(255,255,255,0.08)" strokeWidth="1" strokeDasharray="3 4" />
          <circle cx="0" cy="0" r={CROSS_DEADZONE} fill="rgba(20,20,20,0.88)" stroke={hovered ? lineColor : 'rgba(255,255,255,0.2)'} strokeWidth="1.5" />
          {dist >= 6 && (
            <>
              <line x1="0" y1="0" x2={ux} y2={uy} stroke={lineColor} strokeWidth="2.5" strokeLinecap="round" />
              <circle cx={ux} cy={uy} r="4" fill={lineColor} />
            </>
          )}
        </svg>

        {/* Centre badge: photo number (1-4) */}
        <div
          className="absolute -left-5 -top-5 flex size-10 items-center justify-center rounded-full bg-[#161616] text-sm font-bold text-white shadow-xl ring-2 transition-colors duration-100"
          style={{ borderColor: lineColor }}
        >
          {session.index + 1}
        </div>

        {/* 4 directional classification petals */}
        {PETALS.map(({ tier, offsetX, offsetY, activeClass }) => {
          const Icon = DECISION_ICON[tier]
          const isHovered = hovered === tier
          const isCurrent = currentDecision === tier
          return (
            <div
              key={tier}
              style={{
                transform: `translate3d(${offsetX}px, ${offsetY}px, 0) translate(-50%, -50%)`,
              }}
              className={cn(
                'absolute left-0 top-0 inline-flex h-9 min-w-[76px] items-center justify-center gap-1.5 rounded-full px-3 text-xs font-semibold transition-all duration-100',
                isHovered
                  ? activeClass
                  : isCurrent
                    ? 'bg-[#222222] text-white ring-1 ring-white/35 shadow-lg'
                    : 'bg-[#161616]/95 text-default-300 ring-1 ring-white/15 shadow-lg',
              )}
            >
              <Icon className="size-3.5 shrink-0" aria-hidden />
              <span>{t(`verdict.${tier}`)}</span>
            </div>
          )
        })}
      </div>
    </div>
  )
}
