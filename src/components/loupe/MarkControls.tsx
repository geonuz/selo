import { BadgeCheck, Ban, Check, Crown, Heart, ThumbsUp, Users, X } from 'lucide-react'
import { resolveReviewerNames } from '@/lib/chapters'
import type { PhotoView } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'

/**
 * Keep / Reject of the focused photo, also on ↑ / ↓ (P / X for Lightroom
 * hands), plus selo's 3-stage funnel buttons: Shortlist (H) and Final pick (K),
 * and 2-person Joint Selection vote controls (Y / V / W) when Joint Mode is active.
 */
export function MarkControls({ photo }: { photo: PhotoView }) {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const mark = useReviewStore((s) => s.mark)
  const toggleStage = useReviewStore((s) => s.toggleStage)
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
  const picked = photo.mark.flag === 'pick'
  const rejected = photo.mark.flag === 'reject'
  const shortlisted = photo.mark.stage === 'shortlist' || photo.mark.stage === 'final'
  const finalized = photo.mark.stage === 'final'

  const reviewers = resolveReviewerNames(project, {
    weddingA: t('selo.joint.defaults.weddingA'),
    weddingB: t('selo.joint.defaults.weddingB'),
    doljanchiA: t('selo.joint.defaults.doljanchiA'),
    doljanchiB: t('selo.joint.defaults.doljanchiB'),
    generalA: t('selo.joint.defaults.generalA'),
    generalB: t('selo.joint.defaults.generalB'),
  })
  const activeName = activeReviewer === 'a' ? reviewers.a : reviewers.b
  const currentVote = activeReviewer === 'a' ? photo.mark.voteA : photo.mark.voteB

  // 36 px tall, 40 px to the pointer.
  const pill =
    'focus-ring relative inline-flex h-9 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full pl-3 pr-3.5 text-[13px] font-semibold transition-[background-color,color,box-shadow,scale] duration-200 ease-out after:absolute after:-inset-y-0.5 after:inset-x-0 active:scale-[0.96]'
  return (
    <div className="flex items-center gap-1">
      {jointMode ? (
        <>
          <button
            type="button"
            aria-keyshortcuts="W"
            onClick={() => setActiveReviewer(activeReviewer === 'a' ? 'b' : 'a')}
            className={cn(
              pill,
              activeReviewer === 'a'
                ? 'bg-rose-500/25 text-rose-200 ring-1 ring-rose-400/45 hover:bg-rose-500/35'
                : 'bg-sky-500/25 text-sky-200 ring-1 ring-sky-400/45 hover:bg-sky-500/35',
            )}
          >
            <Users className="size-3.5" aria-hidden />
            {activeName}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-60">W</kbd>
          </button>
          <button
            type="button"
            aria-pressed={currentVote === 'pick'}
            aria-keyshortcuts="Y"
            onClick={() => void vote('pick', { ids, advance: false })}
            className={cn(
              pill,
              currentVote === 'pick'
                ? 'bg-emerald-500 text-[#072112] shadow-[0_4px_16px_rgba(16,185,129,0.35)]'
                : 'text-white/75 hover:bg-white/10 hover:text-white',
            )}
          >
            <ThumbsUp className="size-4" strokeWidth={2.3} />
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
                ? 'bg-rose-500 text-white shadow-[0_4px_16px_rgba(244,63,94,0.35)]'
                : 'text-white/75 hover:bg-white/10 hover:text-white',
            )}
          >
            <Ban className="size-4" strokeWidth={2.3} />
            {t('selo.joint.vetoBtn', { name: activeName })}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">V</kbd>
          </button>
          <span className="mx-0.5 h-5 w-px bg-white/15" aria-hidden />
        </>
      ) : (
        <>
          <button
            type="button"
            aria-pressed={picked}
            aria-keyshortcuts="ArrowUp P"
            onClick={() => void mark({ flag: picked ? 'none' : 'pick' }, { ids, advance: false })}
            className={cn(pill, picked ? 'bg-success text-[#0b1f10] shadow-[0_4px_16px_rgba(52,199,89,0.35)]' : 'text-white/75 hover:bg-white/10 hover:text-white')}
          >
            <Check className="size-4" strokeWidth={2.6} />
            {t('marks.pick')}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">↑</kbd>
          </button>
          <button
            type="button"
            aria-pressed={rejected}
            aria-keyshortcuts="ArrowDown X"
            onClick={() => void mark({ flag: rejected ? 'none' : 'reject' }, { ids, advance: false })}
            className={cn(pill, rejected ? 'bg-danger text-[#2a0705] shadow-[0_4px_16px_rgba(255,91,79,0.35)]' : 'text-white/75 hover:bg-white/10 hover:text-white')}
          >
            <X className="size-4" strokeWidth={2.6} />
            {t('marks.reject')}
            <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">↓</kbd>
          </button>
          <span className="mx-0.5 h-5 w-px bg-white/15" aria-hidden />
        </>
      )}
      <button
        type="button"
        aria-pressed={shortlisted}
        aria-keyshortcuts="H"
        onClick={() => void toggleStage('shortlist', { ids, advance: false })}
        className={cn(
          pill,
          shortlisted ? 'bg-rose-500 text-white shadow-[0_4px_16px_rgba(244,63,94,0.35)]' : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <Heart className={cn('size-4', shortlisted && 'fill-current')} strokeWidth={2.2} />
        {t('selo.funnel.markShortlist')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">H</kbd>
      </button>
      <button
        type="button"
        aria-pressed={finalized}
        aria-keyshortcuts="K"
        onClick={() => void toggleStage('final', { ids, advance: false })}
        className={cn(
          pill,
          finalized ? 'bg-[#5840f0] text-white shadow-[0_4px_16px_rgba(88,64,240,0.4)]' : 'text-white/75 hover:bg-white/10 hover:text-white',
        )}
      >
        <BadgeCheck className="size-4" strokeWidth={2.2} />
        {t('selo.funnel.markFinal')}
        <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-55">K</kbd>
      </button>
      {rival && (
        <button
          type="button"
          aria-keyshortcuts="S"
          title={`${t('marks.chooseHint')} (S)`}
          onClick={() => void choose({ id: photo.id, advance: false })}
          className={cn(pill, 'animate-fade-in bg-[#5840f0]/25 text-[#ddd7ff] hover:bg-[#5840f0]/40 hover:text-white')}
        >
          <Crown className="size-4" strokeWidth={2.2} />
          {t('marks.choose')}
          <kbd aria-hidden className="font-sans text-[11px] font-medium opacity-60">S</kbd>
        </button>
      )}
    </div>
  )
}
