import type { ExportScope, PhotoView, Reason } from './contract'

export type Retouchability = 'unrecoverable' | 'retouchable' | 'neutral'

export function reasonRetouchability(reason: Reason): Retouchability {
  switch (reason) {
    case 'blurry':
    case 'motionBlur':
    case 'subjectOutOfFocus':
    case 'eyesClosed':
      return 'unrecoverable'
    case 'underexposed':
    case 'overexposed':
      return 'retouchable'
    case 'duplicate':
    case 'exactDuplicate':
    case 'lowAesthetic':
      return 'neutral'
  }
}

export function assessRetouchability(reasons: readonly Reason[]): 'unrecoverable' | 'retouchable' | null {
  if (reasons.some((r) => reasonRetouchability(r) === 'unrecoverable')) return 'unrecoverable'
  if (reasons.some((r) => reasonRetouchability(r) === 'retouchable')) return 'retouchable'
  return null
}

export function parseTargetCount(input: string): number | null {
  const n = Number.parseInt(input.trim(), 10)
  return Number.isFinite(n) && n > 0 ? n : null
}

export interface QuotaStatus {
  current: number
  target: number
  delta: number
  state: 'under' | 'exact' | 'over'
  ratio: number
}

export function computeQuotaStatus(current: number, target: number): QuotaStatus {
  const safeTarget = Math.max(1, target)
  const delta = current - safeTarget
  return {
    current,
    target: safeTarget,
    delta,
    state: delta < 0 ? 'under' : delta === 0 ? 'exact' : 'over',
    ratio: Math.min(1, Math.max(0, current / safeTarget)),
  }
}

export interface ListFormatOptions {
  separator: 'newline' | 'comma'
  withExtension: boolean
  includeNotes: boolean
}

export function stripExtension(fileName: string): string {
  const idx = fileName.lastIndexOf('.')
  return idx > 0 ? fileName.slice(0, idx) : fileName
}

export function matchesExportScope(photo: PhotoView, scope: ExportScope): boolean {
  return photo.decision === 'selected' || (scope === 'selectedAndAlternative' && photo.decision === 'alternative')
}

export function formatSelectionList(photos: readonly PhotoView[], opts: ListFormatOptions): string {
  const entries = photos.map((p) => {
    const name = opts.withExtension ? p.fileName : stripExtension(p.fileName)
    const note = p.mark.retouchNote.trim()
    if (opts.includeNotes && note) return `${name} — ${note}`
    return name
  })
  return entries.join(opts.separator === 'newline' ? '\n' : ', ')
}

export const RETOUCH_NOTE_PRESET_KEYS = ['bodyLine', 'removePeople', 'skinTeeth', 'cropLevel', 'colorLight'] as const

export function appendRetouchPreset(current: string, phrase: string): string {
  const trimmed = current.trim()
  if (!trimmed) return phrase
  const parts = trimmed.split(/,\s*/).map((s) => s.trim())
  if (parts.includes(phrase)) return trimmed
  return `${trimmed}, ${phrase}`
}
