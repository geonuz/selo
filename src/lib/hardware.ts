import type { AppInfo, Precision } from '@/lib/contract'

/** Maximum costs 2 to 3 times the time of Standard on a graphics card, 4 times on the processor. */
export function assessHardware(info: AppInfo | null): { gpu: boolean; recommended: Precision } {
  const gpu = info !== null && info.accelerator !== 'CPU'
  return { gpu, recommended: gpu ? 'maximum' : 'standard' }
}
