import { Button, Tooltip } from '@heroui/react'
import { CircleCheck, Columns2, Info, Loader, ScanFace, Sparkles, StickyNote, TriangleAlert } from 'lucide-react'
import { memo, useMemo, type ReactNode } from 'react'
import { DECISION_ICON, DECISION_TEXT } from '@/components/ui/Decision'
import { ReasonIcon } from '@/components/ui/ReasonIcon'
import { isImageDecoded } from '@/hooks/use-large-preview'
import type { FaceView, PhotoView, ScoreBreakdown } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { formatAperture, formatBytes, formatCaptureDate, formatFocal, formatNumber, formatPercent } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { assessRetouchability, reasonRetouchability } from '@/lib/retouch'
import { VERDICT_TO_DECISION } from '@/lib/review/decision'
import { effectiveSort, groupOrder } from '@/lib/review/view'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'
import { CloseUps } from './CloseUps'
import { GroupStrip } from './GroupStrip'
import { RetouchNoteEditor } from './RetouchNoteEditor'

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
                    VERDICT_TO_DECISION[a.verdict] !== photo.decision && (
                    <span className="text-default-400">
                      {' '}
                      ·{' '}
                      {t('verdict.aiWas', {
                        decision: t(`verdict.${VERDICT_TO_DECISION[a.verdict]}`),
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
