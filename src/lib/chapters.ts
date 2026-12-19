import type { EventType, PhotoView, ProjectSummary, Scene } from './contract'
import type { Translate } from './i18n'

export interface ChapterStat {
  id: number
  label: string
  isCustom: boolean
  startMs: number | null
  endMs: number | null
  total: number
  picked: number
  /** Share of total picked photos across all chapters (0..1). */
  share: number
  /** True when overall picks exist (>= 3) but this timed chapter has 0 picks. */
  needsAttention: boolean
}

const WEDDING_PRESETS_KO = ['신부대기실', '혼주인사', '입장 · 본식', '원판 · 가족', '연회장 · 피로연'] as const
const WEDDING_PRESETS_EN = ['Getting Ready', 'Greeting', 'Ceremony', 'Family Portraits', 'Reception'] as const
const DOLJANCHI_PRESETS_KO = ['스냅 · 준비', '아기 독사진', '돌잡이', '가족 · 하객'] as const
const DOLJANCHI_PRESETS_EN = ['Preparation', 'Baby Solo', 'Doljabi', 'Family & Guests'] as const

/** Quick-pick chapter rename presets for the project's event type. */
export function getChapterPresets(eventType: EventType, lang: string): readonly string[] {
  const ko = lang === 'ko'
  if (eventType === 'wedding') return ko ? WEDDING_PRESETS_KO : WEDDING_PRESETS_EN
  if (eventType === 'doljanchi') return ko ? DOLJANCHI_PRESETS_KO : DOLJANCHI_PRESETS_EN
  return ko ? [...WEDDING_PRESETS_KO.slice(0, 3), ...DOLJANCHI_PRESETS_KO.slice(1, 3)] : [...WEDDING_PRESETS_EN.slice(0, 3), ...DOLJANCHI_PRESETS_EN.slice(1, 3)]
}

/**
 * Resolves a chapter's visible label in priority order:
 * 1. User's custom label (`customLabels[id]`)
 * 2. CLIP auto-summarized topic from the engine (`scene.label`)
 * 3. Untimed fallback when `startMs === null`
 * 4. Event-type preset (`wedding` / `doljanchi`) in the active app language
 * 5. Numbered fallback (`Chapter N`)
 */
export function resolveSceneLabel(
  scene: Scene,
  timedIndex: number,
  customLabels: Readonly<Record<string, string>>,
  eventType: EventType,
  fallback: (n: number) => string,
  untimedLabel: string,
  lang: string,
): { label: string; isCustom: boolean } {
  const custom = customLabels[String(scene.id)]?.trim()
  if (custom) return { label: custom, isCustom: true }
  if (scene.label?.trim()) return { label: scene.label.trim(), isCustom: false }
  if (scene.startMs === null) {
    return { label: untimedLabel, isCustom: false }
  }
  if (eventType === 'wedding' || eventType === 'doljanchi') {
    const preset = getChapterPresets(eventType, lang)[timedIndex]
    if (preset) return { label: preset, isCustom: false }
  }
  return { label: fallback(scene.id), isCustom: false }
}

/**
 * Computes per-chapter photo totals, picked counts (using the active funnel stage:
 * final > shortlist > selected), share of picks, and 0-pick imbalance warnings.
 */
export function computeChapterStats(
  scenes: readonly Scene[],
  photos: Readonly<Record<string, PhotoView>>,
  customLabels: Readonly<Record<string, string>>,
  eventType: EventType,
  mode: 'final' | 'shortlist' | 'selected',
  fallback: (n: number) => string,
  untimedLabel: string,
  lang: string,
): ChapterStat[] {
  const isPicked = (p: PhotoView | undefined): boolean => {
    if (!p || p.decision === 'rejected') return false
    if (mode === 'final') return p.mark.stage === 'final'
    if (mode === 'shortlist') return p.mark.stage === 'shortlist' || p.mark.stage === 'final'
    return p.status === 'analyzed' && p.decision === 'selected'
  }

  let timedIndex = 0
  const raw = scenes.map((scene) => {
    const { label, isCustom } = resolveSceneLabel(scene, timedIndex, customLabels, eventType, fallback, untimedLabel, lang)
    if (scene.startMs !== null) timedIndex += 1
    let picked = 0
    for (const pid of scene.photoIds) {
      if (isPicked(photos[pid])) picked += 1
    }
    return {
      id: scene.id,
      label,
      isCustom,
      hasAutoLabel: Boolean(scene.label?.trim()),
      startMs: scene.startMs,
      endMs: scene.endMs,
      total: scene.photoIds.length,
      picked,
    }
  })

  const totalPicked = raw.reduce((sum, c) => sum + c.picked, 0)
  return raw.map(({ hasAutoLabel, ...c }) => ({
    ...c,
    share: totalPicked > 0 ? c.picked / totalPicked : 0,
    needsAttention: totalPicked >= 3 && c.picked === 0 && c.total > 0 && (c.startMs !== null || hasAutoLabel),
  }))
}

/** Resolves reviewer A & B display names using custom names or event-aware localized defaults. */
export function resolveReviewerNames(
  project: Pick<ProjectSummary, 'eventType' | 'reviewerA' | 'reviewerB'> | null,
  t: Translate,
): { a: string; b: string } {
  const ev = project?.eventType ?? 'general'
  const fallbackA =
    ev === 'wedding'
      ? t('selo.joint.defaults.weddingA')
      : ev === 'doljanchi'
        ? t('selo.joint.defaults.doljanchiA')
        : t('selo.joint.defaults.generalA')
  const fallbackB =
    ev === 'wedding'
      ? t('selo.joint.defaults.weddingB')
      : ev === 'doljanchi'
        ? t('selo.joint.defaults.doljanchiB')
        : t('selo.joint.defaults.generalB')
  return {
    a: project?.reviewerA?.trim() || fallbackA,
    b: project?.reviewerB?.trim() || fallbackB,
  }
}

/** Formats a scene's capture time range as "HH:MM" or "HH:MM–HH:MM" (EXIF UTC). */
export function formatChapterTime(startMs: number | null, endMs: number | null): string | null {
  if (startMs === null) return null
  const fmt = (ms: number) => {
    const d = new Date(ms)
    const hh = String(d.getUTCHours()).padStart(2, '0')
    const mm = String(d.getUTCMinutes()).padStart(2, '0')
    return `${hh}:${mm}`
  }
  const start = fmt(startMs)
  if (endMs === null || Math.abs(endMs - startMs) < 60_000) return start
  const end = fmt(endMs)
  return start === end ? start : `${start}–${end}`
}
