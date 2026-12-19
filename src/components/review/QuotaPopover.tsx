import { Button, Popover, PopoverContent, PopoverTrigger } from '@heroui/react'
import { RefreshCw, SlidersHorizontal, Target } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cn } from '@/lib/cn'
import type { ProjectSummary } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { parseTargetCount, type QuotaStatus } from '@/lib/retouch'
import { useReviewStore } from '@/store/review-store'
import { QuotaPresets } from './QuotaPresets'

/** Gauge of the photos selected against the target, with its editor. `analyzed`: the AI can refill the selection. */
export function QuotaPopover({ project, quota, analyzed }: { project: ProjectSummary; quota: QuotaStatus | null; analyzed: boolean }) {
  const t = useT()
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)
  const recompute = useReviewStore((s) => s.recompute)
  const recomputing = useReviewStore((s) => s.recomputing)
  const [goalOpen, setGoalOpen] = useState(false)
  const [draftTarget, setDraftTarget] = useState<string>(project.targetCount ? String(project.targetCount) : '')
  const [savingGoal, setSavingGoal] = useState(false)
  const draftCount = parseTargetCount(draftTarget)

  useEffect(() => {
    if (!goalOpen) return
    setDraftTarget(project.targetCount ? String(project.targetCount) : '')
  }, [goalOpen, project.targetCount])

  const saveGoal = () => {
    void updateProjectMeta({ targetCount: draftCount, reserveCount: 0 })
    setGoalOpen(false)
  }

  const saveAndRefillAi = async () => {
    if (savingGoal) return
    setSavingGoal(true)
    try {
      await updateProjectMeta({ targetCount: draftCount, reserveCount: 0 })
      await recompute(project.settings)
      setGoalOpen(false)
    } catch {
      notify({ title: t('errors.generic'), tone: 'danger' })
    } finally {
      setSavingGoal(false)
    }
  }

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
    <Popover isOpen={goalOpen} onOpenChange={setGoalOpen} placement="bottom-end" offset={8}>
      <PopoverTrigger>
        <button
          type="button"
          className="focus-ring flex h-7 items-center gap-2.5 rounded-full bg-white/[0.04] px-3 text-xs ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.08]"
        >
          <Target className={cn('size-3.5 shrink-0', quotaTone)} aria-hidden />
          {quota ? (
            <>
              <span className="text-default-400">{t('review.tabs.selected')}</span>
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
              <QuotaPresets value={draftTarget} onPick={setDraftTarget} />
            </div>
          </div>

          {analyzed && draftCount !== null && (
            <div className="border-t border-white/[0.07] pt-3">
              <button
                type="button"
                disabled={recomputing || savingGoal}
                onClick={() => void saveAndRefillAi()}
                className="focus-ring flex w-full items-center justify-center gap-1.5 rounded-xl bg-white/[0.05] px-3 py-2 text-xs font-medium text-default-300 ring-1 ring-white/[0.08] transition-colors hover:bg-white/[0.1] hover:text-foreground disabled:opacity-50"
              >
                <RefreshCw className={cn('size-3.5 text-[#dfa24e]', (recomputing || savingGoal) && 'animate-spin')} aria-hidden />
                <span>{t('selo.goal.refillAi', { target: formatNumber(draftCount) })}</span>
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
  )
}
