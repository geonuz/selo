import { Bookmark, Check, CheckCircle2, Crown, MinusCircle, Users } from 'lucide-react'
import { resolveReviewerNames } from '@/lib/chapters'
import type { PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'

/**
 * Editorial curation controls for the focused photo:
 * Select (↑ / P / K), Candidate (H), Exclude (↓ / X),
 * plus collaborative review vote controls (Y / V / W) when active.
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
  const isRejected = photo.decision === 'rejected'

  const reviewers = resolveReviewerNames(project, t)
  const activeName = activeReviewer === 'a' ? reviewers.a : reviewers.b
  const currentVote = activeReviewer === 'a' ? photo.mark.voteA : photo.mark.voteB

  const pill =
    'focus-ring relative inline-flex h-9 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full pl-3 pr-3.5 text-[13px] font-medium transition-[background-color,color,box-shadow,scale] duration-200 ease-out after:absolute after:-inset-y-0.5 after:inset-x-0 active:scale-[0.97]'

  return (
    <div className="flex items-center gap-1">
      {jointMode && (
        <>
          <button
            type="button"
            aria-keyshortcuts="W"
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
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">W</kbd>
          </button>
          <button
            type="button"
            aria-pressed={currentVote === 'pick'}
            aria-keyshortcuts="Y"
            onClick={() => void vote('pick', { ids, advance: false })}
            className={cn(
              pill,
              currentVote === 'pick'
                ? 'bg-emerald-500/90 font-semibold text-[#072112] shadow-[0_4px_14px_rgba(16,185,129,0.28)]'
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
            aria-keyshortcuts="V"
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
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">V</kbd>
          </button>
          <span className="mx-0.5 h-5 w-px bg-white/15" aria-hidden />
        </>
      )}

      <button
        type="button"
        aria-pressed={isSelected}
        aria-keyshortcuts="ArrowUp P K"
        onClick={() => void toggleDecision('selected', { ids, advance: false })}
        className={cn(
          pill,
          isSelected
            ? 'bg-[#dfa24e] font-semibold text-[#16110b] shadow-[0_4px_16px_rgba(223,162,78,0.35)]'
            : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <CheckCircle2 className="size-4" strokeWidth={2.2} />
        {t('verdict.selected')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">↑</kbd>
      </button>

      <button
        type="button"
        aria-pressed={isAlternative}
        aria-keyshortcuts="H"
        onClick={() => void toggleDecision('alternative', { ids, advance: false })}
        className={cn(
          pill,
          isAlternative
            ? 'bg-sky-400/22 font-semibold text-sky-200 ring-1 ring-sky-400/50'
            : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <Bookmark className={cn('size-4', isAlternative && 'fill-current')} strokeWidth={2.1} />
        {t('verdict.alternative')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">H</kbd>
      </button>

      {!jointMode && (
        <button
          type="button"
          aria-pressed={isRejected}
          aria-keyshortcuts="ArrowDown X"
          onClick={() => void toggleDecision('rejected', { ids, advance: false })}
          className={cn(
            pill,
            isRejected
              ? 'bg-white/[0.12] font-semibold text-rose-300 ring-1 ring-rose-400/40'
              : 'text-white/75 hover:bg-white/10 hover:text-white',
          )}
        >
          <MinusCircle className="size-4" strokeWidth={2.1} />
          {t('marks.reject')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">↓</kbd>
        </button>
      )}

      {rival && (
        <button
          type="button"
          aria-keyshortcuts="S"
          title={`${t('marks.chooseHint')} (S)`}
          onClick={() => void choose({ id: photo.id, advance: false })}
          className={cn(pill, 'animate-fade-in bg-[#dfa24e]/18 text-[#f5d7a3] hover:bg-[#dfa24e]/30 hover:text-white')}
        >
          <Crown className="size-4" strokeWidth={2.1} />
          {t('marks.choose')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">S</kbd>
        </button>
      )}
    </div>
  )
}
