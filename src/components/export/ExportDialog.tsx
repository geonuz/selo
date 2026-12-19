import { Button, Modal, ModalBody, ModalContent, ModalFooter } from '@heroui/react'
import { AnimatePresence, motion } from 'framer-motion'
import {
  Archive,
  Check,
  ChevronDown,
  ClipboardCopy,
  FileSpreadsheet,
  FileText,
  FolderInput,
  FolderOpen,
  HardDrive,
  Images,
  LayoutGrid,
  Tags,
  type LucideIcon,
} from 'lucide-react'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { DecisionDot } from '@/components/ui/Decision'
import type { ExportOptions, ExportScope } from '@/lib/contract'
import { api } from '@/lib/api'
import { cn } from '@/lib/cn'
import { formatBytes, formatNumber, shortenPath } from '@/lib/format'
import { useI18nStore, useT } from '@/lib/i18n'
import { formatSelectionList, matchesExportScope } from '@/lib/retouch'
import { useAppStore } from '@/store/app-store'
import { useExportStore } from '@/store/export-store'
import { DEFAULT_XMP_MAPPING, usePrefsStore, xmpExportMapping } from '@/store/prefs-store'
import { useReviewStore } from '@/store/review-store'
import { ExportReportView, ExportRunning } from './ExportProgress'
import { XmpMapping } from './XmpMapping'

export const DEFAULT_EXPORT: ExportOptions = {
  xmp: { enabled: false, rating: DEFAULT_XMP_MAPPING.rating, label: DEFAULT_XMP_MAPPING.label, keepUserMarks: true },
  copySelected: { enabled: false, destination: null, includeRaw: true, includeJpeg: true, keepStructure: true },
  moveRejected: { enabled: false, folderName: '_selo_rejected' },
  fileList: true,
  scope: 'selected',
  retouchCsv: true,
  contactSheet: false,
  zipSelected: { enabled: false, destination: null, includeRaw: true, includeJpeg: true },
}

/** Last choices of the session, so a second export starts where the first ended. */
let remembered: ExportOptions | null = null

export function ExportDialog() {
  const open = useAppStore((s) => s.dialog === 'export')
  const close = useAppStore((s) => s.closeDialog)
  const phase = useExportStore((s) => s.phase)
  const background = useExportStore((s) => s.background)
  // Opened again (the title bar's pill, the Export button) while photos are
  // sent, or after they were sent in the background: the dialog shows them.
  useEffect(() => {
    if (open && background) useExportStore.getState().show()
  }, [open, background])
  const dismiss = () => {
    if (phase === 'exporting') return
    close()
    // Photos on their way to Pelli: the upload goes on, the title bar shows it.
    if (phase === 'uploading') useExportStore.getState().hide()
    else useExportStore.getState().reset()
  }
  return (
    <Modal
      isOpen={open}
      onClose={dismiss}
      isDismissable={phase !== 'exporting'}
      isKeyboardDismissDisabled={phase === 'exporting'}
      hideCloseButton
      size="2xl"
      radius="lg"
      backdrop="blur"
      scrollBehavior="inside"
      classNames={{ base: 'glass-strong max-h-[calc(100vh-48px)] rounded-[28px] text-foreground [@media(max-height:760px)]:max-h-[calc(100vh-24px)]', backdrop: 'bg-black/50' }}
    >
      <ModalContent>{(onClose) => <ExportContent onClose={onClose} />}</ModalContent>
    </Modal>
  )
}

/**
 * One output: the whole card is the switch, details unfold when it is on.
 * With an `action` (sign in, see the plans), the card is not a switch: the
 * action sits where the check would.
 */
function OutputCard({
  icon: Icon,
  title,
  body,
  on = false,
  disabled = false,
  onToggle,
  action,
  children,
}: {
  icon: LucideIcon
  title: string
  body: ReactNode
  on?: boolean
  disabled?: boolean
  onToggle?: (on: boolean) => void
  action?: ReactNode
  children?: ReactNode
}) {
  const head = (
    <>
      <span className={cn('flex size-11 shrink-0 items-center justify-center rounded-xl transition-[background-color,color,box-shadow] duration-300', on ? 'brand-fill' : 'bg-white/[0.06] text-default-500')}>
        <Icon className="size-5" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-[15px] font-semibold text-foreground">{title}</span>
        <span className="mt-0.5 block text-[13px] leading-snug text-default-500">{body}</span>
      </span>
    </>
  )
  return (
    <div className={cn('glass rounded-2xl', onToggle && !action && 'glass-hover', on && 'glass-selected', disabled && 'opacity-50')}>
      {action !== undefined || !onToggle ? (
        <div className="flex w-full items-center gap-4 rounded-2xl p-4 text-left">
          {head}
          {action}
        </div>
      ) : (
        <button
          type="button"
          role="switch"
          aria-checked={on}
          disabled={disabled}
          onClick={() => onToggle(!on)}
          className="focus-ring flex w-full items-center gap-4 rounded-2xl p-4 text-left"
        >
          {head}
          <span className={cn('flex size-6 shrink-0 items-center justify-center rounded-full border transition-[background-color,border-color,color] duration-300', on ? 'border-transparent bg-[#dfa24e] text-[#16110b]' : 'border-white/20 text-transparent')}>
            <AnimatePresence initial={false}>
              {on && (
                <motion.span initial={{ opacity: 0, scale: 0.25, filter: 'blur(4px)' }} animate={{ opacity: 1, scale: 1, filter: 'blur(0px)' }} exit={{ opacity: 0, scale: 0.25, filter: 'blur(4px)' }} transition={{ type: 'spring', duration: 0.3, bounce: 0 }}>
                  <Check className="size-3.5" strokeWidth={3.2} />
                </motion.span>
              )}
            </AnimatePresence>
          </span>
        </button>
      )}
      <AnimatePresence initial={false}>
        {on && children && (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: 'auto', opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }} className="overflow-hidden">
            <div className="px-4 pb-4 pl-[76px]">{children}</div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}

function ExportContent({ onClose }: { onClose: () => void }) {
  const t = useT()
  const project = useReviewStore((s) => s.project)
  const photos = useReviewStore((s) => s.photos)
  const dateOrder = useReviewStore((s) => s.dateOrder)
  const phase = useExportStore((s) => s.phase)
  const run = useExportStore((s) => s.run)

  const [options, setOptions] = useState<ExportOptions>(() => {
    const base = remembered ?? DEFAULT_EXPORT
    const savedScope = base.scope ?? 'selected'
    // Keep only the two unified scopes (`selected` or `selectedAndAlternative`).
    if (savedScope === 'selectedAndAlternative') return base
    return { ...base, scope: 'selected' }
  })
  const [separator, setSeparator] = useState<'newline' | 'comma'>('newline')
  const [withExtension, setWithExtension] = useState(false)
  const [includeNotes, setIncludeNotes] = useState(true)
  const [copiedList, setCopiedList] = useState(false)
  const [proOpen, setProOpen] = useState(false)

  useEffect(() => {
    remembered = options
  }, [options])

  const scope: ExportScope = options.scope ?? 'selected'

  const { counts, scopedPhotos, scopedBytes } = useMemo(() => {
    const c = { selected: 0, alternative: 0, toReview: 0, rejected: 0, total: 0, raw: 0, final: 0, shortlistAndFinal: 0 }
    const scoped = []
    let bytes = 0
    for (const id of dateOrder) {
      const p = photos[id]
      if (!p) continue
      c.total += 1
      if (p.hasRaw) c.raw += 1
      if (p.mark.stage === 'final') {
        c.final += 1
        c.shortlistAndFinal += 1
      } else if (p.mark.stage === 'shortlist') {
        c.shortlistAndFinal += 1
      }
      if (p.status === 'analyzed') c[p.decision] += 1
      if (matchesExportScope(p, scope)) {
        scoped.push(p)
        bytes += p.sizeBytes
      }
    }
    return { counts: c, scopedPhotos: scoped, scopedBytes: bytes }
  }, [photos, dateOrder, scope])

  const quickListText = useMemo(
    () => formatSelectionList(scopedPhotos, { separator, withExtension, includeNotes }),
    [scopedPhotos, separator, withExtension, includeNotes],
  )

  const copiedTimerRef = useRef<number | undefined>(undefined)

  useEffect(() => () => window.clearTimeout(copiedTimerRef.current), [])

  const copyQuickList = async () => {
    if (!quickListText) return
    try {
      await navigator.clipboard.writeText(quickListText)
      setCopiedList(true)
      window.clearTimeout(copiedTimerRef.current)
      copiedTimerRef.current = window.setTimeout(() => setCopiedList(false), 1800)
    } catch {
      /* clipboard blocked in non-secure context */
    }
  }

  if (phase === 'exporting' || phase === 'uploading') return <ExportRunning onHide={onClose} />
  if (phase === 'done') {
    return (
      <>
        <ModalBody className="p-0">
          <ExportReportView />
        </ModalBody>
        <ModalFooter className="justify-center pb-6 pt-0">
          <Button radius="full" className="btn-brand h-11 px-8 font-semibold" onPress={onClose}>
            {t('common.done')}
          </Button>
        </ModalFooter>
      </>
    )
  }
  if (!project) return null

  const set = <K extends keyof ExportOptions>(key: K, value: ExportOptions[K]) => setOptions((o) => ({ ...o, [key]: value }))
  const xmpOn = options.xmp.enabled && counts.raw > 0
  const zipOn = Boolean(options.zipSelected?.enabled)
  const localOn =
    xmpOn ||
    options.copySelected.enabled ||
    options.moveRejected.enabled ||
    options.fileList ||
    Boolean(options.retouchCsv) ||
    Boolean(options.contactSheet) ||
    zipOn
  const needsScopedPhotos =
    options.fileList || Boolean(options.retouchCsv) || Boolean(options.contactSheet) || options.copySelected.enabled || zipOn
  const zipFormatsEmpty =
    zipOn && counts.raw > 0 && !(options.zipSelected?.includeRaw ?? true) && !(options.zipSelected?.includeJpeg ?? true)
  const problem = !localOn
    ? t('export.nothing')
    : zipFormatsEmpty
      ? t('export.nothing')
      : needsScopedPhotos && scopedPhotos.length === 0
        ? t('selo.export.emptyScope')
        : options.copySelected.enabled && !options.copySelected.destination
          ? t('export.needDestination')
          : null

  const confirm = () => {
    const mapping = xmpExportMapping(usePrefsStore.getState().xmpMapping, useI18nStore.getState().language)
    const revealPath = options.copySelected.enabled && options.copySelected.destination ? options.copySelected.destination : project.rootPath
    void run(project.id, { ...options, scope, xmp: { ...options.xmp, ...mapping, enabled: xmpOn } }, null, {
      revealPath,
      rejectsFolder: options.moveRejected.folderName,
      xmp: xmpOn,
    })
  }

  const pickDestination = async () => {
    try {
      const path = await api().pickFolder()
      if (path) setOptions((o) => ({ ...o, copySelected: { ...o.copySelected, enabled: true, destination: path } }))
    } catch {
      /* folder picker cancelled or failed */
    }
  }

  const scopeOptions: { value: ExportScope; label: string; count: number }[] = [
    { value: 'selected', label: t('selo.export.scopeSelected', { count: formatNumber(counts.selected) }), count: counts.selected },
    {
      value: 'selectedAndAlternative',
      label: t('selo.export.scopeShortlist', { count: formatNumber(counts.selected + counts.alternative) }),
      count: counts.selected + counts.alternative,
    },
  ]

  return (
    <>
      <div className="flex items-center gap-4 px-7 pb-2 pt-7 [@media(max-height:760px)]:pt-5">
        <span className="brand-fill flex size-12 items-center justify-center rounded-2xl">
          <Images className="size-6" />
        </span>
        <div className="min-w-0">
          <h2 className="text-xl font-semibold tracking-tight text-foreground">{t('export.title')}</h2>
          <p className="mt-0.5 flex items-center gap-3 text-[13px] text-default-500">
            <span className="truncate">{project.name}</span>
            {(['selected', 'alternative', 'toReview', 'rejected'] as const).map((d) => (
              <span key={d} className="inline-flex items-center gap-1.5">
                <DecisionDot decision={d} size={11} />
                <span className="tabular">{formatNumber(counts[d])}</span>
              </span>
            ))}
          </p>
        </div>
      </div>

      <ModalBody className="gap-2.5 px-7 py-4 [@media(max-height:760px)]:py-3">
        {(counts.alternative > 0 || scope !== 'selected') && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl bg-white/[0.03] px-4 py-2.5 ring-1 ring-white/[0.06]">
            <span className="text-xs font-medium text-default-500">{t('selo.export.scopeLabel')}</span>
            <div className="flex flex-wrap gap-1.5">
              {scopeOptions.map((opt) => (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => set('scope', opt.value)}
                  className={cn(
                    'focus-ring rounded-full px-3 py-1 text-xs font-medium transition-colors',
                    scope === opt.value
                      ? 'bg-[#dfa24e] font-semibold text-[#16110b]'
                      : 'bg-white/[0.05] text-default-400 hover:bg-white/[0.1] hover:text-foreground',
                  )}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Quick clipboard copy for KakaoTalk / Email studio delivery */}
        <div className="glass rounded-2xl p-4">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-start gap-3.5">
              <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-[#dfa24e]/18 text-[#f0ca8e]">
                <ClipboardCopy className="size-5" />
              </span>
              <div>
                <p className="text-[14px] font-semibold text-foreground">{t('selo.export.quickCopyTitle')}</p>
                <p className="mt-0.5 text-xs text-default-500">{t('selo.export.quickCopyBody')}</p>
              </div>
            </div>
            <Button
              size="sm"
              radius="full"
              isDisabled={scopedPhotos.length === 0}
              onPress={() => void copyQuickList()}
              className={cn('h-8 shrink-0 px-3.5 text-xs font-semibold', copiedList ? 'bg-success text-[#0b1f10]' : 'btn-brand')}
              startContent={copiedList ? <Check className="size-3.5" /> : <ClipboardCopy className="size-3.5" />}
            >
              {copiedList ? t('selo.export.copied') : t('selo.export.copyBtn')}
            </Button>
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-1.5 pl-[54px]">
            <button
              type="button"
              onClick={() => setSeparator(separator === 'newline' ? 'comma' : 'newline')}
              className="rounded-full bg-white/[0.06] px-2.5 py-1 text-[11px] font-medium text-default-600 hover:bg-white/[0.1]"
            >
              {separator === 'newline' ? t('selo.export.sepNewline') : t('selo.export.sepComma')}
            </button>
            <button
              type="button"
              onClick={() => setWithExtension((v) => !v)}
              className="rounded-full bg-white/[0.06] px-2.5 py-1 text-[11px] font-medium text-default-600 hover:bg-white/[0.1]"
            >
              {withExtension ? t('selo.export.extOn') : t('selo.export.extOff')}
            </button>
            <button
              type="button"
              onClick={() => setIncludeNotes((v) => !v)}
              className={cn(
                'rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors',
                includeNotes ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45' : 'bg-white/[0.06] text-default-500 hover:bg-white/[0.1]',
              )}
            >
              {t('selo.export.includeNotes')}
            </button>
          </div>
          {quickListText && (
            <pre className="mt-2.5 ml-[54px] max-h-20 overflow-y-auto rounded-xl bg-black/30 px-3 py-2 font-mono text-[11px] leading-relaxed text-default-400">
              {quickListText}
            </pre>
          )}
        </div>

        <OutputCard
          icon={FileSpreadsheet}
          title={t('selo.export.csvTitle', { count: scopedPhotos.length })}
          body={t('selo.export.csvBody')}
          on={Boolean(options.retouchCsv)}
          onToggle={(enabled) => set('retouchCsv', enabled)}
        />

        <OutputCard
          icon={LayoutGrid}
          title={t('selo.export.sheetTitle', { count: scopedPhotos.length })}
          body={t('selo.export.sheetBody')}
          on={Boolean(options.contactSheet)}
          onToggle={(enabled) => set('contactSheet', enabled)}
        />

        <OutputCard
          icon={FileText}
          title={t('export.cards.fileList', { count: scopedPhotos.length })}
          body={t('export.cards.fileListBody')}
          on={options.fileList}
          onToggle={(enabled) => set('fileList', enabled)}
        />

        <OutputCard
          icon={Archive}
          title={t('selo.export.zipTitle', { count: scopedPhotos.length })}
          body={t('selo.export.zipBody')}
          on={zipOn}
          onToggle={(enabled) =>
            set('zipSelected', {
              ...(options.zipSelected ?? { destination: null, includeRaw: true, includeJpeg: true }),
              enabled,
            })
          }
        >
          <div className="flex flex-wrap items-center gap-2">
            {counts.raw > 0 && (
              <>
                <button
                  type="button"
                  onClick={() =>
                    setOptions((o) => {
                      const prev = o.zipSelected ?? { enabled: true, destination: null, includeRaw: true, includeJpeg: true }
                      const nextRaw = !prev.includeRaw
                      if (!nextRaw && !prev.includeJpeg) return o
                      return { ...o, zipSelected: { ...prev, includeRaw: nextRaw } }
                    })
                  }
                  className={cn(
                    'rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors',
                    (options.zipSelected?.includeRaw ?? true) ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45' : 'bg-white/[0.06] text-default-400 hover:bg-white/[0.1]',
                  )}
                >
                  RAW
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setOptions((o) => {
                      const prev = o.zipSelected ?? { enabled: true, destination: null, includeRaw: true, includeJpeg: true }
                      const nextJpeg = !prev.includeJpeg
                      if (!nextJpeg && !prev.includeRaw) return o
                      return { ...o, zipSelected: { ...prev, includeJpeg: nextJpeg } }
                    })
                  }
                  className={cn(
                    'rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors',
                    (options.zipSelected?.includeJpeg ?? true) ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45' : 'bg-white/[0.06] text-default-400 hover:bg-white/[0.1]',
                  )}
                >
                  JPEG
                </button>
              </>
            )}
            <span className="inline-flex items-center gap-1.5 text-xs text-default-500">
              <HardDrive className="size-3.5 shrink-0" aria-hidden />
              <span className="tabular font-semibold text-default-700">{t('export.cards.copySize', { size: formatBytes(scopedBytes) })}</span>
            </span>
          </div>
        </OutputCard>

        <OutputCard icon={Images} title={t('export.cards.copy', { count: scopedPhotos.length })} body={t('export.cards.copyBody')} on={options.copySelected.enabled} onToggle={(enabled) => set('copySelected', { ...options.copySelected, enabled })}>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void pickDestination()}
              className={cn('focus-ring flex h-10 min-w-0 flex-1 items-center gap-2.5 rounded-xl px-3 text-left transition-colors', options.copySelected.destination ? 'bg-white/[0.06] hover:bg-white/[0.09]' : 'border border-dashed border-white/20 hover:border-white/35')}
            >
              <FolderOpen className="size-4 shrink-0 text-default-400" aria-hidden />
              <span className={cn('truncate', options.copySelected.destination ? 'font-mono text-xs text-foreground' : 'text-[13px] text-default-400')}>
                {options.copySelected.destination ? shortenPath(options.copySelected.destination, 52) : t('export.copy.noDestination')}
              </span>
            </button>
            <Button size="sm" radius="full" className="h-10 bg-white/[0.08] px-4 text-[13px] text-foreground hover:bg-white/[0.12]" onPress={() => void pickDestination()}>
              {t('export.copy.choose')}
            </Button>
          </div>
          <p className="mt-2.5 flex items-start gap-2 text-xs leading-snug text-default-500">
            <HardDrive className="mt-px size-3.5 shrink-0" aria-hidden />
            <span>
              <span className="tabular font-semibold text-default-700">{t('export.cards.copySize', { size: formatBytes(scopedBytes) })}</span> · {t('export.cards.copySpace')}
            </span>
          </p>
        </OutputCard>

        {/* Collapsible Pro Options (Lightroom XMP & Reject folder move) */}
        <div className="pt-1">
          <button
            type="button"
            aria-expanded={proOpen}
            onClick={() => setProOpen((v) => !v)}
            className="focus-ring flex w-full items-center justify-between rounded-xl px-2 py-1.5 text-xs font-medium text-default-400 hover:bg-white/[0.04] hover:text-foreground"
          >
            <span>{t('selo.export.proSection')}</span>
            <ChevronDown className={cn('size-4 transition-transform duration-200', proOpen && 'rotate-180')} aria-hidden />
          </button>
          <AnimatePresence initial={false}>
            {proOpen && (
              <motion.div
                initial={{ height: 0, opacity: 0 }}
                animate={{ height: 'auto', opacity: 1 }}
                exit={{ height: 0, opacity: 0 }}
                transition={{ duration: 0.25, ease: [0.22, 1, 0.36, 1] }}
                className="overflow-hidden"
              >
                <div className="mt-2 space-y-2.5">
                  <OutputCard
                    icon={FolderInput}
                    title={t('export.cards.move', { count: counts.rejected })}
                    body={t('export.cards.moveBody')}
                    on={options.moveRejected.enabled}
                    onToggle={(enabled) => set('moveRejected', { ...options.moveRejected, enabled })}
                  />
                  <OutputCard
                    icon={Tags}
                    title={t('export.cards.xmp')}
                    body={counts.raw > 0 ? t('export.cards.xmpBody') : t('export.xmp.noRaw')}
                    on={xmpOn}
                    disabled={counts.raw === 0}
                    onToggle={(enabled) => set('xmp', { ...options.xmp, enabled })}
                  >
                    <XmpMapping />
                  </OutputCard>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      </ModalBody>

      <ModalFooter className="items-center px-7 pb-6 pt-2 [@media(max-height:760px)]:pb-4">
        <p className={cn('mr-auto text-xs', problem ? 'text-warning' : 'text-default-400')}>{problem}</p>
        <Button radius="full" variant="light" className="h-11 px-5 text-default-500" onPress={onClose}>
          {t('common.cancel')}
        </Button>
        <Button radius="full" className="btn-brand h-11 px-7 font-semibold" isDisabled={problem !== null} onPress={confirm}>
          {t('export.confirm')}
        </Button>
      </ModalFooter>
    </>
  )
}
