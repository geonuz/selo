import { Button, Dropdown, DropdownItem, DropdownMenu, DropdownTrigger, Popover, PopoverContent, PopoverTrigger } from '@heroui/react'
import { Bookmark, Columns2, Pencil, Play, RefreshCw, SlidersHorizontal, Sparkles, Target, Users } from 'lucide-react'
import { useEffect, useState } from 'react'
import { resolveReviewerNames } from '@/lib/review/decision'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { computeQuotaStatus } from '@/lib/retouch'
import type { ConsensusFilter } from '@/lib/review/view'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'

const QUOTA_PRESETS = [30, 50, 60, 80, 100] as const

/**
 * Slim bar below the title bar:
 * - Left: Collaborative Review (`함께 선별`) + Focus Curate (`집중 선별`) + Resume analysis
 * - Right: Target photo quota gauge with clean inline popover editor
 * - Optional sub-bar when Collaborative Review is active (with inline reviewer name editor)
 */
export function SelectionBar() {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const consensus = useReviewStore((s) => s.filters.consensus)
  const setConsensus = useReviewStore((s) => s.setConsensus)
  const jointMode = useReviewStore((s) => s.jointMode)
  const setJointMode = useReviewStore((s) => s.setJointMode)
  const activeReviewer = useReviewStore((s) => s.activeReviewer)
  const setActiveReviewer = useReviewStore((s) => s.setActiveReviewer)
  const promoteMutualPicksToFinal = useReviewStore((s) => s.promoteMutualPicksToFinal)
  const stageCounts = useReviewStore((s) => s.stageCounts)
  const tabCounts = useReviewStore((s) => s.tabCounts)
  const consensusCounts = useReviewStore((s) => s.consensusCounts)
  const selectedCount = stageCounts.selected
  const totalCount = useReviewStore((s) => s.dateOrder.length)
  const analyzedCount = tabCounts.selected + tabCounts.alternative + tabCounts.toReview + tabCounts.rejected
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)
  const recompute = useReviewStore((s) => s.recompute)
  const recomputing = useReviewStore((s) => s.recomputing)

  const openCompare = useWorkspaceStore((s) => s.openCompare)

  const [goalOpen, setGoalOpen] = useState(false)
  const [draftTarget, setDraftTarget] = useState<string>(project?.targetCount ? String(project.targetCount) : '')

  const [namesOpen, setNamesOpen] = useState(false)
  const [draftReviewerA, setDraftReviewerA] = useState<string>(project?.reviewerA ?? '')
  const [draftReviewerB, setDraftReviewerB] = useState<string>(project?.reviewerB ?? '')

  useEffect(() => {
    if (!goalOpen || !project) return
    setDraftTarget(project.targetCount ? String(project.targetCount) : '')
  }, [goalOpen, project])

  useEffect(() => {
    if (!namesOpen || !project) return
    setDraftReviewerA(project.reviewerA ?? '')
    setDraftReviewerB(project.reviewerB ?? '')
  }, [namesOpen, project])

  if (!project) return null

  const reviewers = resolveReviewerNames(project, t)
  const trackedCount = selectedCount
  const trackedLabel = t('review.tabs.selected')
  const quota = project.targetCount ? computeQuotaStatus(trackedCount, project.targetCount, 0) : null
  const promotableMutualCount = consensusCounts.promotableMutual

  const canPromoteWorldCup = tabCounts.alternative >= 2
  const canTrimWorldCup = Boolean(quota && quota.delta > 0 && selectedCount >= 2)

  const launchPromoteWorldCup = () => {
    const state = useReviewStore.getState()
    const ids = state.dateOrder
      .filter((id) => state.photos[id]?.status === 'analyzed' && state.photos[id]?.decision === 'alternative')
      .sort((a, b) => (state.photos[b]?.assessment?.score ?? 0) - (state.photos[a]?.assessment?.score ?? 0))
    if (ids.length >= 2) openCompare(ids, 'promote')
  }

  const launchTrimWorldCup = () => {
    const state = useReviewStore.getState()
    const ids = state.dateOrder
      .filter((id) => state.photos[id]?.status === 'analyzed' && state.photos[id]?.decision === 'selected')
      .sort((a, b) => (state.photos[a]?.assessment?.score ?? 0) - (state.photos[b]?.assessment?.score ?? 0))
    if (ids.length >= 2) openCompare(ids, 'trim')
  }

  const [savingGoal, setSavingGoal] = useState(false)
  const [promoting, setPromoting] = useState(false)
  const [resuming, setResuming] = useState(false)

  const saveGoal = () => {
    const parsed = Number.parseInt(draftTarget.trim(), 10)
    const targetCount = Number.isFinite(parsed) && parsed > 0 ? parsed : null
    void updateProjectMeta({ targetCount, reserveCount: 0 })
    setGoalOpen(false)
  }

  const saveAndRefillAi = async () => {
    if (savingGoal) return
    setSavingGoal(true)
    try {
      const parsed = Number.parseInt(draftTarget.trim(), 10)
      const targetCount = Number.isFinite(parsed) && parsed > 0 ? parsed : null
      await updateProjectMeta({ targetCount, reserveCount: 0 })
      await recompute(project.settings)
      setGoalOpen(false)
    } catch {
      notify({ title: t('errors.generic'), tone: 'danger' })
    } finally {
      setSavingGoal(false)
    }
  }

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

  const quotaTone =
    !quota
      ? 'text-default-400'
      : quota.state === 'exact'
        ? 'text-emerald-400'
        : quota.state === 'over'
          ? 'text-rose-400'
          : 'text-[#f0ca8e]'

  const barTone =
    !quota
      ? 'bg-white/20'
      : quota.state === 'exact'
        ? 'bg-emerald-400'
        : quota.state === 'over'
          ? 'bg-rose-500'
          : 'bg-[#dfa24e]'

  const quotaMessage = quota
    ? quota.state === 'exact'
      ? t('selo.goal.exact')
      : quota.state === 'over'
        ? t('selo.goal.over', { count: formatNumber(quota.delta) })
        : t('selo.goal.under', { count: formatNumber(Math.abs(quota.delta)) })
    : null

  return (
    <div className="shrink-0 border-b border-white/[0.06] bg-[#141414]">
      <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-1.5">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            aria-pressed={jointMode}
            onClick={() => setJointMode(!jointMode)}
            className={cn(
              'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-all duration-150',
              jointMode
                ? 'bg-emerald-500/20 text-emerald-200 ring-emerald-400/45'
                : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.07] hover:text-foreground',
            )}
          >
            <Users className="size-3.5" aria-hidden />
            <span>{t('selo.joint.toggle')}</span>
            {consensusCounts.bothPick > 0 && !jointMode && (
              <span className="tabular rounded-full bg-emerald-500/25 px-1.5 py-px text-[10px] font-semibold text-emerald-200">
                {formatNumber(consensusCounts.bothPick)}
              </span>
            )}
          </button>

          {canPromoteWorldCup && canTrimWorldCup ? (
            <Dropdown placement="bottom-start">
              <DropdownTrigger>
                <button
                  type="button"
                  className="focus-ring inline-flex h-7 items-center gap-1.5 rounded-full bg-[#dfa24e]/16 px-2.5 text-xs font-medium text-[#f5d7a3] ring-1 ring-[#dfa24e]/40 transition-all duration-150 hover:bg-[#dfa24e]/25"
                >
                  <Columns2 className="size-3.5" aria-hidden />
                  <span>{t('selo.worldcup.startBtn')}</span>
                </button>
              </DropdownTrigger>
              <DropdownMenu aria-label={t('selo.worldcup.startBtn')} variant="flat">
                <DropdownItem key="trim" startContent={<SlidersHorizontal className="size-4 text-[#dfa24e]" />} onPress={launchTrimWorldCup}>
                  {t('selo.worldcup.menuTrim', { current: formatNumber(selectedCount), target: formatNumber(project.targetCount ?? 0) })}
                </DropdownItem>
                <DropdownItem key="promote" startContent={<Bookmark className="size-4 text-sky-300" />} onPress={launchPromoteWorldCup}>
                  {t('selo.worldcup.menuPromote', { count: formatNumber(tabCounts.alternative) })}
                </DropdownItem>
              </DropdownMenu>
            </Dropdown>
          ) : canTrimWorldCup ? (
            <button
              type="button"
              onClick={launchTrimWorldCup}
              className="focus-ring inline-flex h-7 items-center gap-1.5 rounded-full bg-[#dfa24e]/16 px-2.5 text-xs font-medium text-[#f5d7a3] ring-1 ring-[#dfa24e]/40 transition-all duration-150 hover:bg-[#dfa24e]/25"
            >
              <Columns2 className="size-3.5" aria-hidden />
              <span>{t('selo.worldcup.menuTrim', { current: formatNumber(selectedCount), target: formatNumber(project.targetCount ?? 0) })}</span>
            </button>
          ) : canPromoteWorldCup ? (
            <button
              type="button"
              onClick={launchPromoteWorldCup}
              className="focus-ring inline-flex h-7 items-center gap-1.5 rounded-full bg-white/[0.03] px-2.5 text-xs font-medium text-default-400 ring-1 ring-white/[0.06] transition-all duration-150 hover:bg-[#dfa24e]/16 hover:text-[#f5d7a3] hover:ring-[#dfa24e]/40"
            >
              <Columns2 className="size-3.5" aria-hidden />
              <span>{t('selo.worldcup.startBtn')}</span>
              <span className="tabular rounded-full bg-black/25 px-1.5 py-px text-[10px] font-semibold">{formatNumber(tabCounts.alternative)}</span>
            </button>
          ) : null}

          {!project.analyzedAt && analyzedCount < totalCount && (
            <button
              type="button"
              disabled={resuming}
              onClick={async () => {
                if (resuming) return
                setResuming(true)
                try {
                  await useAppStore.getState().analyze(
                    {
                      ...project,
                      photoCount: totalCount,
                      analyzedCount,
                      counts: {
                        selected: tabCounts.selected,
                        alternative: tabCounts.alternative,
                        toReview: tabCounts.toReview,
                        rejected: tabCounts.rejected,
                      },
                    },
                    project.settings,
                    false,
                  )
                } finally {
                  setResuming(false)
                }
              }}
              className="focus-ring inline-flex h-7 items-center gap-1.5 rounded-full bg-[#dfa24e]/18 px-2.5 text-xs font-semibold text-[#f5d7a3] ring-1 ring-[#dfa24e]/45 transition-all duration-150 hover:bg-[#dfa24e]/28 disabled:opacity-50"
            >
              <Play className="size-3 fill-current" aria-hidden />
              <span>{t('analysis.resume', { done: formatNumber(analyzedCount), total: formatNumber(totalCount) })}</span>
            </button>
          )}
        </div>

        <Popover isOpen={goalOpen} onOpenChange={setGoalOpen} placement="bottom-end" offset={8}>
          <PopoverTrigger>
            <button
              type="button"
              className="focus-ring flex h-7 items-center gap-2.5 rounded-full bg-white/[0.04] px-3 text-xs ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.08]"
            >
              <Target className={cn('size-3.5 shrink-0', quotaTone)} aria-hidden />
              {quota ? (
                <>
                  <span className="text-default-400">{trackedLabel}</span>
                  <span className="tabular font-semibold text-foreground">
                    {t('selo.goal.gauge', { current: formatNumber(quota.current), target: formatNumber(quota.target) })}
                  </span>
                  <span className="hidden h-1.5 w-20 overflow-hidden rounded-full bg-white/10 sm:inline-block" aria-hidden>
                    <span className={cn('block h-full rounded-full transition-[width] duration-300', barTone)} style={{ width: `${Math.max(4, quota.ratio * 100)}%` }} />
                  </span>
                  <span className={cn('hidden text-[11px] font-medium md:inline', quotaTone)}>{quotaMessage}</span>
                </>
              ) : (
                <span className="inline-flex items-center gap-1.5 text-default-400">
                  <span>{t('selo.goal.setGoal')}</span>
                  <SlidersHorizontal className="size-3 opacity-60" aria-hidden />
                </span>
              )}
            </button>
          </PopoverTrigger>
          <PopoverContent className="glass-strong w-[300px] rounded-2xl p-4 text-foreground">
            <div className="w-full space-y-3.5">
              <div className="flex items-center justify-between">
                <p className="text-[13px] font-semibold text-foreground">{t('selo.goal.title')}</p>
                {project.targetCount !== null && (
                  <button
                    type="button"
                    onClick={() => {
                      setDraftTarget('')
                      void updateProjectMeta({ targetCount: null, reserveCount: 0 })
                      setGoalOpen(false)
                    }}
                    className="text-[11px] text-default-400 hover:text-foreground"
                  >
                    {t('selo.goal.clear')}
                  </button>
                )}
              </div>

              <div>
                <p className="mb-1.5 text-[11px] font-medium text-default-400">{t('selo.goal.targetLabel')}</p>
                <div className="flex items-center gap-2">
                  <input
                    type="number"
                    min={1}
                    max={9999}
                    value={draftTarget}
                    onChange={(e) => setDraftTarget(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') saveGoal()
                    }}
                    placeholder={t('selo.goal.targetPlaceholder')}
                    className="focus-ring h-8 w-full rounded-lg bg-white/[0.06] px-2.5 text-xs text-foreground placeholder:text-default-400"
                  />
                </div>
                <div className="mt-1.5 flex flex-wrap gap-1">
                  {QUOTA_PRESETS.map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() => setDraftTarget(String(n))}
                      className={cn(
                        'rounded-full px-2 py-0.5 text-[11px] font-medium tabular transition-colors',
                        draftTarget === String(n) ? 'bg-[#dfa24e] font-semibold text-[#16110b]' : 'bg-white/[0.05] text-default-400 hover:bg-white/[0.1] hover:text-foreground',
                      )}
                    >
                      {n}
                    </button>
                  ))}
                </div>
              </div>

              {analyzedCount > 0 && Number.parseInt(draftTarget.trim(), 10) > 0 && (
                <div className="border-t border-white/[0.07] pt-3">
                  <button
                    type="button"
                    disabled={recomputing || savingGoal}
                    onClick={() => void saveAndRefillAi()}
                    className="focus-ring flex w-full items-center justify-center gap-1.5 rounded-xl bg-white/[0.05] px-3 py-2 text-xs font-medium text-default-300 ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.1] hover:text-foreground disabled:opacity-50"
                  >
                    <RefreshCw className={cn('size-3.5 text-[#dfa24e]', (recomputing || savingGoal) && 'animate-spin')} aria-hidden />
                    <span>{t('selo.goal.refillAi', { target: formatNumber(Number.parseInt(draftTarget.trim(), 10)) })}</span>
                  </button>
                  <p className="mt-1.5 text-[11px] leading-snug text-default-400">{t('selo.goal.refillAiHint')}</p>
                </div>
              )}

              <div className="flex justify-end gap-1.5 pt-1">
                <Button size="sm" variant="light" radius="full" onPress={() => setGoalOpen(false)}>
                  {t('common.cancel')}
                </Button>
                <Button size="sm" radius="full" className="btn-brand font-semibold" onPress={saveGoal}>
                  {t('selo.goal.save')}
                </Button>
              </div>
            </div>
          </PopoverContent>
        </Popover>
      </div>

      {/* 2-person Collaborative Review sub-bar with inline reviewer name editor */}
      {jointMode && (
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

          {promotableMutualCount > 0 && (
            <button
              type="button"
              disabled={promoting}
              onClick={() => void handlePromoteMutual()}
              className="focus-ring btn-brand inline-flex h-7 items-center gap-1.5 rounded-full px-3 text-[11px] font-semibold disabled:opacity-50"
            >
              <Sparkles className="size-3.5" aria-hidden />
              <span>{t('selo.joint.promoteBtn', { count: formatNumber(promotableMutualCount) })}</span>
            </button>
          )}
        </div>
      )}
    </div>
  )
}
