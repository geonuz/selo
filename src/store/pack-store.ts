import { create } from 'zustand'
import { api, toCullError } from '@/lib/api'
import type { ModelPack } from '@/lib/contract'
import { formatBytes } from '@/lib/format'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { useAppStore } from './app-store'
import { notifyError } from '@/lib/notify-error'

interface PackState {
  pack: ModelPack | null
  load: () => Promise<void>
  onPack: (pack: ModelPack) => void
  download: () => Promise<void>
  pause: () => Promise<void>
}

const DISK_MARGIN = 256 * 1024 * 1024

export function packSpaceNeeded(pack: ModelPack): number {
  const received = pack.state.status === 'failed' || pack.state.status === 'downloading' ? pack.state.receivedBytes : 0
  return Math.max(0, pack.sizeBytes - received) + DISK_MARGIN
}

function notifyDiskFull(pack: ModelPack) {
  notify({
    title: t('errors.diskFullTitle'),
    description: t('models.diskFullToast', { size: formatBytes(packSpaceNeeded(pack)) }),
    tone: 'danger',
  })
}

export const usePackStore = create<PackState>((set, get) => ({
  pack: null,

  load: async () => {
    try {
      const pack = await api().modelPack()
      set({ pack })
      // selo cannot work without them: the first launch, a new version or a pause of last time.
      if (pack.state.status === 'absent' || (pack.state.status === 'failed' && pack.state.code === 'cancelled')) await get().download()
    } catch (error) {
      notifyError(error)
    }
  },

  onPack: (pack) => {
    const before = get().pack?.state.status
    set({ pack })
    const { status } = pack.state
    if ((status === 'ready' || status === 'failed') && before !== status) {
      void api()
        .appInfo()
        .then((appInfo) => useAppStore.setState({ appInfo }))
      if (status === 'ready' && before) notify({ title: t('models.ready'), tone: 'success' })
    }
    if (pack.state.status === 'failed' && pack.state.code === 'diskFull' && before !== 'failed') notifyDiskFull(pack)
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
}))
