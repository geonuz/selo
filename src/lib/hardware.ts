import type { AppInfo, Precision } from '@/lib/contract'

const GIB = 1024 ** 3

export type HardwareTier = 'high' | 'medium' | 'low'

export interface HardwareAssessment {
  tier: HardwareTier
  recommended: Precision
  maximumAllowed: true
  memoryGb: number | null
  cpuCores: number
  accelerator: string
}

export function assessHardware(info: AppInfo | null): HardwareAssessment {
  if (!info) {
    return {
      tier: 'medium',
      recommended: 'standard',
      maximumAllowed: true,
      memoryGb: null,
      cpuCores: 4,
      accelerator: 'CPU',
    }
  }
  const memoryGb = info.memoryBytes ? Math.round(info.memoryBytes / GIB) : null
  const cores = info.cpuCores
  let tier: HardwareTier
  if ((memoryGb !== null && memoryGb >= 16 && cores >= 6) || (memoryGb !== null && memoryGb >= 11 && cores >= 8)) {
    tier = 'high'
  } else if ((memoryGb === null || memoryGb >= 8) && cores >= 4) {
    tier = 'medium'
  } else {
    tier = 'low'
  }
  return {
    tier,
    recommended: tier === 'high' ? 'maximum' : 'standard',
    maximumAllowed: true,
    memoryGb,
    cpuCores: cores,
    accelerator: info.accelerator,
  }
}
