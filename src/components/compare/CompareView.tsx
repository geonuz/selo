import { Button } from '@heroui/react'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Award,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Columns2,
  ImageIcon,
  Layers,
  LayoutGrid,
  RotateCcw,
  ScanFace,
} from 'lucide-react'
import { memo, useMemo } from 'react'
import { ZoomableImage } from '@/components/loupe/ZoomableImage'
import { DecisionDot, DECISION_ICON } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { applyCompareDraft, zoomTarget } from '@/hooks/use-workspace-keyboard'
import { useLargePreview } from '@/hooks/use-large-preview'
import { cn } from '@/lib/cn'
import type { FinalDecision } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, COMPARE_ROTATION, COMPARE_TOP_LIMIT, useWorkspaceStore } from '@/store/workspace-store'

const DECISION_ACTIVE_STYLE: Record<FinalDecision, string> = {
  rejected: 'bg-white/[0.14] text-rose-300 ring-1 ring-rose-400/40',
  toReview: 'bg-amber-400/20 text-amber-200 ring-1 ring-amber-400/40',
  alternative: 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/45',
  selected: 'bg-[#dfa24e] font-semibold text-[#16110b] shadow-sm',
}

const DECISION_RING_STYLE: Record<FinalDecision, string> = {
  selected: 'ring-2 ring-[#dfa24e] shadow-[0_0_20px_rgba(223,162,78,0.18)]',
  alternative: 'ring-2 ring-sky-400/75',
  toReview: 'ring-2 ring-amber-300/70',
  rejected: 'opacity-50 ring-1 ring-white/[0.08]',
}

const DOCK_BUCKET_ORDER: readonly FinalDecision[] = ['selected', 'alternative', 'toReview', 'rejected']

const Pane = memo(function Pane({
  id,
  index,
  best,
}: {
  id: string
  index: number
  best: boolean
}) {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const photo = useReviewStore((s) => s.photos[id])
  const zoom = useWorkspaceStore((s) => s.zoom)
  const setZoom = useWorkspaceStore((s) => s.setZoom)
  const draft = useWorkspaceStore((s) => s.draftDecisions[id])
  const setDraftDecision = useWorkspaceStore((s) => s.setDraftDecision)
  const url = useLargePreview(projectId, id)
  if (!photo) return null

  const effectiveDecision: FinalDecision = draft ?? photo.decision
  const modified = draft !== undefined && draft !== photo.decision
  // Omit duplicate/exactDuplicate icons inside the Similar Shots Compare view (redundant noise).
  const defects = (photo.assessment?.reasons ?? []).filter((r) => r !== 'duplicate' && r !== 'exactDuplicate')

  return (
    <div
      className={cn(
        'relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-2xl bg-[var(--loupe-bg)] transition-all duration-200',
        modified
          ? DECISION_RING_STYLE[effectiveDecision]
          : effectiveDecision === 'rejected'
            ? 'opacity-55 ring-1 ring-white/[0.06]'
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
          padding={14}
          label={photo.fileName}
        />
        <span
          title={t('compare.rotateKeyHint', { key: index + 1 })}
          className="pointer-events-none absolute left-3 top-3 flex size-6 items-center justify-center rounded-md bg-black/60 text-xs font-semibold text-white backdrop-blur-md"
        >
          {index + 1}
        </span>
        <div className="pointer-events-none absolute right-3 top-3 flex items-center gap-1.5">
          {best && (
            <span className="inline-flex h-6 items-center gap-1 rounded-full bg-white/15 px-2.5 text-[11px] font-medium text-[#f5d7a3] backdrop-blur-md">
              <Award className="size-3.5" aria-hidden />
              {t('compare.best')}
            </span>
          )}
          {modified && (
            <span className="inline-flex h-6 items-center gap-1.5 rounded-full bg-black/75 px-2.5 text-[11px] font-medium text-white ring-1 ring-white/15 backdrop-blur-md">
              <DecisionDot decision={effectiveDecision} user size={12} />
              <span>{t(`verdict.${effectiveDecision}`)}</span>
            </span>
          )}
        </div>
      </div>

      {/* Bottom control bar: filename + defects + explicit AI score + 4-tier selector */}
      <div className="flex h-12 shrink-0 items-center gap-2 border-t border-default-200/60 bg-background/85 px-3 backdrop-blur dark:border-white/[0.06]">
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
          role="radiogroup"
          aria-label={t('review.tabsLabel')}
          className="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-white/[0.05] p-0.5 ring-1 ring-white/[0.08]"
        >
          {COMPARE_ROTATION.map((tier) => {
            const active = effectiveDecision === tier
            const Icon = DECISION_ICON[tier]
            return (
              <button
                key={tier}
                type="button"
                role="radio"
                aria-checked={active}
                onClick={() => setDraftDecision(id, tier)}
                className={cn(
                  'focus-ring inline-flex h-7 items-center gap-1 rounded-full px-2 text-[11px] font-medium transition-all duration-150',
                  active ? DECISION_ACTIVE_STYLE[tier] : 'text-default-400 hover:bg-white/[0.07] hover:text-foreground',
                )}
              >
                <Icon className="size-3 shrink-0" aria-hidden />
                <span>{t(`verdict.${tier}`)}</span>
              </button>
            )
          })}
        </div>
      </div>
    </div>
  )
})

/**
 * 2–4 photos side by side with synced zoom/pan and per-photo 4-tier draft controls.
 * Keys 1–4 rotate each frame through 제외 -> 보류 -> 후보 -> 선택.
 * Selecting a category chip in the bottom dock filters its tray and enables Re-comparing that group.
 */
export function CompareView() {
  const t = useT()
  const compareMode = useWorkspaceStore((s) => s.compareMode)
  const fullIds = useWorkspaceStore((s) => s.compareFullIds)
  const topOnly = useWorkspaceStore((s) => s.compareTopOnly)
  const toggleTopOnly = useWorkspaceStore((s) => s.toggleCompareTopOnly)
  const ids = useWorkspaceStore((s) => s.compareIds)
  const page = useWorkspaceStore((s) => s.comparePage)
  const round = useWorkspaceStore((s) => s.compareRound)
  const draftDecisions = useWorkspaceStore((s) => s.draftDecisions)
  const activeBucket = useWorkspaceStore((s) => s.activeDraftBucket)
  const setActiveBucket = useWorkspaceStore((s) => s.setActiveDraftBucket)
  const recompareBucket = useWorkspaceStore((s) => s.recompareBucket)
  const setPage = useWorkspaceStore((s) => s.setComparePage)
  const resetCompareDraft = useWorkspaceStore((s) => s.resetCompareDraft)
  const zoom = useWorkspaceStore((s) => s.zoom)
  const setZoom = useWorkspaceStore((s) => s.setZoom)
  const close = useWorkspaceStore((s) => s.closeOverlay)
  const fromLoupe = useWorkspaceStore((s) => s.compareFrom === 'loupe')
  const photos = useReviewStore((s) => s.photos)
  const project = useReviewStore((s) => s.project)

  const pages = Math.max(1, Math.ceil(ids.length / COMPARE_PAGE_SIZE))
  const pageIds = ids.slice(page * COMPARE_PAGE_SIZE, page * COMPARE_PAGE_SIZE + COMPARE_PAGE_SIZE)
  const bestId = useMemo(
    () => ids.reduce<string | null>((best, id) => ((photos[id]?.assessment?.score ?? -1) > (best ? (photos[best]?.assessment?.score ?? -1) : -1) ? id : best), null),
    [ids, photos],
  )
  const cols = pageIds.length === 3 ? 'grid-cols-3' : 'grid-cols-2'
  const rows = pageIds.length === 4 ? 'grid-rows-2' : 'grid-rows-1'
  const hasFace = pageIds.some((id) => (photos[id]?.faces.length ?? 0) > 0)
  const isFinalRound = ids.length <= COMPARE_PAGE_SIZE && round > 1

  const bucketMap = useMemo(() => {
    const map: Record<FinalDecision, string[]> = {
      selected: [],
      alternative: [],
      toReview: [],
      rejected: [],
    }
    for (const id of ids) {
      const p = photos[id]
      if (!p) continue
      const eff = draftDecisions[id] ?? p.decision
      map[eff].push(id)
    }
    return map
  }, [ids, photos, draftDecisions])

  const changedCount = useMemo(() => {
    let n = 0
    for (const [id, next] of Object.entries(draftDecisions)) {
      if (photos[id] && photos[id].decision !== next) n += 1
    }
    return n
  }, [draftDecisions, photos])

  const activeBucketIds = bucketMap[activeBucket]

  const jumpToPhoto = (photoId: string) => {
    const idx = ids.indexOf(photoId)
    if (idx >= 0) setPage(Math.floor(idx / COMPARE_PAGE_SIZE))
  }

  const toggleFaceZoom = () => {
    if (zoom.active) {
      setZoom({ active: false })
      return
    }
    const targetId = pageIds.find((id) => (photos[id]?.faces.length ?? 0) > 0) ?? pageIds[0] ?? null
    setZoom({ active: true, ...zoomTarget(targetId) })
  }

  const title =
    compareMode === 'promote'
      ? t('selo.worldcup.promoteTitle')
      : compareMode === 'trim'
        ? t('selo.worldcup.trimTitle', { target: formatNumber(project?.targetCount ?? 0) })
        : t('compare.title')

  return (
    <div className="flex min-h-0 flex-1 flex-col animate-fade-in">
      <div className="flex h-12 shrink-0 items-center gap-2.5 border-b border-default-200/60 px-3 dark:border-white/[0.06]">
        <Button
          size="sm"
          variant="light"
          radius="lg"
          className="h-8 min-w-0 gap-1.5 px-2.5 text-[13px] text-default-500"
          startContent={fromLoupe ? <ImageIcon className="size-3.5" /> : <LayoutGrid className="size-3.5" />}
          onPress={close}
          title={`${fromLoupe ? t('compare.backToLoupe') : t('loupe.backToGrid')} (Esc)`}
        >
          {fromLoupe ? t('compare.backToLoupe') : t('loupe.backToGrid')}
        </Button>

        <div className="flex items-center gap-2">
          {compareMode !== 'burst' && <Columns2 className="size-4 text-[#dfa24e]" aria-hidden />}
          <h2 className="text-[13px] font-semibold text-foreground">{title}</h2>
          <span className="rounded-full bg-white/[0.07] px-2.5 py-0.5 text-[11px] font-medium text-default-300 ring-1 ring-white/[0.08]">
            {isFinalRound ? t('compare.finalRound') : t('compare.roundLabel', { round: formatNumber(round) })}
          </span>
          <span className="text-xs text-default-400">{t('common.photos', { count: ids.length })}</span>
        </div>

        {compareMode === 'burst' && fullIds.length > COMPARE_TOP_LIMIT && round === 1 && (
          <button
            type="button"
            onClick={toggleTopOnly}
            className={cn(
              'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-colors',
              topOnly
                ? 'bg-white/[0.05] text-default-300 ring-white/[0.1] hover:bg-white/[0.1]'
                : 'bg-[#dfa24e]/20 text-[#f5d7a3] ring-[#dfa24e]/50',
            )}
          >
            {topOnly
              ? t('compare.showAllPool', { count: formatNumber(fullIds.length) })
              : t('compare.showTopPool', { count: formatNumber(COMPARE_TOP_LIMIT) })}
          </button>
        )}

        {hasFace && (
          <button
            type="button"
            aria-pressed={zoom.active}
            onClick={toggleFaceZoom}
            className={cn(
              'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-colors',
              zoom.active
                ? 'bg-white text-[#141414] ring-white'
                : 'bg-white/[0.04] text-default-400 ring-white/[0.08] hover:bg-white/[0.08] hover:text-foreground',
            )}
          >
            <ScanFace className="size-3.5" aria-hidden />
            {t('selo.worldcup.faceZoom')}
          </button>
        )}

        <p className="mx-auto hidden text-xs text-default-400 xl:block">{t('compare.hint')}</p>

        {pages > 1 && (
          <div className="ml-auto flex items-center gap-1">
            <Button isIconOnly size="sm" variant="light" radius="full" isDisabled={page === 0} onPress={() => setPage(page - 1)} aria-label={t('loupe.previous')}>
              <ChevronLeft className="size-4" />
            </Button>
            <span className="tabular text-xs text-default-500">
              {page * COMPARE_PAGE_SIZE + 1}–{Math.min((page + 1) * COMPARE_PAGE_SIZE, ids.length)} / {ids.length}
            </span>
            <Button isIconOnly size="sm" variant="light" radius="full" isDisabled={page >= pages - 1} onPress={() => setPage(page + 1)} aria-label={t('loupe.next')}>
              <ChevronRight className="size-4" />
            </Button>
          </div>
        )}
      </div>

      <div className={cn('grid min-h-0 flex-1 gap-2.5 p-3', cols, rows)}>
        {pageIds.map((id, i) => (
          <Pane key={id} id={id} index={i} best={id === bestId} />
        ))}
      </div>

      {/* Bottom dock: 4-tier category buckets + thumbnail strip of active bucket + Re-compare & Apply */}
      <div className="shrink-0 border-t border-white/[0.07] bg-[#141414]/95 px-4 py-2.5 backdrop-blur-xl">
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex shrink-0 items-center gap-1 rounded-full bg-white/[0.04] p-1 ring-1 ring-white/[0.07]" role="tablist" aria-label={t('review.tabsLabel')}>
            {DOCK_BUCKET_ORDER.map((bucket) => {
              const active = activeBucket === bucket
              const count = bucketMap[bucket].length
              return (
                <button
                  key={bucket}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setActiveBucket(bucket)}
                  className={cn(
                    'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium transition-all duration-150',
                    active ? DECISION_ACTIVE_STYLE[bucket] : 'text-default-400 hover:bg-white/[0.07] hover:text-foreground',
                  )}
                >
                  <DecisionDot decision={bucket} user={active} size={12} className={active && bucket === 'selected' ? 'text-[#16110b]' : undefined} />
                  <span>{t(`verdict.${bucket}`)}</span>
                  <span className={cn('tabular rounded-full px-1.5 py-px text-[10px] font-semibold', active ? 'bg-black/20' : 'bg-white/[0.06]')}>
                    {formatNumber(count)}
                  </span>
                </button>
              )
            })}
          </div>

          <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto py-0.5">
            <AnimatePresence initial={false}>
              {activeBucketIds.slice(0, 14).map((id) => {
                const p = photos[id]
                if (!p) return null
                const onCurrentPage = pageIds.includes(id)
                return (
                  <motion.button
                    key={id}
                    layout
                    type="button"
                    initial={{ opacity: 0, scale: 0.65, y: -12 }}
                    animate={{ opacity: 1, scale: 1, y: 0 }}
                    exit={{ opacity: 0, scale: 0.65, y: 8 }}
                    transition={{ type: 'spring', stiffness: 420, damping: 28 }}
                    onClick={() => jumpToPhoto(id)}
                    title={p.fileName}
                    className={cn(
                      'relative h-9 w-9 shrink-0 overflow-hidden rounded-lg bg-black/50 transition-transform hover:scale-105',
                      onCurrentPage ? 'ring-2 ring-[#dfa24e]' : 'ring-1 ring-white/15 opacity-80 hover:opacity-100',
                    )}
                  >
                    {p.thumbUrl && <img src={p.thumbUrl} alt="" className="h-full w-full object-cover" />}
                  </motion.button>
                )
              })}
            </AnimatePresence>
            {activeBucketIds.length > 14 && (
              <span className="shrink-0 text-[11px] font-medium text-default-400">+{formatNumber(activeBucketIds.length - 14)}</span>
            )}
            {activeBucketIds.length === 0 && (
              <span className="truncate text-xs text-default-500">{t('compare.bucketEmpty', { label: t(`verdict.${activeBucket}`) })}</span>
            )}
          </div>

          <div className="ml-auto flex shrink-0 items-center gap-1.5">
            {(changedCount > 0 || round > 1) && (
              <Button
                size="sm"
                variant="light"
                radius="full"
                className="h-8 px-2.5 text-xs text-default-400 hover:text-foreground"
                startContent={<RotateCcw className="size-3.5" />}
                onPress={resetCompareDraft}
              >
                {t('compare.resetDraft')}
              </Button>
            )}

            <Button
              size="sm"
              radius="full"
              variant="flat"
              isDisabled={activeBucketIds.length < 2 || (activeBucketIds.length === ids.length && round > 1)}
              className="h-8 bg-white/[0.07] px-3 text-xs font-medium text-foreground ring-1 ring-white/[0.1] hover:bg-white/[0.12] disabled:opacity-35"
              startContent={<Layers className="size-3.5 text-[#dfa24e]" />}
              onPress={() => recompareBucket(activeBucketIds)}
            >
              {t('compare.recompareBucket', { label: t(`verdict.${activeBucket}`), count: formatNumber(activeBucketIds.length) })}
            </Button>

            <Button
              size="sm"
              radius="full"
              isDisabled={changedCount === 0}
              className="btn-brand h-8 px-4 text-xs font-semibold disabled:opacity-35"
              startContent={<CheckCircle2 className="size-3.5" />}
              onPress={() => void applyCompareDraft()}
            >
              {changedCount > 0 ? t('compare.applyChangesCount', { count: formatNumber(changedCount) }) : t('compare.applyChanges')}
            </Button>

            <Button size="sm" variant="light" radius="full" className="h-8 px-3 text-xs text-default-400 hover:text-foreground" onPress={close}>
              {t('common.cancel')}
            </Button>
          </div>
        </div>
      </div>
    </div>
  )
}
