import type { ExportScope, PhotoView, Reason, SelectionStage } from './contract'

/**
 * Classifies AI culling reasons from a non-professional's retouching perspective:
 * - `unrecoverable`: blur, motion shake, out-of-focus subject, or closed eyes (studios cannot fix cleanly)
 * - `retouchable`: exposure too dark/bright (RAW/studio retouching can usually recover)
 * - `neutral`: duplicates or relative aesthetic ranking
 */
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

/**
 * Overall retouchability verdict for a photo's detected reasons.
 * Returns `'unrecoverable'` if any hard defect exists, `'retouchable'` if only
 * exposure issues exist, or `null` when no technical defect was flagged.
 */
export function assessRetouchability(reasons: readonly Reason[]): 'unrecoverable' | 'retouchable' | null {
  if (reasons.some((r) => reasonRetouchability(r) === 'unrecoverable')) return 'unrecoverable'
  if (reasons.some((r) => reasonRetouchability(r) === 'retouchable')) return 'retouchable'
  return null
}

/** The target typed by the user: a positive number of photos, else none. */
export function parseTargetCount(input: string): number | null {
  const n = Number.parseInt(input.trim(), 10)
  return Number.isFinite(n) && n > 0 ? n : null
}

/** Quota status comparing active selection count against the project's target count. */
export interface QuotaStatus {
  current: number
  target: number
  reserve: number
  /** Positive when over target, negative when under target, 0 when exact. */
  delta: number
  state: 'under' | 'exact' | 'reserve' | 'over'
  /** Progress ratio clamped to [0, 1] for progress bars. */
  ratio: number
}

export function computeQuotaStatus(current: number, target: number, reserve = 0): QuotaStatus {
  const safeTarget = Math.max(1, target)
  const safeReserve = Math.max(0, reserve)
  const delta = current - safeTarget
  const state: QuotaStatus['state'] =
    delta < 0 ? 'under' : delta === 0 ? 'exact' : delta <= safeReserve ? 'reserve' : 'over'
  return {
    current,
    target: safeTarget,
    reserve: safeReserve,
    delta,
    state,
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
  if (photo.decision === 'rejected') return false
  if (scope === 'selectedAndAlternative') return photo.decision === 'selected' || photo.decision === 'alternative'
  if (scope === 'finalOnly') return photo.mark.stage === 'final'
  if (scope === 'shortlistAndFinal') return photo.mark.stage === 'shortlist' || photo.mark.stage === 'final'
  return photo.decision === 'selected'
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

export const STAGE_RANK: Record<SelectionStage, number> = {
  none: 0,
  shortlist: 1,
  final: 2,
}

export const RETOUCH_NOTE_PRESET_KEYS = ['bodyLine', 'removePeople', 'skinTeeth', 'cropLevel', 'colorLight'] as const
export type RetouchNotePresetKey = (typeof RETOUCH_NOTE_PRESET_KEYS)[number]

/** Appends a quick preset phrase to an existing note without duplicating it. */
export function appendRetouchPreset(current: string, phrase: string): string {
  const trimmed = current.trim()
  if (!trimmed) return phrase
  const parts = trimmed.split(/,\s*/).map((s) => s.trim())
  if (parts.includes(phrase)) return trimmed
  return `${trimmed}, ${phrase}`
}
