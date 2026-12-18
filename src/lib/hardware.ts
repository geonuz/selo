import type { AppInfo, Precision } from '@/lib/contract'

const GIB = 1024 ** 3

export type HardwareTier = 'high' | 'medium' | 'low'

export interface HardwareAssessment {
  tier: HardwareTier
  recommended: Precision
  /** Maximum precision is always allowed in selo regardless of specs. */
  maximumAllowed: true
  memoryGb: number | null
  cpuCores: number
  accelerator: string
}

/**
 * Classifies the local machine so selo can recommend Standard vs Maximum
 * precision while still allowing the user to run Maximum on any PC.
 *
 * - high: >= 16 GiB RAM (or >= 11 GiB usable RAM with >= 8 cores, e.g. 16 GB laptops
 *   with 4 GB reserved for integrated GPU like Radeon 780M) -> Maximum comfortable.
 * - medium: >= 8 GiB RAM and >= 4 cores -> Standard recommended, Maximum works (slower).
 * - low: < 8 GiB RAM or < 4 cores -> Standard strongly recommended, Maximum allowed with warning.
 */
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
