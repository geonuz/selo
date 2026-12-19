import { Button, Popover, PopoverContent, PopoverTrigger } from '@heroui/react'
import { Pencil, Sparkles } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cn } from '@/lib/cn'
import type { ProjectSummary } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { resolveReviewerNames } from '@/lib/review/decision'
import type { ConsensusFilter } from '@/lib/review/view'
import { useReviewStore } from '@/store/review-store'

/** Two-person review: who votes, the reviewers' names, the filters by agreement. */
export function JointReviewBar({ project }: { project: ProjectSummary }) {
  const t = useT()
  const consensus = useReviewStore((s) => s.filters.consensus)
  const setConsensus = useReviewStore((s) => s.setConsensus)
  const consensusCounts = useReviewStore((s) => s.consensusCounts)
  const activeReviewer = useReviewStore((s) => s.activeReviewer)
  const setActiveReviewer = useReviewStore((s) => s.setActiveReviewer)
  const promoteMutualPicksToFinal = useReviewStore((s) => s.promoteMutualPicksToFinal)
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)
  const [namesOpen, setNamesOpen] = useState(false)
  const [draftReviewerA, setDraftReviewerA] = useState<string>(project.reviewerA ?? '')
  const [draftReviewerB, setDraftReviewerB] = useState<string>(project.reviewerB ?? '')
  const [promoting, setPromoting] = useState(false)
  const reviewers = resolveReviewerNames(project, t)

  useEffect(() => {
    if (!namesOpen) return
    setDraftReviewerA(project.reviewerA ?? '')
    setDraftReviewerB(project.reviewerB ?? '')
  }, [namesOpen, project.reviewerA, project.reviewerB])

  const saveReviewers = (a = draftReviewerA, b = draftReviewerB) => {
    void updateProjectMeta({ reviewerA: a.trim(), reviewerB: b.trim() })
    setNamesOpen(false)
  }

  const handlePromoteMutual = async () => {
    if (promoting) return
    setPromoting(true)
    try {
      const count = await promoteMutualPicksToFinal()
      if (count > 0) {
        notify({
          title: t('selo.joint.promotedToast', { count: formatNumber(count) }),
          tone: 'success',
          action: { label: t('marks.undo'), run: () => void useReviewStore.getState().undo() },
        })
      }
    } finally {
      setPromoting(false)
    }
  }

  const consensusOptions: { value: ConsensusFilter; label: string; count?: number; activeClass: string }[] = [
    { value: 'all', label: t('selo.joint.filterAll'), activeClass: 'bg-white/[0.14] text-white ring-white/20' },
    { value: 'bothPick', label: t('selo.joint.filterBothPick'), count: consensusCounts.bothPick, activeClass: 'bg-emerald-500/25 text-emerald-200 ring-emerald-400/45' },
    { value: 'onePick', label: t('selo.joint.filterOnePick'), count: consensusCounts.onePick, activeClass: 'bg-amber-500/20 text-amber-200 ring-amber-400/40' },
    { value: 'vetoed', label: t('selo.joint.filterVetoed'), count: consensusCounts.vetoed, activeClass: 'bg-rose-500/20 text-rose-200 ring-rose-400/40' },
  ]

  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-white/[0.05] bg-white/[0.02] px-4 py-1.5">
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-[11px] font-medium text-default-400">{t('selo.joint.activeVoter')}</span>
        <div className="inline-flex items-center rounded-full bg-black/35 p-0.5 ring-1 ring-white/10">
          <button
            type="button"
            aria-pressed={activeReviewer === 'a'}
            onClick={() => setActiveReviewer('a')}
            className={cn(
              'focus-ring inline-flex h-6 items-center gap-1.5 rounded-full px-2.5 text-[11px] font-semibold transition-all',
              activeReviewer === 'a' ? 'bg-[#dfa24e] text-[#16110b] shadow-sm' : 'text-default-400 hover:text-white',
            )}
          >
            <span>{reviewers.a}</span>
            <span className="tabular rounded-full bg-black/20 px-1.5 text-[10px]">{formatNumber(consensusCounts.votedA)}</span>
          </button>
          <button
            type="button"
            aria-pressed={activeReviewer === 'b'}
            onClick={() => setActiveReviewer('b')}
            className={cn(
              'focus-ring inline-flex h-6 items-center gap-1.5 rounded-full px-2.5 text-[11px] font-semibold transition-all',
              activeReviewer === 'b' ? 'bg-sky-400 text-[#0c1926] shadow-sm' : 'text-default-400 hover:text-white',
            )}
          >
            <span>{reviewers.b}</span>
            <span className="tabular rounded-full bg-black/20 px-1.5 text-[10px]">{formatNumber(consensusCounts.votedB)}</span>
          </button>
        </div>

        <Popover isOpen={namesOpen} onOpenChange={setNamesOpen} placement="bottom-start" offset={6}>
          <PopoverTrigger>
            <button
              type="button"
              aria-label={t('selo.joint.reviewersTitle')}
              title={t('selo.joint.reviewersTitle')}
              className="focus-ring inline-flex h-6 items-center gap-1 rounded-full bg-white/[0.04] px-2 text-[11px] text-default-400 ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.09] hover:text-foreground"
            >
              <Pencil className="size-2.5" aria-hidden />
              <span className="hidden sm:inline">{t('selo.joint.reviewersTitle')}</span>
            </button>
          </PopoverTrigger>
          <PopoverContent className="glass-strong w-[270px] rounded-2xl p-3.5 text-foreground">
            <div className="w-full space-y-2.5">
              <p className="text-xs font-semibold text-foreground">{t('selo.joint.reviewersTitle')}</p>
              <div className="grid grid-cols-2 gap-1.5">
                <input
                  type="text"
                  value={draftReviewerA}
                  onChange={(e) => setDraftReviewerA(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') saveReviewers()
                  }}
                  placeholder={t('selo.joint.defaults.generalA')}
                  aria-label={t('selo.joint.reviewerA')}
                  className="focus-ring h-8 rounded-lg bg-white/[0.06] px-2.5 text-xs text-foreground placeholder:text-default-400"
                />
                <input
                  type="text"
                  value={draftReviewerB}
                  onChange={(e) => setDraftReviewerB(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') saveReviewers()
                  }}
                  placeholder={t('selo.joint.defaults.generalB')}
                  aria-label={t('selo.joint.reviewerB')}
                  className="focus-ring h-8 rounded-lg bg-white/[0.06] px-2.5 text-xs text-foreground placeholder:text-default-400"
                />
              </div>
              <div className="flex flex-wrap gap-1">
                <button
                  type="button"
                  onClick={() => {
                    const a = t('selo.joint.defaults.weddingA')
                    const b = t('selo.joint.defaults.weddingB')
                    setDraftReviewerA(a)
                    setDraftReviewerB(b)
                    saveReviewers(a, b)
                  }}
                  className="rounded-full bg-white/[0.06] px-2.5 py-0.5 text-[11px] text-default-300 transition-colors hover:bg-white/[0.12] hover:text-foreground"
                >
                  {t('selo.joint.defaults.weddingA')} · {t('selo.joint.defaults.weddingB')}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const a = t('selo.joint.defaults.doljanchiA')
                    const b = t('selo.joint.defaults.doljanchiB')
                    setDraftReviewerA(a)
                    setDraftReviewerB(b)
                    saveReviewers(a, b)
                  }}
                  className="rounded-full bg-white/[0.06] px-2.5 py-0.5 text-[11px] text-default-300 transition-colors hover:bg-white/[0.12] hover:text-foreground"
                >
                  {t('selo.joint.defaults.doljanchiA')} · {t('selo.joint.defaults.doljanchiB')}
                </button>
              </div>
              <div className="flex justify-end gap-1.5 pt-0.5">
                <Button size="sm" variant="light" radius="full" onPress={() => setNamesOpen(false)}>
                  {t('common.cancel')}
                </Button>
                <Button size="sm" radius="full" className="btn-brand font-semibold" onPress={() => saveReviewers()}>
                  {t('selo.goal.save')}
                </Button>
              </div>
            </div>
          </PopoverContent>
        </Popover>

        <span className="hidden text-[11px] text-default-400 xl:inline">
          <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">Y</kbd> {t('verdict.selected')} ·{' '}
          <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">N</kbd> {t('marks.reject')} ·{' '}
          <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">Tab</kbd> A↔B
        </span>

        <span className="mx-0.5 hidden h-4 w-px bg-white/10 md:inline-block" aria-hidden />

        <div className="flex flex-wrap items-center gap-1">
          {consensusOptions.map((opt) => {
            const active = consensus === opt.value
            return (
              <button
                key={opt.value}
                type="button"
                aria-pressed={active}
                onClick={() => setConsensus(opt.value)}
                className={cn(
                  'focus-ring inline-flex h-6 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium ring-1 transition-all',
                  active ? opt.activeClass : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.08] hover:text-foreground',
                )}
              >
                <span>{opt.label}</span>
                {opt.count !== undefined && <span className="tabular rounded-full bg-black/25 px-1 text-[10px] font-semibold">{formatNumber(opt.count)}</span>}
              </button>
            )
          })}
        </div>
      </div>

      {consensusCounts.promotableMutual > 0 && (
        <button
          type="button"
          disabled={promoting}
          onClick={() => void handlePromoteMutual()}
          className="focus-ring btn-brand inline-flex h-7 items-center gap-1.5 rounded-full px-3 text-[11px] font-semibold disabled:opacity-50"
        >
          <Sparkles className="size-3.5" aria-hidden />
          <span>{t('selo.joint.promoteBtn', { count: formatNumber(consensusCounts.promotableMutual) })}</span>
        </button>
      )}
    </div>
  )
}
