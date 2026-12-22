import { create } from 'zustand'
import { api, toCullError } from '@/lib/api'
import type { UpdateStatus } from '@/lib/contract'

interface UpdateState {
  status: UpdateStatus
  load: () => Promise<void>
  onStatus: (status: UpdateStatus) => void
  check: () => Promise<void>
  install: () => Promise<void>
}

export const useUpdateStore = create<UpdateState>((set) => ({
  status: { status: 'idle' },

  load: async () => {
    try {
      set({ status: await api().updateStatus() })
    } catch {
      /* a host without updates: nothing to offer */
      set({ status: { status: 'disabled' } })
    }
  },

  onStatus: (status) => set({ status }),

  check: async () => {
    try {
      set({ status: await api().checkForUpdate() })
    } catch (error) {
      set({ status: { status: 'failed', code: 'internal', message: toCullError(error).message, version: null } })
    }
  },

  install: async () => {
    try {
      await api().installUpdate()
    } catch {
      /* reported by the status */
    }
  },
}))
