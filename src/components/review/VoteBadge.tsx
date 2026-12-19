import { cn } from '@/lib/cn'
import type { UserMark } from '@/lib/contract'
import { useT } from '@/lib/i18n'
import { resolveReviewerNames } from '@/lib/review/decision'
import { useReviewStore } from '@/store/review-store'

export function hasVotes(mark: UserMark): boolean {
  return mark.voteA !== 'none' || mark.voteB !== 'none'
}

/** Both reviewers' votes: the first `letters` of their names, ✓ or ✕ (green when both picked). */
export function VoteBadge({ mark, letters, className }: { mark: UserMark; letters: number; className?: string }) {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  if (!hasVotes(mark)) return null
  const names = resolveReviewerNames(project, t)
  const mutual = mark.voteA === 'pick' && mark.voteB === 'pick'
  const votes = [
    { key: 'a', vote: mark.voteA, name: names.a, tone: 'text-[#f5d7a3]' },
    { key: 'b', vote: mark.voteB, name: names.b, tone: 'text-sky-300' },
  ]
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 rounded-full px-1.5 font-semibold',
        mutual ? 'bg-emerald-500/90 text-[#052110]' : 'bg-black/80 text-white',
        className,
      )}
    >
      {votes.map(
        ({ key, vote, name, tone }) =>
          vote !== 'none' && (
            <span key={key} className={vote === 'pick' ? (mutual ? 'text-[#052110]' : tone) : 'text-rose-300 line-through'}>
              {name.slice(0, letters)}
              {vote === 'pick' ? '✓' : '✕'}
            </span>
          ),
      )}
    </span>
  )
}
