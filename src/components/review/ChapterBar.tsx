import { Button, Popover, PopoverContent, PopoverTrigger, Tooltip } from '@heroui/react'
import { AlertTriangle, Clock, Pencil } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { computeChapterStats, formatChapterTime, getChapterPresets, type ChapterStat } from '@/lib/chapters'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useLanguage, useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'

const SEGMENT_COLORS = [
  'bg-[#dfa24e]',
  'bg-sky-400',
  'bg-emerald-400',
  'bg-rose-400',
  'bg-amber-300',
  'bg-teal-400',
  'bg-indigo-400',
] as const

function ChapterRenamePopover({
  chapter,
  presets,
  onSave,
}: {
  chapter: ChapterStat
  presets: readonly string[]
  onSave: (label: string) => void
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState(chapter.label)

  useEffect(() => {
    if (open) setDraft(chapter.label)
  }, [open, chapter.label])

  const commit = (val: string) => {
    onSave(val.trim())
    setOpen(false)
  }

  return (
    <Popover isOpen={open} onOpenChange={setOpen} placement="bottom-start" offset={6}>
      <PopoverTrigger>
        <button
          type="button"
          aria-label={t('selo.chapters.renameTitle')}
          title={t('selo.chapters.renameTitle')}
          onClick={(e) => e.stopPropagation()}
          className="focus-ring -mr-1 flex size-5 items-center justify-center rounded-full text-default-400 opacity-60 transition-opacity hover:bg-white/15 hover:text-white hover:opacity-100"
        >
          <Pencil className="size-2.5" aria-hidden />
        </button>
      </PopoverTrigger>
      <PopoverContent className="glass-strong w-[260px] rounded-2xl p-3.5 text-foreground" onClick={(e) => e.stopPropagation()}>
        <div className="w-full space-y-2.5">
          <div className="flex items-center justify-between">
            <p className="text-xs font-semibold text-foreground">{t('selo.chapters.renameTitle')}</p>
            {chapter.isCustom && (
              <button
                type="button"
                onClick={() => commit('')}
                className="text-[11px] text-default-400 hover:text-foreground"
              >
                {t('selo.chapters.renameReset')}
              </button>
            )}
          </div>
          <input
            type="text"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commit(draft)
            }}
            placeholder={t('selo.chapters.renamePlaceholder')}
            className="focus-ring h-8 w-full rounded-lg bg-white/[0.07] px-2.5 text-xs text-foreground placeholder:text-default-400"
          />
          <div>
            <p className="mb-1 text-[10px] font-medium text-default-400">{t('selo.chapters.presets')}</p>
            <div className="flex flex-wrap gap-1">
              {presets.map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => commit(p)}
                  className={cn(
                    'rounded-full px-2 py-0.5 text-[11px] transition-colors',
                    draft === p ? 'bg-[#dfa24e] font-semibold text-[#16110b]' : 'bg-white/[0.06] text-default-400 hover:bg-white/[0.12] hover:text-foreground',
                  )}
                >
                  {p}
                </button>
              ))}
            </div>
          </div>
          <div className="flex justify-end gap-1.5 pt-0.5">
            <Button size="sm" variant="light" radius="full" onPress={() => setOpen(false)}>
              {t('common.cancel')}
            </Button>
            <Button size="sm" radius="full" className="btn-brand font-semibold" onPress={() => commit(draft)}>
              {t('selo.goal.save')}
            </Button>
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}

/**
 * Automatic timeline chapter strip & selection balance dashboard.
 * Splits photos by capture-time gaps, lets non-pro users rename sections
 * (e.g. 신부대기실, 본식, 원판) and spots chapters with 0 picks at a glance.
 */
export function ChapterBar() {
  const t = useT()
  const lang = useLanguage()
  const project = useReviewStore((s) => s.project)
  const scenes = useReviewStore((s) => s.scenes)
  const photos = useReviewStore((s) => s.photos)
  const activeSceneId = useReviewStore((s) => s.filters.sceneId)
  const setScene = useReviewStore((s) => s.setScene)
  const updateProjectMeta = useReviewStore((s) => s.updateProjectMeta)

  const mode = 'selected' as const

  const chapters = useMemo(() => {
    if (!project || scenes.length < 2) return []
    return computeChapterStats(
      scenes,
      photos,
      project.sceneLabels ?? {},
      project.eventType,
      mode,
      (n) => t('selo.chapters.fallback', { n }),
      t('selo.chapters.untimed'),
      lang,
    )
  }, [project, scenes, photos, mode, t, lang])

  if (!project || chapters.length < 2) return null

  const presets = getChapterPresets(project.eventType, lang)
  const totalPicked = chapters.reduce((sum, c) => sum + c.picked, 0)
  const hasImbalance = chapters.some((c) => c.needsAttention)

  const renameChapter = (sceneId: number, label: string) => {
    void updateProjectMeta({ sceneLabels: { [String(sceneId)]: label } })
  }

  return (
    <div className="shrink-0 border-b border-white/[0.06] bg-[#131313] px-4 py-1.5">
      <div className="flex items-center gap-2">
        <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto pb-0.5">
          <button
            type="button"
            aria-pressed={activeSceneId === null}
            onClick={() => setScene(null)}
            className={cn(
              'focus-ring inline-flex h-7 shrink-0 items-center gap-1.5 rounded-full px-2.5 text-[11px] font-medium ring-1 transition-colors',
              activeSceneId === null
                ? 'bg-white/[0.12] text-white ring-white/20'
                : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.08] hover:text-foreground',
            )}
          >
            <Clock className="size-3" aria-hidden />
            {t('selo.chapters.all')}
          </button>

          {chapters.map((ch, idx) => {
            const active = activeSceneId === ch.id
            const time = formatChapterTime(ch.startMs, ch.endMs)
            const badgeNum = String(idx + 1).padStart(2, '0')
            return (
              <div
                key={ch.id}
                className={cn(
                  'inline-flex h-7 shrink-0 items-center gap-1 rounded-full pl-1.5 pr-1.5 text-[11px] font-medium ring-1 transition-all',
                  active
                    ? 'bg-[#dfa24e]/20 text-[#f5d7a3] ring-[#dfa24e]/55'
                    : ch.needsAttention
                      ? 'bg-amber-500/10 text-amber-200 ring-amber-400/35 hover:bg-amber-500/15'
                      : 'bg-white/[0.03] text-default-400 ring-white/[0.06] hover:bg-white/[0.08] hover:text-foreground',
                )}
              >
                <button
                  type="button"
                  aria-pressed={active}
                  onClick={() => setScene(active ? null : ch.id)}
                  className="focus-ring inline-flex h-full items-center gap-1.5 rounded-full"
                >
                  <span
                    className={cn(
                      'tabular inline-flex h-4 min-w-[18px] items-center justify-center rounded-full px-1 text-[9px] font-bold tracking-tight',
                      active ? 'bg-[#dfa24e] text-[#16110b]' : 'bg-white/[0.1] text-default-300',
                    )}
                    aria-hidden
                  >
                    {badgeNum}
                  </span>
                  <span className="max-w-[120px] truncate">{ch.label}</span>
                  {time && <span className="hidden text-[10px] opacity-55 sm:inline">{time}</span>}
                  <span className={cn('tabular rounded-full px-1.5 py-px text-[10px] font-semibold', ch.needsAttention ? 'bg-amber-500/20 text-amber-200' : 'bg-black/25')}>
                    {formatNumber(ch.picked)}/{formatNumber(ch.total)}
                  </span>
                  {ch.needsAttention && (
                    <AlertTriangle className="size-3 shrink-0 text-amber-400" aria-label={t('selo.chapters.emptyWarning')} />
                  )}
                </button>
                <ChapterRenamePopover chapter={ch} presets={presets} onSave={(label) => renameChapter(ch.id, label)} />
              </div>
            )
          })}
        </div>

        {hasImbalance && (
          <span className="hidden shrink-0 items-center gap-1 rounded-full bg-amber-500/12 px-2 py-0.5 text-[10px] font-medium text-amber-300 ring-1 ring-amber-400/25 lg:inline-flex">
            <AlertTriangle className="size-3" aria-hidden />
            {t('selo.chapters.imbalanceHint')}
          </span>
        )}
      </div>

      {/* Segmented chapter selection balance bar */}
      {totalPicked > 0 && (
        <div className="mt-1.5 flex h-1.5 w-full overflow-hidden rounded-full bg-white/[0.06]" role="group" aria-label={t('selo.chapters.toggle')}>
          {chapters.map((ch, idx) => {
            if (ch.picked === 0) return null
            const pct = Math.max(2, ch.share * 100)
            const color = SEGMENT_COLORS[idx % SEGMENT_COLORS.length]
            return (
              <Tooltip
                key={ch.id}
                content={`${ch.label} · ${t('selo.chapters.pickedOf', { picked: formatNumber(ch.picked), total: formatNumber(ch.total) })} (${Math.round(ch.share * 100)}%)`}
                delay={150}
                closeDelay={0}
                placement="bottom"
              >
                <button
                  type="button"
                  aria-label={`${ch.label}: ${ch.picked}`}
                  onClick={() => setScene(activeSceneId === ch.id ? null : ch.id)}
                  className={cn(
                    'h-full border-r border-[#131313] last:border-r-0 transition-opacity hover:opacity-100',
                    color,
                    activeSceneId !== null && activeSceneId !== ch.id ? 'opacity-30' : 'opacity-85',
                  )}
                  style={{ width: `${pct}%` }}
                />
              </Tooltip>
            )
          })}
        </div>
      )}
    </div>
  )
}
