import { create } from 'zustand'
import { api, toCullError } from '@/lib/api'
import type { ModelPack, Precision } from '@/lib/contract'
import { formatBytes } from '@/lib/format'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { useAppStore } from './app-store'
import { notifyError } from '@/lib/notify-error'

interface PackState {
  pack: ModelPack | null
  load: () => Promise<void>
  onPack: (pack: ModelPack) => void
  choose: (precision: Precision) => Promise<void>
  download: () => Promise<void>
  pause: () => Promise<void>
  remove: () => Promise<void>
}

const busy = (pack: ModelPack | null) => pack?.state.status === 'downloading' || pack?.state.status === 'preparing'

const DISK_MARGIN = 256 * 1024 * 1024

export function packSpaceNeeded(pack: ModelPack): number {
  const received = pack.state.status === 'failed' || pack.state.status === 'downloading' ? pack.state.receivedBytes : 0
  return Math.max(0, pack.sizeBytes - received) + DISK_MARGIN
}

function notifyDiskFull(pack: ModelPack) {
  notify({
    title: t('errors.diskFullTitle'),
    description: t('settings.analysis.precision.diskFullToast', { size: formatBytes(packSpaceNeeded(pack)) }),
    tone: 'danger',
  })
}

export const usePackStore = create<PackState>((set, get) => ({
  pack: null,

  load: async () => {
    try {
      const pack = await api().modelPack()
      set({ pack })
      if (pack.state.status === 'failed' && pack.state.code === 'updateRequired' && useAppStore.getState().settings?.precision === 'maximum') {
        notify({
          title: t('settings.analysis.precision.updateToast'),
          description: t('settings.analysis.precision.updateToastBody', { size: formatBytes(pack.sizeBytes - pack.state.receivedBytes) }),
          action: { label: t('settings.analysis.precision.update'), run: () => void get().download() },
          timeout: 15_000,
        })
      }
    } catch (error) {
      notifyError(error)
    }
  },

  onPack: (pack) => {
    const before = get().pack?.state.status
    set({ pack })
    if (pack.state.status === 'ready' && before !== 'ready') {
      void api()
        .appInfo()
        .then((appInfo) => useAppStore.setState({ appInfo }))
      if (before === 'downloading' || before === 'preparing') notify({ title: t('settings.analysis.precision.readyToast'), tone: 'success' })
    }
    if (pack.state.status === 'failed' && pack.state.code === 'diskFull' && before !== 'failed') notifyDiskFull(pack)
  },

  choose: async (precision) => {
    await useAppStore.getState().updateSettings({ precision })
    const { pack } = get()
    if (!pack) return
    if (precision === 'maximum' && (pack.state.status === 'absent' || pack.state.status === 'failed')) await get().download()
    if (precision === 'standard' && busy(pack)) await get().pause()
  },

  download: async () => {
    try {
      await api().downloadModelPack()
    } catch (error) {
      const e = toCullError(error)
      const pack = get().pack
      if (pack) {
        const received = pack.state.status === 'failed' || pack.state.status === 'downloading' ? pack.state.receivedBytes : 0
        const wasFailed = pack.state.status === 'failed'
        const failed: ModelPack = { ...pack, state: { status: 'failed', code: e.code, message: e.message, receivedBytes: received, totalBytes: pack.sizeBytes } }
        set({ pack: failed })
        if (e.code === 'diskFull' && !wasFailed) notifyDiskFull(failed)
      }
    }
  },

  pause: async () => {
    try {
      set({ pack: await api().cancelModelPack() })
    } catch (error) {
      notifyError(error)
    }
  },

  remove: async () => {
    try {
      set({ pack: await api().removeModelPack() })
      useAppStore.setState({ appInfo: await api().appInfo() })
    } catch (error) {
      notifyError(error)
    }
  },
}))
