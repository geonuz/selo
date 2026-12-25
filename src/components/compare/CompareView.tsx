import { Button, Modal, ModalBody, ModalContent, ModalFooter, ModalHeader } from '@heroui/react'
import {
  ArrowLeft,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Columns2,
  ImageIcon,
  Layers,
  LayoutGrid,
  MinusCircle,
  RotateCcw,
  ScanFace,
} from 'lucide-react'
import { useCallback, useMemo, useState } from 'react'
import { Inspector } from '@/components/loupe/Inspector'
import { DecisionDot } from '@/components/ui/Decision'
import { applyCompareDraft, decideComparePage, requestCloseCompare, zoomTarget } from '@/hooks/use-workspace-keyboard'
import { useLargePreview, usePreloadLargePreviews, usePreparePreviews } from '@/hooks/use-large-preview'
import { cn } from '@/lib/cn'
import type { FaceView, FinalDecision } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, comparePageOf, useWorkspaceStore } from '@/store/workspace-store'
import { ComparePane, DECISION_ACTIVE_STYLE } from './ComparePane'

const DOCK_BUCKET_ORDER: readonly FinalDecision[] = ['selected', 'alternative', 'toReview', 'rejected']

export function CompareView() {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const bucket = useWorkspaceStore((s) => s.compareBucket)
  const ids = useWorkspaceStore((s) => s.compareIds)
  const index = useWorkspaceStore((s) => s.compareIndex)
  const page = comparePageOf(index)
  const solo = useWorkspaceStore((s) => s.compareSolo)
  const setSolo = useWorkspaceStore((s) => s.setCompareSolo)
  const setIndex = useWorkspaceStore((s) => s.setCompareIndex)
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
  usePreparePreviews(projectId, useMemo(() => ids.slice(page * COMPARE_PAGE_SIZE, (page + 10) * COMPARE_PAGE_SIZE), [ids, page]))

  const soloId = solo ? ids[index] : undefined
  const soloPhoto = soloId ? photos[soloId] : undefined
  const soloUrl = useLargePreview(projectId, soloId ?? null)
  const [hoverFace, setHoverFace] = useState<number | null>(null)
  const focusFace = useCallback(
    (face: FaceView) => setZoom({ active: true, x: face.bbox.x + face.bbox.w / 2, y: face.bbox.y + face.bbox.h / 2 }),
    [setZoom],
  )

  const bestId = useMemo(
    () => ids.reduce<string | null>((best, id) => ((photos[id]?.assessment?.score ?? -1) > (best ? (photos[best]?.assessment?.score ?? -1) : -1) ? id : best), null),
    [ids, photos],
  )
  const cols = soloPhoto ? 'grid-cols-1' : pageIds.length === 3 ? 'grid-cols-3' : 'grid-cols-2'
  const rows = !soloPhoto && pageIds.length === 4 ? 'grid-rows-2' : 'grid-rows-1'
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
    if (idx >= 0) setIndex(idx)
  }

  const faceTarget = useMemo(() => {
    const hasFaces = (id: string | undefined) => id !== undefined && (photos[id]?.faces.length ?? 0) > 0
    return zoomTarget((hasFaces(ids[index]) ? ids[index] : pageIds.find(hasFaces)) ?? null)
  }, [ids, index, pageIds, photos])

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

  const target = project?.targetCount ?? 0
  const modeTitle = bucket
    ? `${t('selo.worldcup.title', { label: t(`verdict.${bucket}`) })}${bucket === 'selected' && target > 0 ? ` · ${t('selo.worldcup.target', { target: formatNumber(target) })}` : ''}`
    : null

  const backLabel = solo ? t('compare.backToCompare') : fromLoupe ? t('compare.backToLoupe') : t('loupe.backToGrid')

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-12 shrink-0 items-center gap-2.5 border-b border-default-200/60 px-3 dark:border-white/[0.06]">
        <Button
          size="sm"
          variant="light"
          radius="lg"
          className="h-8 min-w-0 gap-1.5 px-2.5 text-[13px] text-default-500"
          startContent={solo ? <ArrowLeft className="size-3.5" /> : fromLoupe ? <ImageIcon className="size-3.5" /> : <LayoutGrid className="size-3.5" />}
          onPress={solo ? () => setSolo(false) : requestCloseCompare}
          title={`${backLabel} (Esc)`}
        >
          {backLabel}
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

        {!solo && (
          <button
            type="button"
            aria-keyshortcuts="Shift+Q"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => decideComparePage('rejected')}
            className="focus-ring inline-flex h-7 shrink-0 items-center gap-1.5 rounded-full bg-white/[0.04] px-2.5 text-xs font-medium text-default-400 ring-1 ring-white/[0.08] transition-colors hover:bg-rose-500/20 hover:text-rose-300"
          >
            <MinusCircle className="size-3.5" aria-hidden />
            {t('compare.rejectPage', { count: pageIds.length })}
            <kbd aria-hidden className="font-sans text-[10px] opacity-60">Shift Q</kbd>
          </button>
        )}

        <p className="mx-auto hidden min-w-0 truncate text-xs text-default-400 xl:block">{t(solo ? 'compare.soloHint' : 'compare.hint')}</p>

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

      <div className="flex min-h-0 flex-1">
        <div className={cn('grid min-h-0 min-w-0 flex-1 gap-2.5 p-3', cols, rows)}>
          {(soloId ? [soloId] : pageIds).map((id, i) => (
            <ComparePane
              key={id}
              id={id}
              index={soloId ? index : page * COMPARE_PAGE_SIZE + i}
              best={id === bestId}
              highlight={soloId ? hoverFace : null}
            />
          ))}
        </div>
        {soloPhoto && <Inspector photo={soloPhoto} previewUrl={soloUrl} onHoverFace={setHoverFace} onFocusFace={focusFace} inCompare />}
      </div>

      <div className="shrink-0 border-t border-white/[0.07] bg-[#141414] px-4 py-2.5">
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex shrink-0 items-center gap-1 rounded-full bg-white/[0.04] p-1 ring-1 ring-white/[0.07]" role="group" aria-label={t('review.tabsLabel')}>
            {DOCK_BUCKET_ORDER.map((bucket) => {
              const active = activeBucket === bucket
              const count = bucketMap[bucket].length
              return (
                <button
                  key={bucket}
                  type="button"
                  aria-pressed={active}
                  onMouseDown={(e) => e.preventDefault()}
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
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => jumpToPhoto(id)}
                  title={p.fileName}
                  className={cn(
                    'relative h-9 w-9 shrink-0 overflow-hidden rounded-lg bg-black/50 transition-transform duration-100 hover:scale-105',
                    id === ids[index] ? 'ring-2 ring-white' : onCurrentPage ? 'ring-2 ring-[#dfa24e]' : 'ring-1 ring-white/15 opacity-80 hover:opacity-100',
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
