import { Button } from '@heroui/react'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Award,
  Bookmark,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Columns2,
  ImageIcon,
  Layers,
  LayoutGrid,
  Link2,
  MinusCircle,
  Plus,
  RotateCcw,
  ScanFace,
  X,
} from 'lucide-react'
import { memo, useMemo } from 'react'
import { ZoomableImage } from '@/components/loupe/ZoomableImage'
import { DecisionDot, DECISION_TEXT } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { applyCompareDraft, pickCompareWinner, zoomTarget } from '@/hooks/use-workspace-keyboard'
import { useLargePreview } from '@/hooks/use-large-preview'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, COMPARE_TOP_LIMIT, useWorkspaceStore } from '@/store/workspace-store'

const Pane = memo(function Pane({
  id,
  index,
  best,
  draftState,
}: {
  id: string
  index: number
  best: boolean
  draftState: 'winner' | 'eliminated' | 'none'
}) {
  const t = useT()
  const projectId = useReviewStore((s) => s.projectId)
  const photo = useReviewStore((s) => s.photos[id])
  const zoom = useWorkspaceStore((s) => s.zoom)
  const setZoom = useWorkspaceStore((s) => s.setZoom)
  const toggleCompareWinner = useWorkspaceStore((s) => s.toggleCompareWinner)
  const url = useLargePreview(projectId, id)
  if (!photo) return null
  const reasons = photo.assessment?.reasons ?? []

  return (
    <div
      className={cn(
        'relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-2xl bg-[var(--loupe-bg)] transition-all duration-200',
        draftState === 'winner'
          ? 'ring-2 ring-[#dfa24e] shadow-[0_0_24px_rgba(223,162,78,0.2)]'
          : draftState === 'eliminated'
            ? 'opacity-45 ring-1 ring-white/[0.06]'
            : best
              ? 'ring-2 ring-[#b87725]/60 dark:ring-[#f0ca8e]/55'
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
        <span className="pointer-events-none absolute left-3 top-3 flex size-6 items-center justify-center rounded-md bg-black/55 text-xs font-semibold text-white backdrop-blur-md">
          {index + 1}
        </span>
        <div className="pointer-events-none absolute right-3 top-3 flex items-center gap-1.5">
          {draftState === 'winner' && (
            <span className="inline-flex h-6 items-center gap-1 rounded-full bg-[#dfa24e] px-2.5 text-[11px] font-semibold text-[#16110b] shadow-lg shadow-black/30">
              <CheckCircle2 className="size-3.5" aria-hidden />
              {t('compare.draftWinnerBadge')}
            </span>
          )}
          {draftState === 'eliminated' && (
            <span className="inline-flex h-6 items-center gap-1 rounded-full bg-black/75 px-2.5 text-[11px] font-medium text-white/70 backdrop-blur-md">
              <MinusCircle className="size-3" aria-hidden />
              {t('compare.draftOutBadge')}
            </span>
          )}
          {best && draftState !== 'winner' && (
            <span className="inline-flex h-6 items-center gap-1 rounded-full bg-white/15 px-2.5 text-[11px] font-semibold text-[#f5d7a3] backdrop-blur-md">
              <Award className="size-3.5" aria-hidden />
              {t('compare.best')}
            </span>
          )}
        </div>
      </div>

      <div className="flex h-12 shrink-0 items-center gap-2 border-t border-default-200/60 bg-background/80 px-3 backdrop-blur dark:border-white/[0.06]">
        <DecisionDot decision={photo.decision} user={photo.mark.flag !== 'none'} pending={photo.status !== 'analyzed'} size={13} />
        <div className="min-w-0 flex-1">
          <p className="truncate text-[13px] font-medium text-foreground">{photo.fileName}</p>
          <p className={cn('truncate text-[11px]', DECISION_TEXT[photo.decision])}>{t(`verdict.${photo.decision}`)}</p>
        </div>
        <div className="flex items-center gap-1 text-default-400">
          {reasons.slice(0, 3).map((r) => (
            <span key={r} title={t(`reason.${r}`)}>
              <ReasonIcon reason={r} className="size-3.5" />
            </span>
          ))}
        </div>
        {photo.assessment && <span className="tabular w-8 text-right text-sm font-semibold text-foreground">{formatNumber(Math.round(photo.assessment.score))}</span>}
        <Button
          isIconOnly
          size="sm"
          variant="flat"
          radius="lg"
          className={cn(
            'h-7 w-7 min-w-7',
            draftState === 'winner' ? 'bg-[#dfa24e]/25 text-[#f5d7a3]' : 'bg-white/[0.06] text-default-400 hover:text-foreground',
          )}
          onPress={() => toggleCompareWinner(id)}
          title={t('compare.keepAlsoHint')}
          aria-label={t('compare.keepAlsoHint')}
        >
          <Plus className="size-3.5" />
        </Button>
        <Button
          size="sm"
          variant="flat"
          radius="lg"
          className={cn(
            'h-7 min-w-0 px-2.5 text-xs font-semibold',
            draftState === 'winner' ? 'bg-[#dfa24e] text-[#16110b]' : '',
          )}
          onPress={() => pickCompareWinner(index)}
          title={t('compare.pickKey', { key: index + 1 })}
        >
          {t('compare.pick')}
          <kbd className="font-sans text-[10px] opacity-60">{index + 1}</kbd>
        </Button>
      </div>
    </div>
  )
})

/**
 * 2–4 photos side by side with synced zoom/pan and a non-destructive tournament draft bar.
 * Picking a frame sends it to the bottom winners tray and the other frames on the page to
 * the eliminated tray; nothing is written to the database until the user clicks Apply.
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
  const draftWinners = useWorkspaceStore((s) => s.draftWinners)
  const draftEliminated = useWorkspaceStore((s) => s.draftEliminated)
  const setPage = useWorkspaceStore((s) => s.setComparePage)
  const toggleCompareWinner = useWorkspaceStore((s) => s.toggleCompareWinner)
  const restoreCompareEliminated = useWorkspaceStore((s) => s.restoreCompareEliminated)
  const advanceCompareRound = useWorkspaceStore((s) => s.advanceCompareRound)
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
  const winnerSet = useMemo(() => new Set(draftWinners), [draftWinners])
  const eliminatedSet = useMemo(() => new Set(draftEliminated), [draftEliminated])
  const cols = pageIds.length === 3 ? 'grid-cols-3' : 'grid-cols-2'
  const rows = pageIds.length === 4 ? 'grid-rows-2' : 'grid-rows-1'
  const hasFace = pageIds.some((id) => (photos[id]?.faces.length ?? 0) > 0)
  const isFinalRound = ids.length <= COMPARE_PAGE_SIZE && round > 1
  const roundDone = page === pages - 1 && (draftWinners.length > 0 || draftEliminated.length > 0)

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

        <span className="hidden items-center gap-1 text-xs text-default-400 lg:inline-flex">
          <Link2 className="size-3.5" aria-hidden />
          {t('compare.syncedZoom')}
        </span>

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

        <p className="mx-auto hidden text-xs text-default-400 2xl:block">{t('compare.hint')}</p>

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
          <Pane
            key={id}
            id={id}
            index={i}
            best={id === bestId}
            draftState={winnerSet.has(id) ? 'winner' : eliminatedSet.has(id) ? 'eliminated' : 'none'}
          />
        ))}
      </div>

      {/* Floating tournament draft dock: winners tray + eliminated tray + batch apply/cancel */}
      <div className="shrink-0 border-t border-white/[0.07] bg-[#141414]/95 px-4 py-2.5 backdrop-blur-xl">
        <div className="flex flex-wrap items-center gap-3">
          {/* Kept tray */}
          <div className="flex min-w-0 flex-1 items-center gap-2">
            <span className="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-[#dfa24e]/15 px-2.5 py-1 text-xs font-medium text-[#f5d7a3] ring-1 ring-[#dfa24e]/30">
              <CheckCircle2 className="size-3.5" aria-hidden />
              {t('compare.trayWinners', { count: formatNumber(draftWinners.length) })}
            </span>
            <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto py-0.5">
              <AnimatePresence initial={false}>
                {draftWinners.map((id) => {
                  const p = photos[id]
                  if (!p) return null
                  return (
                    <motion.button
                      key={id}
                      layout
                      type="button"
                      initial={{ opacity: 0, scale: 0.55, y: -16 }}
                      animate={{ opacity: 1, scale: 1, y: 0 }}
                      exit={{ opacity: 0, scale: 0.55, y: 10 }}
                      transition={{ type: 'spring', stiffness: 420, damping: 28 }}
                      onClick={() => toggleCompareWinner(id)}
                      title={`${p.fileName} — ${t('compare.removeWinnerHint')}`}
                      className="group relative h-10 w-10 shrink-0 overflow-hidden rounded-lg bg-black/50 ring-2 ring-[#dfa24e] transition-transform hover:scale-105"
                    >
                      {p.thumbUrl && <img src={p.thumbUrl} alt="" className="h-full w-full object-cover" />}
                      <span className="absolute inset-0 flex items-center justify-center bg-black/55 opacity-0 transition-opacity group-hover:opacity-100">
                        <X className="size-3.5 text-white" />
                      </span>
                    </motion.button>
                  )
                })}
              </AnimatePresence>
              {draftWinners.length === 0 && <span className="truncate text-xs text-default-500">{t('compare.trayEmptyHint')}</span>}
            </div>
          </div>

          <span className="hidden h-7 w-px bg-white/[0.08] md:block" aria-hidden />

          {/* Excluded tray */}
          <div className="flex shrink-0 items-center gap-2">
            <span className="inline-flex items-center gap-1 rounded-full bg-white/[0.05] px-2.5 py-1 text-xs font-medium text-default-400">
              <MinusCircle className="size-3" aria-hidden />
              {t('compare.trayEliminated', { count: formatNumber(draftEliminated.length) })}
            </span>
            <div className="hidden items-center -space-x-2 sm:flex">
              <AnimatePresence initial={false}>
                {draftEliminated.slice(-5).map((id) => {
                  const p = photos[id]
                  if (!p) return null
                  return (
                    <motion.button
                      key={id}
                      layout
                      type="button"
                      initial={{ opacity: 0, scale: 0.5, y: -14 }}
                      animate={{ opacity: 0.65, scale: 1, y: 0 }}
                      exit={{ opacity: 0, scale: 0.5 }}
                      whileHover={{ opacity: 1, scale: 1.1, zIndex: 10 }}
                      transition={{ type: 'spring', stiffness: 420, damping: 28 }}
                      onClick={() => restoreCompareEliminated(id)}
                      title={`${p.fileName} — ${t('compare.restoreHint')}`}
                      className="relative h-8 w-8 overflow-hidden rounded-md bg-black/60 ring-1 ring-white/20"
                    >
                      {p.thumbUrl && <img src={p.thumbUrl} alt="" className="h-full w-full object-cover grayscale-[40%]" />}
                    </motion.button>
                  )
                })}
              </AnimatePresence>
            </div>
          </div>

          <span className="hidden h-7 w-px bg-white/[0.08] md:block" aria-hidden />

          {/* Round & Batch Apply Actions */}
          <div className="ml-auto flex flex-wrap items-center gap-1.5">
            {(draftWinners.length > 0 || draftEliminated.length > 0 || round > 1) && (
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

            {draftWinners.length >= 2 && (
              <Button
                size="sm"
                radius="full"
                variant="flat"
                className={cn(
                  'h-8 px-3 text-xs font-medium',
                  roundDone
                    ? 'bg-[#dfa24e]/20 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45 hover:bg-[#dfa24e]/30'
                    : 'bg-white/[0.07] text-foreground hover:bg-white/[0.12]',
                )}
                startContent={<Layers className="size-3.5" />}
                onPress={advanceCompareRound}
              >
                {t('compare.nextRound', { count: formatNumber(draftWinners.length) })}
              </Button>
            )}

            {compareMode === 'burst' ? (
              <>
                <Button
                  size="sm"
                  radius="full"
                  variant="flat"
                  isDisabled={draftWinners.length === 0}
                  className="h-8 bg-sky-400/15 px-3 text-xs font-medium text-sky-200 ring-1 ring-sky-400/35 hover:bg-sky-400/25 disabled:opacity-35"
                  startContent={<Bookmark className="size-3.5" />}
                  onPress={() => void applyCompareDraft('alternative')}
                >
                  {t('compare.applyAlternative')}
                </Button>
                <Button
                  size="sm"
                  radius="full"
                  isDisabled={draftWinners.length === 0}
                  className="btn-brand h-8 px-3.5 text-xs font-semibold disabled:opacity-35"
                  startContent={<CheckCircle2 className="size-3.5" />}
                  onPress={() => void applyCompareDraft('selected')}
                >
                  {t('compare.applySelected')}
                </Button>
              </>
            ) : compareMode === 'promote' ? (
              <Button
                size="sm"
                radius="full"
                isDisabled={draftWinners.length === 0}
                className="btn-brand h-8 px-3.5 text-xs font-semibold disabled:opacity-35"
                startContent={<CheckCircle2 className="size-3.5" />}
                onPress={() => void applyCompareDraft('selected')}
              >
                {t('selo.worldcup.applyPromote', { count: formatNumber(draftWinners.length) })}
              </Button>
            ) : (
              <Button
                size="sm"
                radius="full"
                isDisabled={draftWinners.length === 0}
                className="btn-brand h-8 px-3.5 text-xs font-semibold disabled:opacity-35"
                startContent={<CheckCircle2 className="size-3.5" />}
                onPress={() => void applyCompareDraft('selected')}
              >
                {t('selo.worldcup.applyTrim', { count: formatNumber(draftWinners.length) })}
              </Button>
            )}

            <Button size="sm" variant="light" radius="full" className="h-8 px-3 text-xs text-default-400 hover:text-foreground" onPress={close}>
              {t('common.cancel')}
            </Button>
          </div>
        </div>
      </div>
    </div>
  )
}
