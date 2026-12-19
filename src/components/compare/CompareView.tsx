import { Button, Modal, ModalBody, ModalContent, ModalFooter, ModalHeader } from '@heroui/react'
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
import { memo, useCallback, useEffect, useMemo, useRef, useState, type MutableRefObject, type PointerEvent as ReactPointerEvent } from 'react'
import { ZoomableImage } from '@/components/loupe/ZoomableImage'
import { DecisionDot, DECISION_ICON } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { applyCompareDraft, pickCompareWinner, requestCloseCompare, zoomTarget } from '@/hooks/use-workspace-keyboard'
import { useLargePreview, usePreloadLargePreviews } from '@/hooks/use-large-preview'
import { cn } from '@/lib/cn'
import type { FinalDecision } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { isTypingTarget } from '@/lib/review/keyboard'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, COMPARE_ROTATION, useWorkspaceStore } from '@/store/workspace-store'
import { CROSS_DEADZONE, RadialMarkMenu, resolveCrossDirection, type CrossMenuSession } from './RadialMarkMenu'

const DECISION_ACTIVE_STYLE: Record<FinalDecision, string> = {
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

const DOCK_BUCKET_ORDER: readonly FinalDecision[] = ['selected', 'alternative', 'toReview', 'rejected']
const HOLD_DELAY_MS = 140

function digitFromEvent(e: KeyboardEvent): number | null {
  const m = /^(?:Digit|Numpad)(\d)$/.exec(e.code)
  if (m) return Number(m[1])
  return /^\d$/.test(e.key) ? Number(e.key) : null
}

function clampMenuCenter(x: number, y: number): { centerX: number; centerY: number } {
  const padX = 140
  const padY = 120
  const w = typeof window !== 'undefined' ? window.innerWidth : 1280
  const h = typeof window !== 'undefined' ? window.innerHeight : 800
  return {
    centerX: Math.min(Math.max(padX, x), Math.max(padX, w - padX)),
    centerY: Math.min(Math.max(padY, y), Math.max(padY, h - padY)),
  }
}

const Pane = memo(function Pane({
  id,
  index,
  best,
  onBadgePointerDown,
}: {
  id: string
  index: number
  best: boolean
  onBadgePointerDown: (index: number, photoId: string, e: ReactPointerEvent<HTMLButtonElement>) => void
}) {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const photo = useReviewStore((s) => s.photos[id])
  const zoom = useWorkspaceStore((s) => s.zoom)
  const setZoom = useWorkspaceStore((s) => s.setZoom)
  const draft = useWorkspaceStore((s) => s.draftDecisions?.[id])
  const setDraftDecision = useWorkspaceStore((s) => s.setDraftDecision)
  const url = useLargePreview(projectId, id)
  if (!photo) return null

  const effectiveDecision: FinalDecision = draft ?? photo.decision
  const modified = draft !== undefined && draft !== photo.decision
  // Omit duplicate/exactDuplicate icons inside Similar Shots Compare (redundant noise).
  const defects = (photo.assessment?.reasons ?? []).filter((r) => r !== 'duplicate' && r !== 'exactDuplicate')

  return (
    <div
      className={cn(
        'relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-2xl bg-[var(--loupe-bg)] transition-shadow duration-150',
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
          padding={14}
          label={photo.fileName}
        />
        <button
          type="button"
          onPointerDown={(e) => onBadgePointerDown(index, id, e)}
          title={t('compare.rotateKeyHint', { key: index + 1 })}
          className="focus-ring absolute left-3 top-3 flex size-7 cursor-pointer items-center justify-center rounded-lg bg-black/75 text-xs font-bold text-white ring-1 ring-white/20 transition-colors hover:bg-[#dfa24e] hover:text-[#16110b] hover:ring-[#dfa24e]"
        >
          {index + 1}
        </button>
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

      {/* Bottom control bar: filename + defects + explicit AI score + 4-tier selector */}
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
                  'focus-ring inline-flex h-7 items-center gap-1 rounded-full px-2 text-[11px] font-medium transition-colors duration-100',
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
 * 2–4 photos side by side with synced click/wheel/keyboard zoom, pan, per-photo 4-tier
 * draft controls, and a 4-way cross radial marking menu when holding keys 1–4 or pane badges.
 */
export function CompareView() {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const compareMode = useWorkspaceStore((s) => s.compareMode)
  const ids = useWorkspaceStore((s) => s.compareIds)
  const page = useWorkspaceStore((s) => s.comparePage)
  const round = useWorkspaceStore((s) => s.compareRound)
  const draftDecisions = useWorkspaceStore((s) => s.draftDecisions) ?? {}
  const activeBucket = useWorkspaceStore((s) => s.activeDraftBucket) ?? 'selected'
  const setActiveBucket = useWorkspaceStore((s) => s.setActiveDraftBucket)
  const exitPrompt = useWorkspaceStore((s) => s.compareExitPrompt)
  const setExitPrompt = useWorkspaceStore((s) => s.setCompareExitPrompt)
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
  const pageIds = useMemo(
    () => ids.slice(page * COMPARE_PAGE_SIZE, page * COMPARE_PAGE_SIZE + COMPARE_PAGE_SIZE),
    [ids, page],
  )
  const preloadIds = useMemo(() => {
    const nextStart = (page + 1) * COMPARE_PAGE_SIZE
    const prevStart = (page - 1) * COMPARE_PAGE_SIZE
    const next = nextStart < ids.length ? ids.slice(nextStart, nextStart + COMPARE_PAGE_SIZE) : []
    const prev = page > 0 ? ids.slice(prevStart, prevStart + COMPARE_PAGE_SIZE) : []
    return [...next, ...prev]
  }, [ids, page])
  usePreloadLargePreviews(projectId, preloadIds)

  // Isolated ref to trigger pointer-based radial sessions inside `CompareRadialOverlay`
  // without re-rendering CompareView's 4 panes & dock thumbnails on every `pointermove`.
  const startPointerCrossRef = useRef<((index: number, photoId: string, x: number, y: number) => void) | null>(null)

  const handleBadgePointerDown = useCallback(
    (index: number, photoId: string, e: ReactPointerEvent<HTMLButtonElement>) => {
      if (e.button !== 0) return
      e.stopPropagation()
      e.preventDefault()
      startPointerCrossRef.current?.(index, photoId, e.clientX, e.clientY)
    },
    [],
  )

  const bestId = useMemo(
    () => ids.reduce<string | null>((best, id) => ((photos[id]?.assessment?.score ?? -1) > (best ? (photos[best]?.assessment?.score ?? -1) : -1) ? id : best), null),
    [ids, photos],
  )
  const cols = pageIds.length === 3 ? 'grid-cols-3' : 'grid-cols-2'
  const rows = pageIds.length === 4 ? 'grid-rows-2' : 'grid-rows-1'
  const hasFace = pageIds.some((id) => (photos[id]?.faces.length ?? 0) > 0)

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

  const activeBucketIds = bucketMap[activeBucket] ?? []

  const jumpToPhoto = (photoId: string) => {
    const idx = ids.indexOf(photoId)
    if (idx >= 0) setPage(Math.floor(idx / COMPARE_PAGE_SIZE))
  }

  const faceTarget = useMemo(() => {
    const targetId = pageIds.find((id) => (photos[id]?.faces.length ?? 0) > 0) ?? pageIds[0] ?? null
    return zoomTarget(targetId)
  }, [pageIds, photos])

  const isFaceSynced =
    zoom.active &&
    Math.abs((zoom.level ?? 1) - 1) < 0.02 &&
    Math.abs(zoom.x - faceTarget.x) < 0.015 &&
    Math.abs(zoom.y - faceTarget.y) < 0.015

  const toggleFaceZoom = () => {
    if (isFaceSynced) {
      setZoom({ active: false })
      return
    }
    setZoom({ active: true, level: 1, ...faceTarget })
  }

  const modeTitle =
    compareMode === 'promote'
      ? t('selo.worldcup.promoteTitle')
      : compareMode === 'trim'
        ? t('selo.worldcup.trimTitle', { target: formatNumber(project?.targetCount ?? 0) })
        : null

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-12 shrink-0 items-center gap-2.5 border-b border-default-200/60 px-3 dark:border-white/[0.06]">
        <Button
          size="sm"
          variant="light"
          radius="lg"
          className="h-8 min-w-0 gap-1.5 px-2.5 text-[13px] text-default-500"
          startContent={fromLoupe ? <ImageIcon className="size-3.5" /> : <LayoutGrid className="size-3.5" />}
          onPress={requestCloseCompare}
          title={`${fromLoupe ? t('compare.backToLoupe') : t('loupe.backToGrid')} (Esc)`}
        >
          {fromLoupe ? t('compare.backToLoupe') : t('loupe.backToGrid')}
        </Button>

        <div className="flex items-center gap-2">
          {modeTitle && (
            <>
              <Columns2 className="size-4 text-[#dfa24e]" aria-hidden />
              <h2 className="text-[13px] font-semibold text-foreground">{modeTitle}</h2>
            </>
          )}
          <span className="tabular text-xs font-medium text-default-400">{t('common.photos', { count: ids.length })}</span>
        </div>

        {hasFace && (
          <button
            type="button"
            aria-pressed={isFaceSynced}
            onClick={toggleFaceZoom}
            className={cn(
              'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-colors',
              isFaceSynced
                ? 'bg-white text-[#141414] ring-white'
                : 'bg-white/[0.04] text-default-400 ring-white/[0.08] hover:bg-white/[0.08] hover:text-foreground',
            )}
          >
            <ScanFace className="size-3.5" aria-hidden />
            {t('selo.worldcup.faceZoom')}
          </button>
        )}

        {zoom.active && (
          <button
            type="button"
            onClick={() => setZoom({ active: false })}
            title={t('loupe.fit')}
            className="focus-ring tabular inline-flex h-7 items-center rounded-full bg-white/[0.08] px-2.5 text-xs font-semibold text-foreground ring-1 ring-white/15 hover:bg-white/[0.14]"
          >
            {Math.round((zoom.level ?? 1) * 100)}%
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
          <Pane key={id} id={id} index={i} best={id === bestId} onBadgePointerDown={handleBadgePointerDown} />
        ))}
      </div>

      {/* Bottom dock: 4-tier category buckets + thumbnail strip of active bucket + Re-compare & Apply */}
      <div className="shrink-0 border-t border-white/[0.07] bg-[#141414] px-4 py-2.5">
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
                    'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium transition-colors duration-100',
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
            {activeBucketIds.slice(0, 14).map((id) => {
              const p = photos[id]
              if (!p) return null
              const onCurrentPage = pageIds.includes(id)
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => jumpToPhoto(id)}
                  title={p.fileName}
                  className={cn(
                    'relative h-9 w-9 shrink-0 overflow-hidden rounded-lg bg-black/50 transition-transform duration-100 hover:scale-105',
                    onCurrentPage ? 'ring-2 ring-[#dfa24e]' : 'ring-1 ring-white/15 opacity-80 hover:opacity-100',
                  )}
                >
                  {p.thumbUrl && <img src={p.thumbUrl} alt="" loading="eager" decoding="async" draggable={false} className="h-full w-full object-cover" />}
                </button>
              )
            })}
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

            <Button size="sm" variant="light" radius="full" className="h-8 px-3 text-xs text-default-400 hover:text-foreground" onPress={requestCloseCompare}>
              {t('common.cancel')}
            </Button>
          </div>
        </div>
      </div>

      <CompareRadialOverlay pageIds={pageIds} startPointerRef={startPointerCrossRef} />

      <Modal
        isOpen={exitPrompt}
        onClose={() => setExitPrompt(false)}
        size="sm"
        radius="lg"
        backdrop="opaque"
        classNames={{ base: 'glass-strong rounded-[24px] text-foreground', backdrop: 'bg-black/60' }}
      >
        <ModalContent>
          <ModalHeader className="pb-1 text-base font-semibold">{t('compare.unsavedTitle')}</ModalHeader>
          <ModalBody>
            <p className="text-sm leading-relaxed text-default-500">
              {t('compare.unsavedBody', { count: formatNumber(changedCount) })}
            </p>
          </ModalBody>
          <ModalFooter className="flex-wrap gap-1.5">
            <Button size="sm" variant="light" radius="full" onPress={() => setExitPrompt(false)}>
              {t('compare.unsavedKeep')}
            </Button>
            <Button size="sm" color="danger" variant="flat" radius="full" onPress={close}>
              {t('compare.unsavedDiscard')}
            </Button>
            <Button size="sm" radius="full" className="btn-brand font-semibold" onPress={() => void applyCompareDraft()}>
              {t('compare.unsavedApply')}
            </Button>
          </ModalFooter>
        </ModalContent>
      </Modal>
    </div>
  )
}

/**
 * Isolated controller for the 4-way cross radial menu (keyboard `1`–`4` hold or
 * pane badge press-and-hold). Keeping pointer-move state here ensures CompareView's
 * 4 high-res panes and dock thumbnails never re-render while dragging.
 */
function CompareRadialOverlay({
  pageIds,
  startPointerRef,
}: {
  pageIds: string[]
  startPointerRef: MutableRefObject<((index: number, photoId: string, x: number, y: number) => void) | null>
}) {
  const [crossSession, setCrossSession] = useState<CrossMenuSession | null>(null)
  const sessionRef = useRef<(CrossMenuSession & { trigger: 'key' | 'pointer'; digit?: number }) | null>(null)
  const holdTimerRef = useRef<number | undefined>(undefined)
  const lastMouseRef = useRef({
    x: typeof window !== 'undefined' ? window.innerWidth / 2 : 640,
    y: typeof window !== 'undefined' ? window.innerHeight / 2 : 400,
  })
  const pageIdsRef = useRef(pageIds)
  pageIdsRef.current = pageIds

  const clearCrossSession = useCallback(() => {
    window.clearTimeout(holdTimerRef.current)
    sessionRef.current = null
    setCrossSession(null)
  }, [])

  const startCrossSession = useCallback(
    (index: number, photoId: string, originX: number, originY: number, trigger: 'key' | 'pointer', digit?: number) => {
      window.clearTimeout(holdTimerRef.current)
      const { centerX, centerY } = clampMenuCenter(originX, originY)
      const next: CrossMenuSession & { trigger: 'key' | 'pointer'; digit?: number } = {
        index,
        photoId,
        originX,
        originY,
        centerX,
        centerY,
        dx: 0,
        dy: 0,
        visible: false,
        trigger,
        digit,
      }
      sessionRef.current = next
      setCrossSession(next)
      holdTimerRef.current = window.setTimeout(() => {
        const cur = sessionRef.current
        if (!cur || cur.photoId !== photoId) return
        cur.visible = true
        setCrossSession({ ...cur })
      }, HOLD_DELAY_MS)
    },
    [],
  )

  const commitCrossSession = useCallback(() => {
    const cur = sessionRef.current
    if (!cur) return
    clearCrossSession()
    if (cur.visible) {
      const chosen = resolveCrossDirection(cur.dx, cur.dy)
      if (chosen) useWorkspaceStore.getState().setDraftDecision(cur.photoId, chosen)
    } else {
      pickCompareWinner(cur.index)
    }
  }, [clearCrossSession])

  useEffect(() => {
    startPointerRef.current = (index, photoId, x, y) => {
      lastMouseRef.current = { x, y }
      startCrossSession(index, photoId, x, y, 'pointer')
    }
    return () => {
      startPointerRef.current = null
    }
  }, [startCrossSession, startPointerRef])

  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      lastMouseRef.current = { x: e.clientX, y: e.clientY }
      const cur = sessionRef.current
      if (!cur) return
      if (!cur.visible) {
        const dragDist = Math.hypot(e.clientX - cur.originX, e.clientY - cur.originY)
        if (dragDist >= CROSS_DEADZONE) {
          window.clearTimeout(holdTimerRef.current)
          cur.visible = true
          cur.dx = e.clientX - cur.centerX
          cur.dy = e.clientY - cur.centerY
          setCrossSession({ ...cur })
        }
        return
      }
      cur.dx = e.clientX - cur.centerX
      cur.dy = e.clientY - cur.centerY
      setCrossSession({ ...cur })
    }

    const onPointerUp = () => {
      if (sessionRef.current?.trigger === 'pointer') {
        commitCrossSession()
      }
    }

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return
      if (useAppStore.getState().dialog || useWorkspaceStore.getState().compareExitPrompt) return
      if (isTypingTarget(e.target)) return
      const digit = digitFromEvent(e)
      if (digit === null || digit < 1 || digit > 4) return
      const photoId = pageIdsRef.current[digit - 1]
      if (!photoId) return
      e.preventDefault()
      const { x, y } = lastMouseRef.current
      startCrossSession(digit - 1, photoId, x, y, 'key', digit)
    }

    const onKeyUp = (e: KeyboardEvent) => {
      const cur = sessionRef.current
      if (!cur || cur.trigger !== 'key') return
      const digit = digitFromEvent(e)
      if (digit === cur.digit) {
        e.preventDefault()
        commitCrossSession()
      }
    }

    const onBlur = () => clearCrossSession()

    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', onPointerUp)
    window.addEventListener('pointercancel', onBlur)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('keyup', onKeyUp)
    window.addEventListener('blur', onBlur)
    return () => {
      window.clearTimeout(holdTimerRef.current)
      window.removeEventListener('pointermove', onPointerMove)
      window.removeEventListener('pointerup', onPointerUp)
      window.removeEventListener('pointercancel', onBlur)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('keyup', onKeyUp)
      window.removeEventListener('blur', onBlur)
    }
  }, [clearCrossSession, commitCrossSession, startCrossSession])

  if (!crossSession) return null
  const currentDecision: FinalDecision =
    useWorkspaceStore.getState().draftDecisions[crossSession.photoId] ??
    useReviewStore.getState().photos[crossSession.photoId]?.decision ??
    'toReview'

  return <RadialMarkMenu session={crossSession} currentDecision={currentDecision} />
}
