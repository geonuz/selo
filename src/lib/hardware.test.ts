import { describe, expect, it } from 'vitest'
import type { AppInfo } from '@/lib/contract'
import { assessHardware } from './hardware'

const GIB = 1024 ** 3

function makeInfo(memoryGb: number | null, cpuCores: number, accelerator = 'DirectML'): AppInfo {
  return {
    version: '0.1.0',
    platform: 'windows',
    arch: 'x64',
    accelerator,
    modelsReady: true,
    capabilities: { faces: true, eyes: true, embeddings: true, aesthetic: true, textSearch: true, maximum: false },
    cpuThreads: cpuCores,
    memoryBytes: memoryGb === null ? null : memoryGb * GIB,
    cpuCores,
  }
}

describe('assessHardware', () => {
  it('recommends maximum on 16GB+ multi-core machines', () => {
    const res = assessHardware(makeInfo(16, 8))
    expect(res.tier).toBe('high')
    expect(res.recommended).toBe('maximum')
    expect(res.maximumAllowed).toBe(true)
  })

  it('recognizes 12GB usable + 16-thread iGPU laptops as high tier', () => {
    const res = assessHardware(makeInfo(12, 16))
    expect(res.tier).toBe('high')
    expect(res.recommended).toBe('maximum')
  })

  it('recommends standard on 8GB machines while keeping maximum allowed', () => {
    const res = assessHardware(makeInfo(8, 8))
    expect(res.tier).toBe('medium')
    expect(res.recommended).toBe('standard')
    expect(res.maximumAllowed).toBe(true)
  })

  it('flags low tier on <8GB RAM or <4 cores while keeping maximum allowed', () => {
    expect(assessHardware(makeInfo(6, 4)).tier).toBe('low')
    expect(assessHardware(makeInfo(16, 2)).tier).toBe('low')
    expect(assessHardware(makeInfo(4, 2)).maximumAllowed).toBe(true)
  })

  it('falls back safely when appInfo is null', () => {
    const res = assessHardware(null)
    expect(res.tier).toBe('medium')
    expect(res.recommended).toBe('standard')
  })
})
