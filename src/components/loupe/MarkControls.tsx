import { Bookmark, Check, CheckCircle2, CircleDashed, Crown, MinusCircle, Users } from 'lucide-react'
import { resolveReviewerNames } from '@/lib/review/decision'
import type { PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'

/**
 * Unified 4-tier editorial curation controls for the focused photo:
 * Exclude (Q), Hold/Review (W), Candidate (E), Select (R),
 * plus collaborative review vote controls (Tab / Y / N) when active.
 */
export function MarkControls({ photo }: { photo: PhotoView }) {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const toggleDecision = useReviewStore((s) => s.toggleDecision)
  const choose = useReviewStore((s) => s.choose)
  const jointMode = useReviewStore((s) => s.jointMode)
  const activeReviewer = useReviewStore((s) => s.activeReviewer)
  const setActiveReviewer = useReviewStore((s) => s.setActiveReviewer)
  const vote = useReviewStore((s) => s.vote)
  const rival = useReviewStore((s) => {
    const gid = photo.assessment?.groupId
    const group = gid === null || gid === undefined ? undefined : s.groups[gid]
    return group?.photoIds.some((id) => id !== photo.id && s.photos[id]?.decision === 'selected') ?? false
  })
  const ids = [photo.id]
  const isSelected = photo.decision === 'selected'
  const isAlternative = photo.decision === 'alternative'
  const isToReview = photo.decision === 'toReview'
  const isRejected = photo.decision === 'rejected'

  const reviewers = resolveReviewerNames(project, t)
  const activeName = activeReviewer === 'a' ? reviewers.a : reviewers.b
  const currentVote = activeReviewer === 'a' ? photo.mark.voteA : photo.mark.voteB

  const pill =
    'focus-ring relative inline-flex h-9 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full px-3 text-[13px] font-medium transition-[background-color,color,box-shadow,scale] duration-150 ease-out after:absolute after:-inset-y-0.5 after:inset-x-0 active:scale-[0.97]'

  return (
    <div className="flex shrink-0 items-center gap-1">
      {jointMode && (
        <>
          <button
            type="button"
            aria-keyshortcuts="Tab"
            onClick={() => setActiveReviewer(activeReviewer === 'a' ? 'b' : 'a')}
            className={cn(
              pill,
              activeReviewer === 'a'
                ? 'bg-[#dfa24e]/20 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45 hover:bg-[#dfa24e]/28'
                : 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/45 hover:bg-sky-400/28',
            )}
          >
            <Users className="size-3.5" aria-hidden />
            {activeName}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">Tab</kbd>
          </button>
          <button
            type="button"
            aria-pressed={currentVote === 'pick'}
            aria-keyshortcuts="Y"
            onClick={() => void vote('pick', { ids, advance: false })}
            className={cn(
              pill,
              currentVote === 'pick'
                ? 'bg-emerald-500/90 font-semibold text-[#072112]'
                : 'text-white/75 hover:bg-white/10 hover:text-white',
            )}
          >
            <Check className="size-4" strokeWidth={2.4} />
            {t('selo.joint.pickBtn', { name: activeName })}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">Y</kbd>
          </button>
          <button
            type="button"
            aria-pressed={currentVote === 'veto'}
            aria-keyshortcuts="N"
            onClick={() => void vote('veto', { ids, advance: false })}
            className={cn(
              pill,
              currentVote === 'veto'
                ? 'bg-white/[0.14] font-semibold text-rose-300 ring-1 ring-rose-400/45'
                : 'text-white/75 hover:bg-white/10 hover:text-white',
            )}
          >
            <MinusCircle className="size-4" strokeWidth={2.1} />
            {t('selo.joint.vetoBtn', { name: activeName })}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">N</kbd>
          </button>
          <span className="mx-0.5 h-5 w-px bg-white/15" aria-hidden />
        </>
      )}

      {!jointMode && (
        <button
          type="button"
          aria-pressed={isRejected}
          aria-keyshortcuts="Q"
          onClick={() => void toggleDecision('rejected', { ids, advance: false })}
          className={cn(
            pill,
            isRejected
              ? 'bg-rose-500/20 font-semibold text-rose-300 ring-1 ring-rose-500/45'
              : 'text-white/75 hover:bg-white/10 hover:text-white',
          )}
        >
          <MinusCircle className="size-4" strokeWidth={2.1} />
          {t('verdict.rejected')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">Q</kbd>
        </button>
      )}

      {!jointMode && (
        <button
          type="button"
          aria-pressed={isToReview}
          aria-keyshortcuts="W"
          onClick={() => void toggleDecision('toReview', { ids, advance: false })}
          className={cn(
            pill,
            isToReview
              ? 'bg-amber-400/20 font-semibold text-amber-200 ring-1 ring-amber-400/45'
              : 'text-white/75 hover:bg-white/10 hover:text-white',
          )}
        >
          <CircleDashed className="size-4" strokeWidth={2.1} />
          {t('verdict.toReview')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">W</kbd>
        </button>
      )}

      <button
        type="button"
        aria-pressed={isAlternative}
        aria-keyshortcuts="E"
        onClick={() => void toggleDecision('alternative', { ids, advance: false })}
        className={cn(
          pill,
          isAlternative
            ? 'bg-sky-400/22 font-semibold text-sky-200 ring-1 ring-sky-400/50'
            : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <Bookmark className="size-4" strokeWidth={2.1} />
        {t('verdict.alternative')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">E</kbd>
      </button>

      <button
        type="button"
        aria-pressed={isSelected}
        aria-keyshortcuts="R"
        onClick={() => void toggleDecision('selected', { ids, advance: false })}
        className={cn(
          pill,
          isSelected
            ? 'bg-[#dfa24e] font-semibold text-[#16110b]'
            : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <CheckCircle2 className="size-4" strokeWidth={2.2} />
        {t('verdict.selected')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">R</kbd>
      </button>

      {rival && (
        <button
          type="button"
          aria-keyshortcuts="S"
          title={`${t('marks.chooseHint')} (S)`}
          onClick={() => void choose({ id: photo.id, advance: false })}
          className={cn(pill, 'bg-[#dfa24e]/18 text-[#f5d7a3] hover:bg-[#dfa24e]/30 hover:text-white')}
        >
          <Crown className="size-4" strokeWidth={2.1} />
          {t('marks.choose')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">S</kbd>
        </button>
      )}
    </div>
  )
}
