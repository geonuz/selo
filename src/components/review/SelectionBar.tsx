import { Dropdown, DropdownItem, DropdownMenu, DropdownTrigger } from '@heroui/react'
import { Bookmark, Columns2, Play, SlidersHorizontal, Users } from 'lucide-react'
import { useState } from 'react'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { computeQuotaStatus } from '@/lib/retouch'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'
import { JointReviewBar } from './JointReviewBar'
import { QuotaPopover } from './QuotaPopover'

/**
 * Slim bar below the title bar:
 * - Left: Collaborative Review (`함께 선별`) + Focus Curate (`집중 선별`) + Resume analysis
 * - Right: Target photo quota gauge with clean inline popover editor
 * - Optional sub-bar when Collaborative Review is active (with inline reviewer name editor)
 */
export function SelectionBar() {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const jointMode = useReviewStore((s) => s.jointMode)
  const setJointMode = useReviewStore((s) => s.setJointMode)
  const stageCounts = useReviewStore((s) => s.stageCounts)
  const tabCounts = useReviewStore((s) => s.tabCounts)
  const consensusCounts = useReviewStore((s) => s.consensusCounts)
  const selectedCount = stageCounts.selected
  const totalCount = useReviewStore((s) => s.dateOrder.length)
  const analyzedCount = tabCounts.selected + tabCounts.alternative + tabCounts.toReview + tabCounts.rejected

  const openCompare = useWorkspaceStore((s) => s.openCompare)

  const [resuming, setResuming] = useState(false)

  if (!project) return null

  const quota = project.targetCount ? computeQuotaStatus(selectedCount, project.targetCount, 0) : null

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

        <QuotaPopover project={project} quota={quota} analyzed={analyzedCount > 0} />
      </div>

      {jointMode && <JointReviewBar project={project} />}
    </div>
  )
}
