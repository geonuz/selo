import { Award, BadgeCheck, Check, Clock, Flag, Heart, Layers, ScanFace, StickyNote } from 'lucide-react'
import { memo, type MouseEvent } from 'react'
import { DecisionDot, DECISION_TEXT } from '@/components/ui/Decision'
import { LabelSwatch, StarsBadge } from '@/components/ui/Marks'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { resolveReviewerNames } from '@/lib/chapters'
import type { PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useT, type Translate } from '@/lib/i18n'
import { assessRetouchability } from '@/lib/retouch'
import { framePosition, isBest } from '@/lib/review/view'
import { useAnalysisStore } from '@/store/analysis-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'

export const CARD_INFO_HEIGHT = 30

function decisionLabel(t: Translate, photo: PhotoView): string {
  if (photo.status !== 'analyzed') return t('review.card.pending')
  const decision = t(`verdict.${photo.decision}`)
  return photo.mark.flag !== 'none' ? `${decision} · ${t('verdict.yourChoice')}` : `${decision} · ${t('verdict.aiChoice')}`
}

/**
 * One slot of the grid. Subscribes to its own photo / focus / selection so
 * a mark re-renders this card only. A closed stack whose frames the cursor
 * walks (⌥← ⌥→) shows the frame under the cursor, with its place ("3/7").
 */
export const PhotoCard = memo(function PhotoCard({
  id,
  width,
  height,
  x,
  y,
  flow = false,
}: {
  id: string
  width: number
  height: number
  /** absolute position in the grid (ignored with `flow`) */
  x?: number
  y?: number
  /** laid out by the parent (flex row) instead of absolutely positioned */
  flow?: boolean
}) {
  const t = useT()
  const focused = useReviewStore((s) => s.focusSlot === id)
  const shownId = useReviewStore((s) => (s.focusSlot === id && s.focusId ? s.focusId : id))
  const photo = useReviewStore((s) => s.photos[shownId])
  const selected = useReviewStore((s) => s.selection[id] === true)
  const group = useReviewStore((s) => {
    const gid = s.photos[shownId]?.assessment?.groupId
    return gid === null || gid === undefined ? undefined : s.groups[gid]
  })
  const expanded = useReviewStore((s) => (group ? s.filters.expanded[group.id] === true && s.filters.stackGroups : false))
  const inDuplicates = useReviewStore((s) => s.filters.tab === 'duplicates')
  const stacked = useReviewStore((s) => s.filters.stackGroups) && !inDuplicates
  const walking = useReviewStore((s) => focused && group !== undefined && s.walkGroupId === group.id)
  const jointMode = useReviewStore((s) => s.jointMode)
  const project = useReviewStore((s) => s.project)
  const analyzingThis = useAnalysisStore((s) => s.running && s.projectId === project?.id)
  // Place in the burst, in the grid's order (not its rank: the best is `photoIds[0]`).
  const position = useReviewStore((s) => framePosition(group, shownId, s.filters.sort, s.search.hits, s))

  if (!photo) return null
  const pending = photo.status !== 'analyzed'
  const rejected = !pending && photo.decision === 'rejected'
  const reasons = photo.assessment?.reasons ?? []
  const retouchability = assessRetouchability(reasons)
  const hasNote = photo.mark.retouchNote.trim().length > 0
  const hasVotes = photo.mark.voteA !== 'none' || photo.mark.voteB !== 'none'
  const mutualPick = photo.mark.voteA === 'pick' && photo.mark.voteB === 'pick'
  const groupFaces = photo.faces.length >= 3
  const closedFaceCount = photo.faces.filter((f) => f.eyesClosed === true).length
  const reviewers = hasVotes || jointMode ? resolveReviewerNames(project, t) : null
  const groupSize = group?.photoIds.length ?? 0
  const closed = stacked && !expanded
  const best = isBest(group, shownId)
  const imageHeight = height - CARD_INFO_HEIGHT

  const onClick = (e: MouseEvent) => {
    useReviewStore.getState().click(shownId, { range: e.shiftKey, toggle: e.metaKey || e.ctrlKey })
  }
  const onDoubleClick = () => {
    useReviewStore.getState().focus(shownId)
    useWorkspaceStore.getState().openLoupe()
  }
  const onGroupBadge = (e: MouseEvent) => {
    e.stopPropagation()
    if (!group) return
    if (stacked && e.altKey) useReviewStore.getState().toggleGroup(group.id)
    else useWorkspaceStore.getState().openCompare(group.photoIds)
  }
  const onFaceAuditBadge = (e: MouseEvent) => {
    e.stopPropagation()
    useReviewStore.getState().focus(shownId)
    useWorkspaceStore.getState().openLoupe()
    useWorkspaceStore.getState().setFaceAuditOpen(true)
  }

  return (
    <div
      role="gridcell"
      aria-selected={focused || selected}
      aria-label={`${photo.fileName}, ${decisionLabel(t, photo)}`}
      data-photo-id={id}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
      className={cn('group/card select-none', flow ? 'relative flex-none' : 'absolute left-0 top-0')}
      style={flow ? { width, height } : { width, height, transform: `translate3d(${x ?? 0}px, ${y ?? 0}px, 0)`, transition: 'transform 260ms cubic-bezier(0.22, 1, 0.36, 1)' }}
    >
      {closed && groupSize > 1 && (
        <>
          <span aria-hidden className="absolute inset-x-3 -top-[5px] h-3 rounded-t-lg bg-default-200/70 dark:bg-white/[0.06]" />
          <span aria-hidden className="absolute inset-x-1.5 -top-[2.5px] h-3 rounded-t-[10px] bg-default-200 dark:bg-white/[0.1]" />
        </>
      )}
      <div
        className={cn(
          'photo-well relative overflow-hidden rounded-xl transition-[box-shadow,background-color] duration-200 ease-out',
          pending && !photo.thumbUrl && analyzingThis && 'photo-shimmer',
          focused
            ? 'ring-2 ring-[#b87725] ring-offset-2 ring-offset-background dark:ring-[#f0ca8e]'
            : selected
              ? 'ring-2 ring-[#b87725]/60 dark:ring-[#f0ca8e]/60'
              : 'group-hover/card:ring-1 group-hover/card:ring-default-300 dark:group-hover/card:ring-white/15',
        )}
        style={{ height: imageHeight }}
      >
        {photo.thumbUrl ? (
          <div className={cn('h-full w-full transition-opacity duration-300', rejected && 'opacity-40', pending && 'opacity-70')}>
            <img src={photo.thumbUrl} alt="" loading="lazy" decoding="async" draggable={false} className="h-full w-full object-contain p-1.5 animate-fade-in" />
          </div>
        ) : (
          pending &&
          !analyzingThis && (
            <div className="flex h-full w-full flex-col items-center justify-center gap-1.5 text-white/30">
              <Clock className="size-5 opacity-70" aria-hidden />
              <span className="px-2 text-center text-[11px] font-medium">{t('review.card.pending')}</span>
            </div>
          )
        )}
        {selected && (
          <span className="absolute left-2 top-2 flex size-5 items-center justify-center rounded-full bg-[#dfa24e] text-[#16110b] shadow-md shadow-black/30">
            <Check className="size-3" strokeWidth={3} aria-hidden />
          </span>
        )}
        {!selected && reasons.length > 0 && (
          <div className="pointer-events-none absolute left-2 top-2 flex items-center gap-1 opacity-0 transition-opacity duration-200 group-hover/card:opacity-100">
            {reasons.slice(0, 3).map((r) => (
              <span key={r} title={t(`reason.${r}`)} className="flex size-6 items-center justify-center rounded-full bg-black/65 text-white/90">
                <ReasonIcon reason={r} className="size-3.5" />
              </span>
            ))}
            {retouchability && (
              <span
                className={cn(
                  'rounded-full px-2 py-0.5 text-[10px] font-semibold shadow-sm',
                  retouchability === 'unrecoverable' ? 'bg-rose-600/90 text-white' : 'bg-sky-500/90 text-white',
                )}
              >
                {t(retouchability === 'unrecoverable' ? 'selo.retouch.unrecoverableBadge' : 'selo.retouch.retouchableBadge')}
              </span>
            )}
          </div>
        )}
        {(photo.mark.stage !== 'none' || hasVotes || groupFaces) && (
          <div className="pointer-events-none absolute inset-x-2 bottom-2 flex items-end justify-between gap-1">
            {photo.mark.stage !== 'none' ? (
              <span
                className={cn(
                  'inline-flex h-5 min-w-0 items-center gap-1 truncate rounded-full px-2 text-[10px] font-semibold shadow-md',
                  photo.mark.stage === 'final' ? 'bg-[#dfa24e] text-[#16110b]' : 'bg-rose-500/90 text-white',
                )}
              >
                {photo.mark.stage === 'final' ? <BadgeCheck className="size-3 shrink-0" aria-hidden /> : <Heart className="size-3 shrink-0 fill-current" aria-hidden />}
                <span className="truncate">{t(photo.mark.stage === 'final' ? 'selo.funnel.stageFinal' : 'selo.funnel.stageShortlist')}</span>
              </span>
            ) : (
              <span />
            )}
            {(hasVotes || groupFaces) && (
              <div className="flex shrink-0 items-center gap-1">
                {hasVotes && reviewers && (
                  <div
                    className={cn(
                      'inline-flex h-5 items-center gap-1 rounded-full px-1.5 text-[10px] font-semibold shadow-md backdrop-blur-md',
                      mutualPick ? 'bg-emerald-500/90 text-[#052110]' : 'bg-black/70 text-white',
                    )}
                  >
                    {photo.mark.voteA !== 'none' && (
                      <span className={cn(photo.mark.voteA === 'pick' ? (mutualPick ? 'text-[#052110]' : 'text-rose-300') : 'text-rose-400 line-through')}>
                        {reviewers.a.slice(0, 2)}
                        {photo.mark.voteA === 'pick' ? '✓' : '✕'}
                      </span>
                    )}
                    {photo.mark.voteB !== 'none' && (
                      <span className={cn(photo.mark.voteB === 'pick' ? (mutualPick ? 'text-[#052110]' : 'text-sky-300') : 'text-rose-400 line-through')}>
                        {reviewers.b.slice(0, 2)}
                        {photo.mark.voteB === 'pick' ? '✓' : '✕'}
                      </span>
                    )}
                  </div>
                )}
                {groupFaces && (
                  <button
                    type="button"
                    tabIndex={-1}
                    onClick={onFaceAuditBadge}
                    title={t('selo.faceAudit.openBtn', { count: photo.faces.length })}
                    className={cn(
                      'pointer-events-auto inline-flex h-5 items-center gap-1 rounded-full px-1.5 text-[10px] font-semibold shadow-md transition-colors',
                      closedFaceCount > 0 ? 'bg-rose-600/90 text-white hover:bg-rose-500' : 'bg-black/65 text-white/90 hover:bg-black/85',
                    )}
                  >
                    <ScanFace className="size-3" aria-hidden />
                    <span className="tabular">{t('selo.faceAudit.cardBadge', { count: formatNumber(photo.faces.length) })}</span>
                  </button>
                )}
              </div>
            )}
          </div>
        )}
        {inDuplicates && best && (
          <span className="absolute right-2 top-2 inline-flex h-6 items-center gap-1 rounded-full bg-[#dfa24e] px-2 text-[11px] font-semibold text-[#16110b] shadow-md shadow-black/30">
            <Award className="size-3" aria-hidden />
            {t('compare.best')}
          </span>
        )}
        {!inDuplicates && groupSize > 1 && (closed || !stacked || position === 0) && (
          <button
            type="button"
            tabIndex={-1}
            onClick={onGroupBadge}
            title={`${t('review.card.group', { count: groupSize })} · ${t('review.groups.compare')} (C)`}
            className={cn(
              'absolute right-2 top-2 flex h-6 items-center gap-1 rounded-full pl-1.5 pr-2 text-[11px] font-semibold transition-colors',
              walking ? 'bg-[#dfa24e] text-[#16110b] hover:bg-[#eab366]' : 'bg-black/65 text-white/95 hover:bg-black/80',
            )}
          >
            <Layers className="size-3" aria-hidden />
            {/* Walking this slot's burst: the frame under the cursor. */}
            <span className="tabular">{walking ? `${formatNumber(position + 1)}/${formatNumber(groupSize)}` : formatNumber(groupSize)}</span>
          </button>
        )}
        {stacked && expanded && position > 0 && (
          <span className="absolute right-2 top-2 flex h-6 items-center rounded-full bg-black/60 px-2 text-[11px] font-medium text-white/80 tabular">
            {formatNumber(position + 1)}/{formatNumber(groupSize)}
          </span>
        )}
      </div>
      <div className="flex items-center gap-1.5 px-1" style={{ height: CARD_INFO_HEIGHT }}>
        <DecisionDot decision={photo.decision} user={photo.mark.flag !== 'none'} pending={pending} size={7} />
        <span className={cn('min-w-0 flex-1 truncate text-xs', rejected ? 'text-default-400' : 'text-default-600')}>{photo.fileName}</span>
        <LabelSwatch label={photo.mark.label} size={8} />
        {hasNote && (
          <span title={photo.mark.retouchNote} className="flex text-amber-400">
            <StickyNote className="size-3" aria-label={t('selo.retouch.noteTitle')} />
          </span>
        )}
        <StarsBadge rating={photo.mark.rating} />
        {photo.mark.flag !== 'none' && <Flag className={cn('size-3', DECISION_TEXT[photo.decision], photo.mark.flag === 'pick' && 'fill-current')} aria-hidden />}
        {/* The best of an unfolded or walked burst, wherever it sits in it. */}
        {best && !inDuplicates && (!closed || walking) && (
          <span title={t('compare.best')} className="flex">
            <Award className="size-3 text-[#b87725] dark:text-[#f0ca8e]" aria-label={t('compare.best')} />
          </span>
        )}
        {photo.assessment && <span className="tabular text-[11px] text-default-400">{formatNumber(Math.round(photo.assessment.score))}</span>}
      </div>
    </div>
  )
})
