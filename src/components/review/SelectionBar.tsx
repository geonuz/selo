import { Columns2, Play, Users } from 'lucide-react'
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

export function SelectionBar() {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const jointMode = useReviewStore((s) => s.jointMode)
  const setJointMode = useReviewStore((s) => s.setJointMode)
  const tab = useReviewStore((s) => s.filters.tab)
  const visibleCount = useReviewStore((s) => s.visibleIds.length)
  const tabCounts = useReviewStore((s) => s.tabCounts)
  const consensusCounts = useReviewStore((s) => s.consensusCounts)
  const selectedCount = useReviewStore((s) => s.selectedCount)
  const totalCount = useReviewStore((s) => s.dateOrder.length)
  const analyzedCount = tabCounts.selected + tabCounts.alternative + tabCounts.toReview + tabCounts.rejected

  const openCompare = useWorkspaceStore((s) => s.openCompare)

  const [resuming, setResuming] = useState(false)

  if (!project) return null

  const quota = project.targetCount ? computeQuotaStatus(selectedCount, project.targetCount) : null

  const bucket = tab === 'all' || tab === 'duplicates' ? null : tab
  const canCurate = bucket !== null && visibleCount >= 2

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

          <button
            type="button"
            aria-disabled={!canCurate}
            title={canCurate ? t('selo.worldcup.startTip', { label: t(`verdict.${bucket}`) }) : t('selo.worldcup.pickTab')}
            onClick={() => canCurate && openCompare(useReviewStore.getState().visibleIds, bucket)}
            className={cn(
              'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-all duration-150',
              canCurate
                ? 'bg-[#dfa24e]/16 text-[#f5d7a3] ring-[#dfa24e]/40 hover:bg-[#dfa24e]/25'
                : 'cursor-default bg-white/[0.03] text-default-400 opacity-60 ring-white/[0.06]',
            )}
          >
            <Columns2 className="size-3.5" aria-hidden />
            <span>{t('selo.worldcup.startBtn')}</span>
            {canCurate && (
              <span className="tabular rounded-full bg-black/25 px-1.5 py-px text-[10px] font-semibold">
                {t(`verdict.${bucket}`)} {formatNumber(visibleCount)}
              </span>
            )}
          </button>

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
