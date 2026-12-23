import { beforeEach, describe, expect, it, vi } from 'vitest'
import { setApi } from '@/lib/api'
import { createMockApi } from '@/lib/api/mock'
import type { ModelPackState } from '@/lib/contract'
import { usePackStore } from './pack-store'

const failed = (code: string): ModelPackState => ({ status: 'failed', code, message: '', receivedBytes: 1, totalBytes: 9 })

describe('model download at launch', () => {
  const api = createMockApi({ storage: null, latency: 0, speed: 50 })
  const download = vi.spyOn(api, 'downloadModelPack').mockResolvedValue()

  beforeEach(() => {
    setApi(api)
    download.mockClear()
  })

  const launchWith = async (state: ModelPackState) => {
    vi.spyOn(api, 'modelPack').mockResolvedValue({ sizeBytes: 9, diskBytes: 9, freeBytes: null, state })
    await usePackStore.getState().load()
    return download.mock.calls.length
  }

  it('starts by itself when files are missing', async () => {
    expect(await launchWith({ status: 'absent' })).toBe(1)
    expect(await launchWith(failed('cancelled'))).toBe(2)
  })

  it('leaves models that are ready or fail their check alone', async () => {
    expect(await launchWith({ status: 'ready' })).toBe(0)
    expect(await launchWith(failed('checkFailed'))).toBe(0)
  })
})
