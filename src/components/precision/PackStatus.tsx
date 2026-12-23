import { AnimatePresence, motion } from 'framer-motion'
import { AlertCircle, ChevronDown, Copy, Download, Pause, Play, RotateCcw } from 'lucide-react'
import { useState } from 'react'
import { cn } from '@/lib/cn'
import type { ModelPack, ModelPackState } from '@/lib/contract'
import { formatBytes, formatDuration, formatPercent } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { packFailureDetails } from '@/lib/pack-details'
import { useAppStore } from '@/store/app-store'
import { packSpaceNeeded, usePackStore } from '@/store/pack-store'
import { notifyError } from '@/lib/notify-error'

function packProgress(state: ModelPackState): number | null {
  if (state.status === 'downloading' || state.status === 'failed') return state.totalBytes > 0 ? state.receivedBytes / state.totalBytes : 0
  if (state.status === 'preparing') return 1
  return null
}

function PackBar({ state, className }: { state: ModelPackState; className?: string }) {
  const progress = packProgress(state)
  if (progress === null) return null
  const moving = state.status === 'downloading' || state.status === 'preparing'
  return (
    <span className={cn('block h-1.5 overflow-hidden rounded-full bg-white/[0.08]', className)} aria-hidden>
      <span
        className={cn(
          'block h-full origin-left rounded-full transition-[transform,background-color] duration-300 ease-out',
          moving ? 'bg-gradient-to-r from-[#b87725] to-[#f0ca8e]' : 'bg-white/30',
          state.status === 'preparing' && 'pack-preparing',
        )}
        style={{ transform: `scaleX(${Math.max(0.02, progress)})` }}
      />
    </span>
  )
}

const ICON = { initial: { opacity: 0, scale: 0.25, filter: 'blur(4px)' }, animate: { opacity: 1, scale: 1, filter: 'blur(0px)' }, exit: { opacity: 0, scale: 0.25, filter: 'blur(4px)' } }

/** The download of the AI models, until they are ready. */
export function PackStatus({ className }: { className?: string }) {
  const pack = usePackStore((s) => s.pack)
  return pack && <Status pack={pack} className={className} />
}

function Status({ pack, className }: { pack: ModelPack; className?: string }) {
  const t = useT()
  const download = usePackStore((s) => s.download)
  const pause = usePackStore((s) => s.pause)
  const [details, setDetails] = useState(false)
  const appInfo = useAppStore((s) => s.appInfo)
  const { state } = pack
  const failure = state.status === 'failed' && state.code !== 'cancelled' ? packFailureDetails(state, appInfo) : null
  const copyDetails = async () => {
    if (!failure) return
    try {
      await navigator.clipboard.writeText(failure)
      notify({ title: t('models.detailsCopied'), tone: 'success', timeout: 2000 })
    } catch (error) {
      notifyError(error)
    }
  }
  const line = describe(t, pack)
  const show = state.status !== 'ready'

  const action = (() => {
    switch (state.status) {
      case 'downloading':
        return { label: t('models.pause'), icon: Pause, run: pause }
      case 'failed':
        return state.code === 'cancelled'
          ? { label: t('models.resume'), icon: Play, run: download }
          : { label: t('models.retry'), icon: RotateCcw, run: download }
      case 'absent':
        return { label: t('models.download'), icon: Download, run: download }
      default:
        return null
    }
  })()

  const problem = state.status === 'failed' && state.code !== 'cancelled'
  const iconName = problem ? 'alert' : 'download'
  const Icon = { alert: AlertCircle, download: Download }[iconName]
  const tone = problem ? 'text-warning' : 'text-[#f0ca8e]'

  return (
    <AnimatePresence initial={false}>
      {show && (
        <motion.div
          key="status"
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: 'auto' }}
          exit={{ opacity: 0, height: 0 }}
          transition={{ type: 'spring', duration: 0.4, bounce: 0 }}
          className="overflow-hidden"
        >
          <div className={cn('flex items-center gap-3 pt-3', className)} role="status" aria-live="polite">
            <span className={cn('relative flex size-4 shrink-0 items-center justify-center', tone)}>
              <AnimatePresence initial={false} mode="popLayout">
                <motion.span key={iconName} {...ICON} transition={{ type: 'spring', duration: 0.3, bounce: 0 }} className="flex">
                  <Icon className="size-4" strokeWidth={2} />
                </motion.span>
              </AnimatePresence>
            </span>
            <div className="min-w-0 flex-1">
              <p className="tabular text-pretty text-[13px] text-foreground/90">{line}</p>
              {!problem && <p className="text-[11px] text-default-500">{t('models.once')}</p>}
              <PackBar state={state} className="mt-1.5" />
              {failure && (
                <button
                  type="button"
                  onClick={() => setDetails((d) => !d)}
                  aria-expanded={details}
                  className="focus-ring mt-0.5 inline-flex items-center gap-1 rounded text-[11px] text-default-500 transition-colors duration-150 hover:text-foreground"
                >
                  {t('models.details')}
                  <ChevronDown className={cn('size-3 transition-transform duration-150', details && 'rotate-180')} />
                </button>
              )}
            </div>
            {action && (
              <button
                type="button"
                onClick={() => void action.run()}
                className="focus-ring inline-flex h-8 shrink-0 items-center gap-1.5 rounded-full px-3 text-xs font-medium bg-white/[0.06] text-foreground transition-[background-color,scale] duration-150 hover:bg-white/[0.1] active:scale-[0.96]"
              >
                <action.icon className="size-3.5" />
                {action.label}
              </button>
            )}
          </div>
          {failure && details && (
            <div className="mt-2 flex items-start gap-2 rounded-xl border border-white/[0.08] bg-white/[0.03] px-3 py-2">
              <pre className="min-w-0 flex-1 whitespace-pre-wrap break-words font-mono text-[11px] leading-snug text-default-400 select-text">{failure}</pre>
              <button
                type="button"
                onClick={() => void copyDetails()}
                className="focus-ring inline-flex h-7 shrink-0 items-center gap-1 rounded-full bg-white/[0.06] px-2.5 text-[11px] font-medium text-foreground transition-[background-color,scale] duration-150 hover:bg-white/[0.1] active:scale-[0.96]"
              >
                <Copy className="size-3" />
                {t('models.copyDetails')}
              </button>
            </div>
          )}
        </motion.div>
      )}
    </AnimatePresence>
  )
}

function describe(t: ReturnType<typeof useT>, pack: ModelPack): string {
  const { state } = pack
  switch (state.status) {
    case 'absent':
      return t('models.toDownload', { size: formatBytes(pack.sizeBytes) })
    case 'downloading': {
      const done = t('models.downloading', { received: formatBytes(state.receivedBytes), total: formatBytes(state.totalBytes) })
      const left = state.bytesPerSecond ? ((state.totalBytes - state.receivedBytes) / state.bytesPerSecond) * 1000 : null
      return left !== null && left > 1000 ? `${done} · ${t('models.left', { time: formatDuration(left) })}` : done
    }
    case 'preparing':
      return t('models.preparing')
    case 'ready':
      return t('models.ready')
    case 'failed': {
      if (state.code === 'cancelled') return t('models.paused', { percent: formatPercent(state.totalBytes ? state.receivedBytes / state.totalBytes : 0) })
      if (state.code === 'offline') return t('models.failedOffline')
      if (state.code === 'diskFull') return t('models.failedDisk', { size: formatBytes(packSpaceNeeded(pack)) })
      if (state.code === 'checksum') return t('models.failedChecksum')
      if (state.code === 'notFound') return t('models.failedUnavailable')
      if (state.code === 'checkFailed') return t('models.failedCheck')
      if (state.code === 'unsupported') return t('models.failedUnsupported')
      return t('models.failed')
    }
  }
}
