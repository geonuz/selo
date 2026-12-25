import { Award } from 'lucide-react'
import { memo } from 'react'
import { ZoomableImage } from '@/components/loupe/ZoomableImage'
import { DecisionDot, DECISION_ICON } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { useFullPreview, useLargePreview } from '@/hooks/use-large-preview'
import { cn } from '@/lib/cn'
import type { FinalDecision } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'

const DECISION_KEYS: readonly [FinalDecision, string][] = [
  ['rejected', 'Q'],
  ['toReview', 'W'],
  ['alternative', 'E'],
  ['selected', 'R'],
]

export const DECISION_ACTIVE_STYLE: Record<FinalDecision, string> = {
  rejected: 'bg-rose-500/20 text-rose-300 ring-1 ring-rose-500/50',
  toReview: 'bg-amber-400/20 text-amber-200 ring-1 ring-amber-400/40',
  alternative: 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/45',
  selected: 'bg-[#dfa24e] font-semibold text-[#16110b]',
}

const DECISION_RING_STYLE: Record<FinalDecision, string> = {
  selected: 'ring-2 ring-[#dfa24e]',
  alternative: 'ring-2 ring-sky-400/80',
  toReview: 'ring-2 ring-amber-300/75',
  rejected: 'ring-2 ring-rose-500/85',
}

export const ComparePane = memo(function ComparePane({
  id,
  index,
  best,
  highlight = null,
}: {
  id: string
  /** In the whole comparison. */
  index: number
  best: boolean
  highlight?: number | null
}) {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const photo = useReviewStore((s) => s.photos[id])
  const zoom = useWorkspaceStore((s) => s.zoom)
  const setZoom = useWorkspaceStore((s) => s.setZoom)
  const draft = useWorkspaceStore((s) => s.draftDecisions?.[id])
  const setDraftDecision = useWorkspaceStore((s) => s.setDraftDecision)
  const focused = useWorkspaceStore((s) => s.compareIndex === index)
  const solo = useWorkspaceStore((s) => s.compareSolo)
  const screenUrl = useLargePreview(projectId, id)
  const url = useFullPreview(projectId, id, zoom.active) ?? screenUrl
  if (!photo) return null

  const effectiveDecision: FinalDecision = draft ?? photo.decision
  const modified = draft !== undefined && draft !== photo.decision
  const defects = (photo.assessment?.reasons ?? []).filter((r) => r !== 'duplicate' && r !== 'exactDuplicate')

  const takeCursor = () => useWorkspaceStore.getState().setCompareIndex(index)

  return (
    <div
      aria-current={focused}
      onPointerDown={takeCursor}
      className={cn(
        'relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-2xl bg-[var(--loupe-bg)] transition-shadow duration-150',
        focused && !solo && 'outline outline-2 outline-offset-2 outline-white/85',
        modified
          ? DECISION_RING_STYLE[effectiveDecision]
          : effectiveDecision === 'rejected'
            ? 'ring-2 ring-rose-500/70'
            : best
              ? 'ring-2 ring-[#b87725]/55 dark:ring-[#f0ca8e]/50'
              : 'ring-1 ring-default-200/70 dark:ring-white/[0.07]',
      )}
    >
      <div className="relative min-h-0 flex-1">
        <ZoomableImage
          src={url}
          fallbackSrc={photo.thumbUrl}
          photoWidth={photo.width}
          photoHeight={photo.height}
          zoom={zoom}
          onZoom={setZoom}
          onDoubleClick={() => {
            takeCursor()
            useWorkspaceStore.getState().setCompareSolo(!solo)
          }}
          faces={photo.faces}
          highlight={highlight}
          padding={14}
          label={photo.fileName}
        />
        <span
          className={cn(
            'tabular pointer-events-none absolute left-3 top-3 flex h-7 min-w-7 items-center justify-center rounded-lg px-1.5 text-xs font-bold',
            focused ? 'bg-white text-[#141414]' : 'bg-black/75 text-white ring-1 ring-white/20',
          )}
        >
          {index + 1}
        </span>
        <div className="pointer-events-none absolute right-3 top-3 flex items-center gap-1.5">
          {best && (
            <span className="inline-flex h-6 items-center gap-1 rounded-full bg-black/75 px-2.5 text-[11px] font-medium text-[#f5d7a3] ring-1 ring-[#dfa24e]/35">
              <Award className="size-3.5" aria-hidden />
              {t('compare.best')}
            </span>
          )}
          {modified && (
            <span className="inline-flex h-6 items-center gap-1.5 rounded-full bg-black/80 px-2.5 text-[11px] font-medium text-white ring-1 ring-white/15">
              <DecisionDot decision={effectiveDecision} user size={12} />
              <span>{t(`verdict.${effectiveDecision}`)}</span>
            </span>
          )}
        </div>
      </div>

      <div className="flex h-12 shrink-0 items-center gap-2 border-t border-default-200/60 bg-[#161616] px-3 dark:border-white/[0.06]">
        <p className="min-w-0 flex-1 truncate text-[13px] font-medium text-foreground">{photo.fileName}</p>

        {defects.length > 0 && (
          <div className="flex shrink-0 items-center gap-1 text-rose-300/85">
            {defects.slice(0, 3).map((r) => (
              <span key={r} title={t(`reason.${r}`)}>
                <ReasonIcon reason={r} className="size-3.5" />
              </span>
            ))}
          </div>
        )}

        {photo.assessment && (
          <span className="inline-flex shrink-0 items-baseline gap-1 rounded-md bg-white/[0.04] px-2 py-0.5 text-[11px] text-default-400">
            <span>{t('compare.aiScoreLabel')}</span>
            <span className="tabular text-[13px] font-semibold text-foreground">{formatNumber(Math.round(photo.assessment.score))}</span>
          </span>
        )}

        <div
          role="group"
          aria-label={t('review.tabsLabel')}
          className="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-white/[0.05] p-0.5 ring-1 ring-white/[0.08]"
        >
          {DECISION_KEYS.map(([tier, key]) => {
            const active = effectiveDecision === tier
            const Icon = DECISION_ICON[tier]
            return (
              <button
                key={tier}
                type="button"
                aria-pressed={active}
                aria-keyshortcuts={key}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setDraftDecision([id], tier)}
                className={cn(
                  'focus-ring inline-flex h-7 items-center gap-1 rounded-full px-2 text-[11px] font-medium transition-colors duration-100',
                  active ? DECISION_ACTIVE_STYLE[tier] : 'text-default-400 hover:bg-white/[0.07] hover:text-foreground',
                )}
              >
                <Icon className="size-3 shrink-0" aria-hidden />
                <span>{t(`verdict.${tier}`)}</span>
                {focused && (
                  <kbd aria-hidden className="font-sans text-[10px] font-medium opacity-60">
                    {key}
                  </kbd>
                )}
              </button>
            )
          })}
        </div>
      </div>
    </div>
  )
})
