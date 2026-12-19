import { Button, Tooltip } from '@heroui/react'
import { Award, CircleCheck, Columns2, Info, Loader, ScanFace, Sparkles, StickyNote, TriangleAlert } from 'lucide-react'
import { memo, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { DecisionDot, DECISION_ICON, DECISION_TEXT } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { isImageDecoded } from '@/hooks/use-large-preview'
import type { FaceView, PhotoView, ScoreBreakdown } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { formatAperture, formatBytes, formatCaptureDate, formatFocal, formatNumber, formatPercent } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { appendRetouchPreset, assessRetouchability, reasonRetouchability, RETOUCH_NOTE_PRESET_KEYS } from '@/lib/retouch'
import { effectiveSort, groupOrder } from '@/lib/review/view'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'
import { CloseUps } from './CloseUps'

function Section({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="border-b border-default-200/60 px-5 py-4 last:border-b-0 dark:border-white/[0.06]">
      <div className="mb-3 flex items-center justify-between">
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-default-400">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  )
}

function Bar({ label, value, help }: { label: string; value: number | null; help?: string }) {
  const t = useT()
  const low = value !== null && value < 0.4
  return (
    <div className="flex items-center gap-3">
      {help ? (
        <Tooltip content={<p className="max-w-[240px] py-0.5 text-xs leading-snug">{help}</p>} delay={300} closeDelay={0} placement="top">
          <span tabIndex={0} className="focus-ring inline-flex w-[88px] shrink-0 cursor-help items-center gap-1 rounded text-[13px] text-default-600">
            {label}
            <Info className="size-3 text-default-400" aria-hidden />
          </span>
        </Tooltip>
      ) : (
        <span className="w-[88px] shrink-0 text-[13px] text-default-600">{label}</span>
      )}
      <span className="h-1.5 flex-1 overflow-hidden rounded-full bg-default-100 dark:bg-white/[0.06]">
        {value !== null && (
          <span
            className={cn('block h-full rounded-full transition-[width] duration-500 ease-out', low ? 'bg-danger/75' : 'bg-[#b87725] dark:bg-[#dfa24e]')}
            style={{ width: `${Math.max(3, value * 100)}%` }}
          />
        )}
      </span>
      <span className={cn('tabular w-9 text-right text-xs', low ? 'text-danger' : 'text-default-500')}>{value === null ? t('inspector.notAvailable') : formatPercent(value)}</span>
    </div>
  )
}

function Field({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-[11px] text-default-400">{label}</dt>
      <dd className="selectable truncate text-[13px] text-foreground">{value ?? '—'}</dd>
    </div>
  )
}

const BREAKDOWN: (keyof ScoreBreakdown)[] = ['focus', 'exposure', 'eyes', 'smile', 'aesthetic', 'uniqueness']

/** Right panel of the loupe: decision and reasons, score, close-ups, EXIF, file. */
export const Inspector = memo(function Inspector({ photo, previewUrl, onFocusFace, onHoverFace }: { photo: PhotoView; previewUrl: string | null; onFocusFace: (face: FaceView) => void; onHoverFace: (index: number | null) => void }) {
  const t = useT()
  const group = useReviewStore((s) => {
    const gid = photo.assessment?.groupId
    return gid === null || gid === undefined ? undefined : s.groups[gid]
  })
  // The burst in the grid's order (capture order by date), as ⌥← ⌥→ walk it.
  const framesKey = useReviewStore((s) => (group ? groupOrder(group, effectiveSort(s.filters.sort, s.search.hits), s).join('\n') : ''))
  const frames = useMemo(() => (framesKey ? framesKey.split('\n') : []), [framesKey])
  const a = photo.assessment
  const retouchability = a ? assessRetouchability(a.reasons) : null
  const Icon = DECISION_ICON[photo.decision]
  const userFlag = photo.mark.flag !== 'none'
  const aspect = photo.width && photo.height ? photo.width / photo.height : 1.5
  const megapixels = photo.width && photo.height ? (photo.width * photo.height) / 1e6 : null
  const ext = photo.fileName.split('.').pop()?.toUpperCase() ?? ''

  return (
    <aside aria-label={t('inspector.title')} className="flex h-full w-[340px] shrink-0 flex-col overflow-y-auto border-l border-default-200/60 bg-background dark:border-white/[0.06]">
      <Section title={t('inspector.decision')}>
        {photo.status !== 'analyzed' ? (
          <p className="flex items-center gap-2 text-[13px] text-default-500">
            <Loader className="size-4 animate-spin" aria-hidden />
            {t('inspector.pending')}
          </p>
        ) : (
          <>
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className={cn('flex items-center gap-2 text-lg font-semibold', DECISION_TEXT[photo.decision])}>
                  <Icon className="size-5" aria-hidden />
                  {t(`verdict.${photo.decision}`)}
                </p>
                <p className="mt-0.5 text-xs text-default-500">
                  {userFlag ? t('verdict.yourChoice') : t('verdict.aiChoice')}
                  {userFlag &&
                    a &&
                    a.verdict !==
                      (photo.decision === 'selected'
                        ? 'keep'
                        : photo.decision === 'alternative'
                          ? 'alternate'
                          : photo.decision === 'rejected'
                            ? 'reject'
                            : 'maybe') && (
                    <span className="text-default-400">
                      {' '}
                      ·{' '}
                      {t('verdict.aiWas', {
                        decision: t(
                          `verdict.${
                            a.verdict === 'keep'
                              ? 'selected'
                              : a.verdict === 'alternate'
                                ? 'alternative'
                                : a.verdict === 'reject'
                                  ? 'rejected'
                                  : 'toReview'
                          }`,
                        ),
                      })}
                    </span>
                  )}
                </p>
              </div>
              {a && (
                <div className="text-right">
                  <p className="tabular text-[26px] font-semibold leading-none text-foreground">{formatNumber(Math.round(a.score))}</p>
                  <p className="mt-1 text-[10px] uppercase tracking-wide text-default-400">{t('inspector.score')}</p>
                </div>
              )}
            </div>
            <div className="mt-4">
              {retouchability && (
                <div
                  className={cn(
                    'mb-3 flex items-start gap-2 rounded-xl px-3 py-2 text-xs leading-snug',
                    retouchability === 'unrecoverable'
                      ? 'bg-rose-500/12 text-rose-200 ring-1 ring-rose-500/25'
                      : 'bg-sky-500/12 text-sky-200 ring-1 ring-sky-400/25',
                  )}
                >
                  {retouchability === 'unrecoverable' ? (
                    <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-rose-400" aria-hidden />
                  ) : (
                    <Sparkles className="mt-0.5 size-3.5 shrink-0 text-sky-400" aria-hidden />
                  )}
                  <div>
                    <span className="font-semibold">
                      {t(retouchability === 'unrecoverable' ? 'selo.retouch.unrecoverableBadge' : 'selo.retouch.retouchableBadge')}
                    </span>
                    <p className="mt-0.5 text-[11px] opacity-85">
                      {t(retouchability === 'unrecoverable' ? 'selo.retouch.unrecoverableTip' : 'selo.retouch.retouchableTip')}
                    </p>
                  </div>
                </div>
              )}
              {a && a.reasons.length > 0 ? (
                <ul className="space-y-2.5">
                  {a.reasons.map((r) => {
                    const kind = reasonRetouchability(r)
                    return (
                      <li key={r} className="flex gap-2.5">
                        <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-md bg-default-100 text-default-600 dark:bg-white/[0.06]">
                          <ReasonIcon reason={r} className="size-3.5" />
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="flex items-center gap-1.5 text-[13px] font-medium text-foreground">
                            <span>{t(`reason.${r}`)}</span>
                            {kind !== 'neutral' && (
                              <span
                                className={cn(
                                  'rounded-full px-1.5 py-px text-[10px] font-semibold',
                                  kind === 'unrecoverable' ? 'bg-rose-500/20 text-rose-300' : 'bg-sky-500/20 text-sky-300',
                                )}
                              >
                                {t(kind === 'unrecoverable' ? 'selo.retouch.unrecoverableBadge' : 'selo.retouch.retouchableBadge')}
                              </span>
                            )}
                          </span>
                          <span className="block text-xs leading-snug text-default-500">{t(`reasonDetail.${r}`)}</span>
                        </span>
                      </li>
                    )
                  })}
                </ul>
              ) : (
                <p className="flex items-center gap-2 text-[13px] text-success">
                  <CircleCheck className="size-4" aria-hidden />
                  {t('inspector.noIssues')}
                </p>
              )}
            </div>
            {a && (
              <div className="mt-5 space-y-2.5">
                {BREAKDOWN.filter((k) => k !== 'smile' || a.breakdown.smile != null).map((k) => (
                  // The aesthetic only ranks: say so where it shows.
                  <Bar
                    key={k}
                    label={t(`inspector.breakdown.${k}`)}
                    value={a.breakdown[k] ?? null}
                    help={k === 'aesthetic' ? t('inspector.aestheticHelp') : undefined}
                  />
                ))}
              </div>
            )}
          </>
        )}
      </Section>

      <Section title={t('selo.retouch.noteTitle')} aside={photo.mark.retouchNote.trim() && <StickyNote className="size-3.5 text-amber-400" aria-hidden />}>
        <RetouchNoteEditor photo={photo} />
      </Section>

      <Section title={t('inspector.closeUps')} aside={photo.faces.length > 0 && <span className="tabular text-xs text-default-400">{photo.faces.length}</span>}>
        <CloseUps faces={photo.faces} src={(previewUrl && isImageDecoded(previewUrl) ? previewUrl : null) ?? photo.thumbUrl} aspect={aspect} onFocusFace={onFocusFace} onHover={onHoverFace} />
        {photo.faces.length >= 2 && (
          <Button
            size="sm"
            variant="flat"
            radius="lg"
            className="mt-3 w-full bg-[#dfa24e]/12 text-xs font-semibold text-[#b87725] hover:bg-[#dfa24e]/20 dark:bg-[#dfa24e]/18 dark:text-[#f5d7a3]"
            startContent={<ScanFace className="size-3.5" />}
            onPress={() => useWorkspaceStore.getState().setFaceAuditOpen(true)}
          >
            {t('selo.faceAudit.openBtn', { count: formatNumber(photo.faces.length) })}
          </Button>
        )}
      </Section>

      {group && group.photoIds.length > 1 && (
        <Section
          title={t('inspector.group')}
          aside={
            <span className="tabular text-xs text-default-500">
              {t('inspector.groupRank', {
                pos: frames.indexOf(photo.id) + 1,
                rank: Math.max(1, group.photoIds.indexOf(photo.id) + 1),
                count: frames.length,
              })}
            </span>
          }
        >
          <GroupStrip ids={frames} best={group.photoIds[0]} current={photo.id} />
          <Button
            size="sm"
            variant="flat"
            radius="lg"
            className="mt-3 w-full bg-[#dfa24e]/10 text-[13px] text-[#b87725] hover:bg-[#dfa24e]/20 dark:bg-[#dfa24e]/18 dark:text-[#f5d7a3]"
            startContent={<Columns2 className="size-4" />}
            onPress={() => useWorkspaceStore.getState().openCompare(group.photoIds)}
          >
            {t('inspector.compareGroup')} <kbd className="ml-1 font-sans text-[11px] opacity-60">C</kbd>
          </Button>
        </Section>
      )}

      <Section title={t('inspector.capture')}>
        <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
          <Field label={t('inspector.camera')} value={photo.exif.camera} />
          <Field label={t('inspector.lens')} value={photo.exif.lens} />
          <Field label={t('inspector.iso')} value={photo.exif.iso !== null ? formatNumber(photo.exif.iso) : null} />
          <Field label={t('inspector.shutter')} value={photo.exif.shutter ? `${photo.exif.shutter} s` : null} />
          <Field label={t('inspector.aperture')} value={formatAperture(photo.exif.aperture)} />
          <Field label={t('inspector.focal')} value={formatFocal(photo.exif.focalLength)} />
          <div className="col-span-2">
            <Field label={t('inspector.date')} value={photo.capturedAt !== null ? formatCaptureDate(photo.capturedAt) : null} />
          </div>
        </dl>
      </Section>

      <Section title={t('inspector.file')}>
        <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
          <div className="col-span-2">
            <Field label={t('inspector.path')} value={<span className="font-mono text-xs">{photo.relPath}</span>} />
          </div>
          <Field label={t('inspector.format')} value={photo.hasRaw && photo.hasJpeg ? t('inspector.rawJpeg') : ext} />
          <Field label={t('inspector.size')} value={formatBytes(photo.sizeBytes)} />
          <div className="col-span-2">
            <Field
              label={t('inspector.dimensions')}
              value={
                photo.width && photo.height
                  ? `${formatNumber(photo.width)} × ${formatNumber(photo.height)}${megapixels ? ` · ${t('inspector.megapixels', { value: formatNumber(megapixels, undefined, { maximumFractionDigits: 1 }) })}` : ''}`
                  : null
              }
            />
          </div>
        </dl>
      </Section>
    </aside>
  )
})

/**
 * Per-photo retouching note with quick preset chips.
 * Saves on blur, preset click, or ⌘/Ctrl+Enter.
 */
function RetouchNoteEditor({ photo }: { photo: PhotoView }) {
  const t = useT()
  const mark = useReviewStore((s) => s.mark)
  const [draft, setDraft] = useState(photo.mark.retouchNote)
  const pendingRef = useRef({ photoId: photo.id, draft: photo.mark.retouchNote, saved: photo.mark.retouchNote })

  const flush = useCallback(
    (photoId: string, value: string, saved: string) => {
      const trimmed = value.trim()
      if (trimmed === saved.trim()) return
      pendingRef.current.saved = trimmed
      void mark({ retouchNote: trimmed }, { ids: [photoId], advance: false })
    },
    [mark],
  )

  useEffect(() => {
    const prev = pendingRef.current
    if (prev.photoId !== photo.id) {
      flush(prev.photoId, prev.draft, prev.saved)
    }
    pendingRef.current = { photoId: photo.id, draft: photo.mark.retouchNote, saved: photo.mark.retouchNote }
    setDraft(photo.mark.retouchNote)
  }, [photo.id, photo.mark.retouchNote, flush])

  useEffect(() => {
    return () => {
      const prev = pendingRef.current
      flush(prev.photoId, prev.draft, prev.saved)
    }
  }, [flush])

  const commit = (value: string) => {
    flush(photo.id, value, pendingRef.current.saved)
  }

  const updateDraft = (value: string) => {
    pendingRef.current.draft = value
    setDraft(value)
  }

  const addPreset = (phrase: string) => {
    const next = appendRetouchPreset(draft, phrase)
    updateDraft(next)
    commit(next)
  }

  return (
    <div className="space-y-2.5">
      <textarea
        rows={2}
        value={draft}
        onChange={(e) => updateDraft(e.target.value)}
        onBlur={() => commit(draft)}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
            e.preventDefault()
            commit(draft)
            e.currentTarget.blur()
          }
        }}
        placeholder={t('selo.retouch.notePlaceholder')}
        className="focus-ring w-full resize-none rounded-xl bg-default-100/80 px-3 py-2 text-xs leading-relaxed text-foreground placeholder:text-default-400 dark:bg-white/[0.05]"
      />
      <div className="flex flex-wrap gap-1">
        {RETOUCH_NOTE_PRESET_KEYS.map((key) => {
          const phrase = t(`selo.retouch.presets.${key}`)
          const active = draft.includes(phrase)
          return (
            <button
              key={key}
              type="button"
              onClick={() => addPreset(phrase)}
              className={cn(
                'focus-ring rounded-full px-2 py-0.5 text-[11px] transition-colors',
                active
                  ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45'
                  : 'bg-default-100 text-default-600 hover:bg-default-200 dark:bg-white/[0.05] dark:text-default-400 dark:hover:bg-white/[0.1] dark:hover:text-foreground',
              )}
            >
              + {phrase}
            </button>
          )
        })}
      </div>
    </div>
  )
}

const GROUP_STRIP_WINDOW = 21

const GroupStripTile = memo(function GroupStripTile({
  id,
  index,
  isBest,
  isCurrent,
}: {
  id: string
  index: number
  isBest: boolean
  isCurrent: boolean
}) {
  const t = useT()
  const p = useReviewStore((s) => s.photos[id])
  if (!p) return null
  return (
    <button
      type="button"
      data-frame={id}
      onClick={() => useReviewStore.getState().focus(id)}
      aria-label={`${p.fileName}, ${t(`verdict.${p.decision}`)}${isBest ? `, ${t('compare.best')}` : ''}`}
      aria-current={isCurrent}
      className={cn(
        'focus-ring photo-well relative h-12 w-[68px] shrink-0 overflow-hidden rounded-md transition-opacity',
        isCurrent ? 'ring-2 ring-[#b87725] dark:ring-[#f0ca8e]' : 'opacity-70 hover:opacity-100',
      )}
    >
      {p.thumbUrl && <img src={p.thumbUrl} alt="" loading="lazy" decoding="async" className={cn('h-full w-full object-cover', p.decision === 'rejected' && 'opacity-50')} draggable={false} />}
      <span className="absolute left-1 top-1 rounded bg-black/55 px-1 text-[9px] font-semibold text-white tabular">{index + 1}</span>
      {isBest && (
        <span className="absolute right-1 top-1 flex size-4 items-center justify-center rounded-full bg-[#dfa24e] text-[#16110b]">
          <Award className="size-2.5" aria-hidden />
        </span>
      )}
      <span className="absolute bottom-1 left-1 flex rounded-full bg-black/55 p-[3px]">
        <DecisionDot decision={p.decision} user={p.mark.flag !== 'none'} pending={p.status !== 'analyzed'} size={6} />
      </span>
    </button>
  )
})

/**
 * Sliding window of the burst around the current frame (avoids mounting 80+
 * image nodes or subscribing to the entire photos map).
 */
function GroupStrip({ ids, best, current }: { ids: string[]; best: string; current: string }) {
  const ref = useRef<HTMLDivElement>(null)
  const curIdx = Math.max(0, ids.indexOf(current))
  const half = Math.floor(GROUP_STRIP_WINDOW / 2)
  const start = Math.max(0, Math.min(ids.length - GROUP_STRIP_WINDOW, curIdx - half))
  const end = Math.min(ids.length, start + GROUP_STRIP_WINDOW)
  const windowed = ids.slice(start, end)

  useEffect(() => {
    const strip = ref.current
    const frame = strip?.querySelector<HTMLElement>(`[data-frame="${CSS.escape(current)}"]`)
    if (!strip || !frame) return
    const left = frame.offsetLeft - (strip.clientWidth - frame.offsetWidth) / 2
    strip.scrollLeft = Math.max(0, left)
  }, [current, start])

  return (
    <div ref={ref} className="relative flex items-center gap-1.5 overflow-x-auto px-0.5 pb-1.5 pt-0.5">
      {start > 0 && <span className="tabular shrink-0 px-1 text-[10px] text-default-400">+{formatNumber(start)}</span>}
      {windowed.map((id, offset) => (
        <GroupStripTile key={id} id={id} index={start + offset} isBest={id === best} isCurrent={id === current} />
      ))}
      {end < ids.length && <span className="tabular shrink-0 px-1 text-[10px] text-default-400">+{formatNumber(ids.length - end)}</span>}
    </div>
  )
}
