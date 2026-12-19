import { Tooltip } from '@heroui/react'
import { FolderPlus, Images, PanelLeftClose, PanelLeftOpen, Settings, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { ConfirmDialog } from '@/components/ui/ConfirmDialog'
import { cn } from '@/lib/cn'
import type { ProjectSummary } from '@/lib/contract'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { modLabel } from '@/lib/platform'
import { useAppStore } from '@/store/app-store'
import { usePrefsStore } from '@/store/prefs-store'
import { useReviewStore } from '@/store/review-store'

/**
 * Collapsible left workspace navigation rail:
 * - Add a new photo folder (+), switch between workspaces, or remove one from the list.
 * - Settings shortcut pinned at the bottom in both expanded and collapsed states.
 */
export function WorkspaceSidebar() {
  const t = useT()
  const open = usePrefsStore((s) => s.sidebarOpen)
  const toggle = usePrefsStore((s) => s.toggleSidebar)
  const projects = useAppStore((s) => s.projects)
  const opening = useAppStore((s) => s.opening)
  const pickAndOpen = useAppStore((s) => s.pickAndOpen)
  const openProject = useAppStore((s) => s.openProject)
  const removeProject = useAppStore((s) => s.removeProject)
  const openDialog = useAppStore((s) => s.openDialog)
  const activeId = useReviewStore((s) => s.projectId)
  const [confirmRemove, setConfirmRemove] = useState<ProjectSummary | null>(null)

  const handleSelect = (p: ProjectSummary) => {
    if (p.id === activeId) return
    void openProject(p)
  }

  return (
    <aside
      aria-label={t('review.backToProjects')}
      className={cn(
        'flex h-full shrink-0 flex-col border-r border-white/[0.06] bg-[#141414] transition-[width] duration-200 ease-out',
        open ? 'w-[228px]' : 'w-[52px]',
      )}
    >
      {/* Top header: label + add folder + collapse/expand */}
      <div className={cn('flex h-11 shrink-0 items-center border-b border-white/[0.06]', open ? 'justify-between px-2.5' : 'flex-col justify-center gap-1 py-1.5 h-auto')}>
        {open ? (
          <>
            <span className="truncate pl-1 text-[11px] font-semibold uppercase tracking-[0.06em] text-default-400">
              {t('review.backToProjects')}
            </span>
            <div className="flex items-center gap-0.5">
              <Tooltip content={t('home.chooseFolder')} placement="bottom" delay={300} closeDelay={0}>
                <button
                  type="button"
                  disabled={Boolean(opening)}
                  aria-label={t('home.chooseFolder')}
                  onClick={() => void pickAndOpen()}
                  className="focus-ring flex size-7 items-center justify-center rounded-lg text-default-400 transition-colors hover:bg-white/[0.08] hover:text-foreground disabled:opacity-40"
                >
                  <FolderPlus className="size-4" />
                </button>
              </Tooltip>
              <Tooltip content={t('common.close')} placement="bottom" delay={300} closeDelay={0}>
                <button
                  type="button"
                  aria-label="사이드바 접기"
                  aria-expanded={true}
                  onClick={toggle}
                  className="focus-ring flex size-7 items-center justify-center rounded-lg text-default-400 transition-colors hover:bg-white/[0.08] hover:text-foreground"
                >
                  <PanelLeftClose className="size-4" />
                </button>
              </Tooltip>
            </div>
          </>
        ) : (
          <>
            <Tooltip content={t('review.backToProjects')} placement="right" delay={250} closeDelay={0}>
              <button
                type="button"
                aria-label="사이드바 펼치기"
                aria-expanded={false}
                onClick={toggle}
                className="focus-ring flex size-8 items-center justify-center rounded-lg text-default-400 transition-colors hover:bg-white/[0.08] hover:text-foreground"
              >
                <PanelLeftOpen className="size-4" />
              </button>
            </Tooltip>
            <Tooltip content={t('home.chooseFolder')} placement="right" delay={250} closeDelay={0}>
              <button
                type="button"
                disabled={Boolean(opening)}
                aria-label={t('home.chooseFolder')}
                onClick={() => void pickAndOpen()}
                className="focus-ring flex size-8 items-center justify-center rounded-lg text-default-400 transition-colors hover:bg-white/[0.08] hover:text-foreground disabled:opacity-40"
              >
                <FolderPlus className="size-4" />
              </button>
            </Tooltip>
          </>
        )}
      </div>

      {/* Scrollable workspace list */}
      <div className={cn('min-h-0 flex-1 overflow-y-auto', open ? 'space-y-1 p-2' : 'flex flex-col items-center gap-1.5 py-2')}>
        {projects.map((p) => {
          const active = p.id === activeId
          const hasAnalysis = Boolean(p.analyzedAt) || (p.analyzedCount ?? 0) > 0
          const subline = hasAnalysis
            ? `${t('common.photos', { count: p.photoCount })} · ${t('home.kept', { count: p.counts.selected })}`
            : `${t('common.photos', { count: p.photoCount })} · ${t('home.notSorted')}`

          if (!open) {
            return (
              <Tooltip key={p.id} content={`${p.name} (${subline})`} placement="right" delay={200} closeDelay={0}>
                <button
                  type="button"
                  aria-current={active ? 'page' : undefined}
                  onClick={() => handleSelect(p)}
                  className={cn(
                    'focus-ring relative flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-white/[0.05] text-xs font-semibold transition-colors',
                    active ? 'ring-2 ring-[#dfa24e] text-[#f5d7a3]' : 'ring-1 ring-white/[0.08] text-default-400 hover:ring-white/25 hover:text-foreground',
                  )}
                >
                  {p.coverThumbUrl ? (
                    <img src={p.coverThumbUrl} alt="" loading="lazy" decoding="async" draggable={false} className="h-full w-full object-cover" />
                  ) : (
                    <span>{p.name.slice(0, 2)}</span>
                  )}
                </button>
              </Tooltip>
            )
          }

          return (
            <div
              key={p.id}
              className={cn(
                'group/ws relative flex items-center gap-2 rounded-xl p-1.5 transition-colors',
                active
                  ? 'bg-[#dfa24e]/14 ring-1 ring-[#dfa24e]/35'
                  : 'hover:bg-white/[0.05]',
              )}
            >
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => handleSelect(p)}
                className="focus-ring flex min-w-0 flex-1 items-center gap-2 rounded-lg text-left"
              >
                <span className="relative flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-black/45 ring-1 ring-white/[0.08]">
                  {p.coverThumbUrl ? (
                    <img src={p.coverThumbUrl} alt="" loading="lazy" decoding="async" draggable={false} className="h-full w-full object-cover" />
                  ) : (
                    <Images className="size-3.5 text-default-500" aria-hidden />
                  )}
                </span>
                <span className="min-w-0 flex-1">
                  <span className={cn('block truncate text-[12.5px] leading-tight', active ? 'font-semibold text-[#f5d7a3]' : 'font-medium text-foreground')}>
                    {p.name}
                  </span>
                  <span className="tabular mt-0.5 block truncate text-[10.5px] leading-tight text-default-400">
                    {formatNumber(p.photoCount)}장{hasAnalysis ? ` · ${t('home.kept', { count: p.counts.selected })}` : ''}
                  </span>
                </span>
              </button>
              <Tooltip content={t('home.forget')} placement="right" delay={300} closeDelay={0}>
                <button
                  type="button"
                  aria-label={`${p.name} ${t('home.forget')}`}
                  onClick={(e) => {
                    e.stopPropagation()
                    setConfirmRemove(p)
                  }}
                  className="focus-ring flex size-6 shrink-0 items-center justify-center rounded-md text-default-500 opacity-0 transition-opacity hover:bg-rose-500/15 hover:text-rose-300 focus:opacity-100 group-hover/ws:opacity-100"
                >
                  <Trash2 className="size-3.5" />
                </button>
              </Tooltip>
            </div>
          )
        })}
      </div>

      {/* Bottom pinned settings button */}
      <div className="shrink-0 border-t border-white/[0.06] p-2">
        {open ? (
          <button
            type="button"
            onClick={() => openDialog('settings')}
            className="focus-ring flex h-9 w-full items-center gap-2 rounded-xl px-2.5 text-[12.5px] font-medium text-default-400 transition-colors hover:bg-white/[0.06] hover:text-foreground"
          >
            <Settings className="size-4 shrink-0" aria-hidden />
            <span className="flex-1 truncate text-left">{t('settings.title')}</span>
            <kbd className="font-sans text-[10px] text-default-500">{modLabel()},</kbd>
          </button>
        ) : (
          <Tooltip content={`${t('settings.title')} (${modLabel()},)`} placement="right" delay={200} closeDelay={0}>
            <button
              type="button"
              aria-label={t('settings.title')}
              onClick={() => openDialog('settings')}
              className="focus-ring mx-auto flex size-8 items-center justify-center rounded-lg text-default-400 transition-colors hover:bg-white/[0.08] hover:text-foreground"
            >
              <Settings className="size-4" />
            </button>
          </Tooltip>
        )}
      </div>

      <ConfirmDialog
        open={Boolean(confirmRemove)}
        title={confirmRemove ? t('home.forgetTitle', { name: confirmRemove.name }) : ''}
        body={t('home.forgetBody')}
        confirmLabel={t('common.remove')}
        danger
        onConfirm={() => {
          if (confirmRemove) void removeProject(confirmRemove.id)
        }}
        onClose={() => setConfirmRemove(null)}
      />
    </aside>
  )
}
