import { Button, Popover, PopoverContent, PopoverTrigger } from '@heroui/react'
import { BadgeCheck, Heart, LayoutGrid, SlidersHorizontal, Target } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cn } from '@/lib/cn'
import type { EventType } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { computeQuotaStatus } from '@/lib/retouch'
import type { FunnelFilter } from '@/lib/review/view'
import { useReviewStore } from '@/store/review-store'

const QUOTA_PRESETS = [30, 50, 60, 80, 100] as const
const RESERVE_PRESETS = [0, 5, 10] as const
const EVENT_TYPES: EventType[] = ['general', 'wedding', 'doljanchi']

/**
 * Slim bar below the title bar:
 * - Left: 3-stage selection funnel (`전체` -> `1차 찜` -> `최종 확정`)
 * - Right: target photo quota gauge with inline popover editor
 */
export function SelectionBar() {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const funnel = useReviewStore((s) => s.filters.funnel)
  const setFunnel = useReviewStore((s) => s.setFunnel)
  const stageCounts = useReviewStore((s) => s.stageCounts)
  const selectedCount = useReviewStore((s) => s.tabCounts.selected)
  const totalCount = useReviewStore((s) => s.dateOrder.length)
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)

  const [open, setOpen] = useState(false)
  const [draftTarget, setDraftTarget] = useState<string>(project?.targetCount ? String(project.targetCount) : '')
  const [draftReserve, setDraftReserve] = useState<number>(project?.reserveCount ?? 0)
  const [draftEvent, setDraftEvent] = useState<EventType>(project?.eventType ?? 'general')

  useEffect(() => {
    if (!open || !project) return
    setDraftTarget(project.targetCount ? String(project.targetCount) : '')
    setDraftReserve(project.reserveCount)
    setDraftEvent(project.eventType)
  }, [open, project])

  if (!project) return null

  // Once the user starts promoting photos to Final, track Final against the quota;
  // before that, track Selected (or Shortlist if shortlisted) so the gauge is immediately useful.
  const trackedCount = stageCounts.final > 0 ? stageCounts.final : stageCounts.shortlist > 0 ? stageCounts.shortlist : selectedCount
  const trackedLabel =
    stageCounts.final > 0
      ? t('selo.funnel.final')
      : stageCounts.shortlist > 0
        ? t('selo.funnel.shortlist')
        : t('review.tabs.selected')

  const quota = project.targetCount ? computeQuotaStatus(trackedCount, project.targetCount, project.reserveCount) : null

  const saveGoal = () => {
    const parsed = Number.parseInt(draftTarget.trim(), 10)
    const targetCount = Number.isFinite(parsed) && parsed > 0 ? parsed : null
    void updateProjectMeta({ targetCount, reserveCount: draftReserve, eventType: draftEvent })
    setOpen(false)
  }

  const funnelOptions: { value: FunnelFilter; label: string; count: number; icon: typeof LayoutGrid; activeClass: string }[] = [
    {
      value: 'all',
      label: t('selo.funnel.all'),
      count: totalCount,
      icon: LayoutGrid,
      activeClass: 'bg-white/[0.12] text-white ring-white/15',
    },
    {
      value: 'shortlist',
      label: t('selo.funnel.shortlist'),
      count: stageCounts.shortlist,
      icon: Heart,
      activeClass: 'bg-rose-500/20 text-rose-200 ring-rose-400/40',
    },
    {
      value: 'final',
      label: t('selo.funnel.final'),
      count: stageCounts.final,
      icon: BadgeCheck,
      activeClass: 'bg-[#5840f0]/30 text-[#d8d0ff] ring-[#8d7df5]/50',
    },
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
            : 'text-[#b6abff]'

  const barTone =
    !quota
      ? 'bg-white/20'
      : quota.state === 'exact'
        ? 'bg-emerald-400'
        : quota.state === 'reserve'
          ? 'bg-amber-400'
          : quota.state === 'over'
            ? 'bg-rose-500'
            : 'bg-[#7c6af0]'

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
    <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/[0.05] bg-[#141414]/90 px-4 py-1.5">
      <nav aria-label={t('selo.funnel.label')} className="flex items-center gap-1.5">
        {funnelOptions.map((opt) => {
          const Icon = opt.icon
          const active = funnel === opt.value
          return (
            <button
              key={opt.value}
              type="button"
              aria-pressed={active}
              onClick={() => setFunnel(opt.value)}
              className={cn(
                'focus-ring inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium ring-1 transition-all duration-150',
                active ? opt.activeClass : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.07] hover:text-foreground',
              )}
            >
              <Icon className={cn('size-3.5', opt.value === 'shortlist' && active && 'fill-current')} aria-hidden />
              <span>{opt.label}</span>
              <span className="tabular rounded-full bg-black/25 px-1.5 py-px text-[11px] font-semibold">{formatNumber(opt.count)}</span>
            </button>
          )
        })}
      </nav>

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
        <PopoverContent className="glass-strong w-[310px] rounded-2xl p-4 text-foreground">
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
                      draftEvent === ev ? 'bg-[#5840f0]/25 text-white ring-1 ring-[#7c6af0]/50' : 'bg-white/[0.04] text-default-400 hover:bg-white/[0.08] hover:text-foreground',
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
                      draftTarget === String(n) ? 'bg-[#5840f0] text-white' : 'bg-white/[0.05] text-default-400 hover:bg-white/[0.1] hover:text-foreground',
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
  )
}
