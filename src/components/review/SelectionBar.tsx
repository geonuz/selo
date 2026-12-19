import { Button, Dropdown, DropdownItem, DropdownMenu, DropdownTrigger, Popover, PopoverContent, PopoverTrigger } from '@heroui/react'
import { Bookmark, Clock, Columns2, Play, RefreshCw, SlidersHorizontal, Sparkles, Target, Users } from 'lucide-react'
import { useEffect, useState } from 'react'
import { resolveReviewerNames } from '@/lib/chapters'
import { cn } from '@/lib/cn'
import type { EventType } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { computeQuotaStatus } from '@/lib/retouch'
import type { ConsensusFilter } from '@/lib/review/view'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'

const QUOTA_PRESETS = [30, 50, 60, 80, 100] as const
const RESERVE_PRESETS = [0, 5, 10] as const
const EVENT_TYPES: EventType[] = ['general', 'wedding', 'doljanchi']

/**
 * Slim bar below the title bar:
 * - Left: 3-stage selection funnel (`전체` -> `1차 찜` -> `최종 확정`) + quick toggles (챕터 균형, 2인 공동 셀렉, 연사 월드컵)
 * - Right: target photo quota gauge with inline popover editor (including reviewer names)
 * - Optional sub-bar when 2-person Joint Mode is active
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
  const analyzedCount = useReviewStore((s) => Object.values(s.photos).filter((p) => p.status === 'analyzed').length)
  const scenesCount = useReviewStore((s) => s.scenes.length)
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)
  const recompute = useReviewStore((s) => s.recompute)
  const recomputing = useReviewStore((s) => s.recomputing)

  const chaptersOpen = useWorkspaceStore((s) => s.chaptersOpen)
  const toggleChapters = useWorkspaceStore((s) => s.toggleChapters)
  const openCompare = useWorkspaceStore((s) => s.openCompare)

  const [open, setOpen] = useState(false)
  const [draftTarget, setDraftTarget] = useState<string>(project?.targetCount ? String(project.targetCount) : '')
  const [draftReserve, setDraftReserve] = useState<number>(project?.reserveCount ?? 0)
  const [draftEvent, setDraftEvent] = useState<EventType>(project?.eventType ?? 'general')
  const [draftReviewerA, setDraftReviewerA] = useState<string>(project?.reviewerA ?? '')
  const [draftReviewerB, setDraftReviewerB] = useState<string>(project?.reviewerB ?? '')

  useEffect(() => {
    if (!open || !project) return
    setDraftTarget(project.targetCount ? String(project.targetCount) : '')
    setDraftReserve(project.reserveCount)
    setDraftEvent(project.eventType)
    setDraftReviewerA(project.reviewerA ?? '')
    setDraftReviewerB(project.reviewerB ?? '')
  }, [open, project])

  if (!project) return null

  const reviewers = resolveReviewerNames(project, t)
  const draftReviewers = resolveReviewerNames({ eventType: draftEvent, reviewerA: '', reviewerB: '' }, t)

  // Unified 4-tier model: quota always tracks the Final Selection (`selected`) bucket.
  const trackedCount = selectedCount
  const trackedLabel = t('review.tabs.selected')

  const quota = project.targetCount ? computeQuotaStatus(trackedCount, project.targetCount, project.reserveCount) : null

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

  const saveGoal = () => {
    const parsed = Number.parseInt(draftTarget.trim(), 10)
    const targetCount = Number.isFinite(parsed) && parsed > 0 ? parsed : null
    void updateProjectMeta({
      targetCount,
      reserveCount: draftReserve,
      eventType: draftEvent,
      reviewerA: draftReviewerA,
      reviewerB: draftReviewerB,
    })
    setOpen(false)
  }

  const saveAndRefillAi = async () => {
    const parsed = Number.parseInt(draftTarget.trim(), 10)
    const targetCount = Number.isFinite(parsed) && parsed > 0 ? parsed : null
    await updateProjectMeta({
      targetCount,
      reserveCount: draftReserve,
      eventType: draftEvent,
      reviewerA: draftReviewerA,
      reviewerB: draftReviewerB,
    })
    await recompute(project.settings)
    setOpen(false)
  }

  const handlePromoteMutual = async () => {
    const count = await promoteMutualPicksToFinal()
    if (count > 0) {
      notify({
        title: t('selo.joint.promotedToast', { count: formatNumber(count) }),
        tone: 'success',
        action: { label: t('marks.undo'), run: () => void useReviewStore.getState().undo() },
      })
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
        : quota.state === 'reserve'
          ? 'text-amber-300'
          : quota.state === 'over'
            ? 'text-rose-400'
            : 'text-[#f0ca8e]'

  const barTone =
    !quota
      ? 'bg-white/20'
      : quota.state === 'exact'
        ? 'bg-emerald-400'
        : quota.state === 'reserve'
          ? 'bg-amber-400'
          : quota.state === 'over'
            ? 'bg-rose-500'
            : 'bg-[#dfa24e]'

  const quotaMessage = quota
    ? quota.state === 'exact'
      ? t('selo.goal.exact')
      : quota.state === 'over'
        ? t('selo.goal.over', { count: formatNumber(quota.delta) })
        : quota.state === 'reserve'
          ? t('selo.goal.reserve', { count: formatNumber(quota.delta) })
          : t('selo.goal.under', { count: formatNumber(Math.abs(quota.delta)) })
    : null

  return (
    <div className="shrink-0 border-b border-white/[0.06] bg-[#141414]">
      <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-1.5">
        <div className="flex flex-wrap items-center gap-1.5">
          {scenesCount >= 2 && (
            <button
              type="button"
              aria-pressed={chaptersOpen}
              onClick={toggleChapters}
              className={cn(
                'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-all duration-150',
                chaptersOpen
                  ? 'bg-sky-500/18 text-sky-200 ring-sky-400/35'
                  : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.07] hover:text-foreground',
              )}
            >
              <Clock className="size-3.5" aria-hidden />
              <span>{t('selo.chapters.toggle')}</span>
            </button>
          )}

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
              onClick={() =>
                void useAppStore.getState().analyze(
                  {
                    ...project,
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
              }
              className="focus-ring inline-flex h-7 items-center gap-1.5 rounded-full bg-[#dfa24e]/18 px-2.5 text-xs font-semibold text-[#f5d7a3] ring-1 ring-[#dfa24e]/45 transition-all duration-150 hover:bg-[#dfa24e]/28"
            >
              <Play className="size-3 fill-current" aria-hidden />
              <span>{t('analysis.resume', { done: formatNumber(analyzedCount), total: formatNumber(totalCount) })}</span>
            </button>
          )}
        </div>

        <Popover isOpen={open} onOpenChange={setOpen} placement="bottom-end" offset={8}>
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
          <PopoverContent className="glass-strong w-[320px] rounded-2xl p-4 text-foreground">
            <div className="w-full space-y-3.5">
              <div className="flex items-center justify-between">
                <p className="text-[13px] font-semibold text-foreground">{t('selo.goal.title')}</p>
                {project.targetCount !== null && (
                  <button
                    type="button"
                    onClick={() => {
                      setDraftTarget('')
                      void updateProjectMeta({ targetCount: null, reserveCount: 0, eventType: draftEvent })
                      setOpen(false)
                    }}
                    className="text-[11px] text-default-400 hover:text-foreground"
                  >
                    {t('selo.goal.clear')}
                  </button>
                )}
              </div>

              <div>
                <p className="mb-1.5 text-[11px] font-medium text-default-400">{t('selo.goal.eventType')}</p>
                <div className="grid grid-cols-3 gap-1">
                  {EVENT_TYPES.map((ev) => (
                    <button
                      key={ev}
                      type="button"
                      onClick={() => setDraftEvent(ev)}
                      className={cn(
                        'focus-ring rounded-lg px-2 py-1.5 text-[11px] font-medium transition-colors',
                        draftEvent === ev ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/50' : 'bg-white/[0.04] text-default-400 hover:bg-white/[0.08] hover:text-foreground',
                      )}
                    >
                      {t(`selo.goal.events.${ev}`)}
                    </button>
                  ))}
                </div>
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

              <div>
                <p className="mb-1.5 text-[11px] font-medium text-default-400">{t('selo.goal.reserveLabel')}</p>
                <div className="flex gap-1.5">
                  {RESERVE_PRESETS.map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() => setDraftReserve(n)}
                      className={cn(
                        'rounded-full px-2.5 py-0.5 text-[11px] font-medium tabular transition-colors',
                        draftReserve === n ? 'bg-amber-500/25 text-amber-200 ring-1 ring-amber-400/40' : 'bg-white/[0.05] text-default-400 hover:bg-white/[0.1]',
                      )}
                    >
                      +{n}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <p className="mb-1.5 text-[11px] font-medium text-default-400">{t('selo.joint.reviewersTitle')}</p>
                <div className="grid grid-cols-2 gap-1.5">
                  <input
                    type="text"
                    value={draftReviewerA}
                    onChange={(e) => setDraftReviewerA(e.target.value)}
                    placeholder={draftReviewers.a}
                    aria-label={t('selo.joint.reviewerA')}
                    className="focus-ring h-8 rounded-lg bg-white/[0.06] px-2.5 text-xs text-foreground placeholder:text-default-400"
                  />
                  <input
                    type="text"
                    value={draftReviewerB}
                    onChange={(e) => setDraftReviewerB(e.target.value)}
                    placeholder={draftReviewers.b}
                    aria-label={t('selo.joint.reviewerB')}
                    className="focus-ring h-8 rounded-lg bg-white/[0.06] px-2.5 text-xs text-foreground placeholder:text-default-400"
                  />
                </div>
              </div>

              {analyzedCount > 0 && Number.parseInt(draftTarget.trim(), 10) > 0 && (
                <div className="border-t border-white/[0.07] pt-3">
                  <button
                    type="button"
                    disabled={recomputing}
                    onClick={() => void saveAndRefillAi()}
                    className="focus-ring flex w-full items-center justify-center gap-1.5 rounded-xl bg-white/[0.05] px-3 py-2 text-xs font-medium text-default-300 ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.1] hover:text-foreground disabled:opacity-50"
                  >
                    <RefreshCw className={cn('size-3.5 text-[#dfa24e]', recomputing && 'animate-spin')} aria-hidden />
                    <span>{t('selo.goal.refillAi', { target: formatNumber(Number.parseInt(draftTarget.trim(), 10)) })}</span>
                  </button>
                  <p className="mt-1.5 text-[11px] leading-snug text-default-400">{t('selo.goal.refillAiHint')}</p>
                </div>
              )}

              <div className="flex justify-end gap-1.5 pt-1">
                <Button size="sm" variant="light" radius="full" onPress={() => setOpen(false)}>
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

      {/* 2-person Collaborative Review sub-bar */}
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

            <span className="hidden text-[11px] text-default-400 xl:inline">
              <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">Y</kbd> {t('verdict.selected')} ·{' '}
              <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">V</kbd> {t('marks.reject')} ·{' '}
              <kbd className="rounded bg-white/10 px-1 py-px font-sans text-[10px] text-white/80">W</kbd> A↔B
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
              onClick={() => void handlePromoteMutual()}
              className="focus-ring btn-brand inline-flex h-7 items-center gap-1.5 rounded-full px-3 text-[11px] font-semibold"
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
