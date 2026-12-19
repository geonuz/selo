import { create } from 'zustand'
import type { AnalysisSummary, CullSettings, DecisionCounts, DecisionMove, FinalDecision, PhotoView, Progress, ProjectSummary } from '@/lib/contract'
import { api, toCullError } from '@/lib/api'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { playSound } from '@/lib/sound'

/** A photo that just went through the analysis (the analysis screen shows the last ones). */
export interface RecentPhoto {
  id: string
  thumbUrl: string
  decision: FinalDecision
}

export interface QueuedMove extends DecisionMove {
  seq: number
}

const RECENT_MAX = 7
const MOVES_MAX = 8

export interface AnalysisState {
  projectId: string | null
  /** project being analysed (name and size for the analysis screen) */
  project: ProjectSummary | null
  recent: RecentPhoto[]
  /** recent pile-to-pile reclassifications to animate gliding between categories */
  moves: QueuedMove[]
  /** decisions of the photos analysed by this run only (a rerun starts from zero) */
  counts: DecisionCounts
  running: boolean
  cancelled: boolean
  settings: CullSettings | null
  progress: Progress | null
  startedAt: number | null
  lastSummary: AnalysisSummary | null
  error: { code: string; message: string } | null
  /**
   * The sort that just ended offers the support dialog on the way to its
   * review (free version only, see `src/store/support.ts`): set by a real end
   * with photos sorted, spent on the first way to the review, cleared by the
   * next start, a cancel or an error.
   */
  supportOffered: boolean
  /** the support dialog is open over the result, before the review */
  supportOpen: boolean
  prepare: (project: ProjectSummary, fresh?: boolean) => void
  start: (projectId: string, settings: CullSettings, fresh?: boolean) => Promise<void>
  onPhotos: (projectId: string, photos: PhotoView[]) => void
  cancel: () => Promise<void>
  onProgress: (progress: Progress & { projectId: string; counts?: DecisionCounts; moves?: DecisionMove[] }) => void
  onDone: (summary: AnalysisSummary) => void
  onError: (event: { projectId: string; code: string; message: string }) => void
  dismissError: () => void
  /** the way to the review: spends the offer, the dialog open or not */
  setSupportOpen: (open: boolean) => void
}

const ZERO: DecisionCounts = { selected: 0, alternative: 0, toReview: 0, rejected: 0 }
/** Decision of each photo of the current run, so a photo sent twice counts once. */
let decided = new Map<string, FinalDecision>()
/** True once the engine sends authoritative post-decide counts in `analysis-progress`. */
let hasAuthoritativeCounts = false
let moveSeq = 0

export const useAnalysisStore = create<AnalysisState>((set, get) => ({
  projectId: null,
  project: null,
  recent: [],
  moves: [],
  counts: ZERO,
  running: false,
  cancelled: false,
  settings: null,
  progress: null,
  startedAt: null,
  lastSummary: null,
  error: null,
  supportOffered: false,
  supportOpen: false,

  prepare: (project, fresh = false) => {
    decided = new Map()
    const hasPartial = (project.analyzedCount ?? 0) > 0
    const resumeCounts = !fresh && hasPartial ? project.counts : ZERO
    hasAuthoritativeCounts = !fresh && hasPartial
    set({
      project,
      projectId: project.id,
      recent: [],
      moves: [],
      counts: resumeCounts,
      lastSummary: null,
      error: null,
      cancelled: false,
      supportOffered: false,
      supportOpen: false,
    })
  },

  onPhotos: (projectId, photos) => {
    const s = get()
    if (!s.running || projectId !== s.projectId) return
    const analysed = photos.filter((p) => p.status === 'analyzed')
    if (analysed.length && !hasAuthoritativeCounts) {
      const counts = { ...s.counts }
      for (const p of analysed) {
        const before = decided.get(p.id)
        if (before) counts[before] -= 1
        counts[p.decision] += 1
        decided.set(p.id, p.decision)
      }
      set({ counts })
    }
    const fresh = analysed.filter((p): p is PhotoView & { thumbUrl: string } => p.thumbUrl !== null)
    if (!fresh.length) return
    const ids = new Set(fresh.map((p) => p.id))
    const recent = [...s.recent.filter((r) => !ids.has(r.id)), ...fresh.map((p) => ({ id: p.id, thumbUrl: p.thumbUrl, decision: p.decision }))]
    set({ recent: recent.slice(-RECENT_MAX) })
  },

  start: async (projectId, settings, fresh = false) => {
    const prev = get()
    const resuming = !fresh && prev.projectId === projectId && (prev.project?.analyzedCount ?? 0) > 0
    decided = new Map()
    hasAuthoritativeCounts = resuming
    const initialDone = resuming ? prev.project?.analyzedCount ?? 0 : 0
    const initialTotal = resuming ? prev.project?.photoCount ?? 0 : 0
    set({
      projectId,
      counts: resuming ? prev.counts : ZERO,
      moves: [],
      lastSummary: null,
      running: true,
      cancelled: false,
      settings,
      startedAt: Date.now(),
      error: null,
      supportOffered: false,
      supportOpen: false,
      progress: { stage: 'scanning', done: initialDone, total: initialTotal, current: null, photosPerSecond: 0, etaMs: null },
    })
    try {
      await api().startAnalysis(projectId, settings, fresh)
    } catch (error) {
      const e = toCullError(error)
      get().onError({ projectId, code: e.code, message: e.message })
    }
  },

  cancel: async () => {
    const { projectId, running } = get()
    if (!projectId || !running) return
    set({ running: false, cancelled: true, lastSummary: null, supportOffered: false, supportOpen: false })
    try {
      await api().cancelAnalysis(projectId)
    } finally {
      notify({ title: t('analysis.cancelled') })
    }
  },

  onProgress: (progress) => {
    const s = get()
    if (!s.running || progress.projectId !== s.projectId) return
    const { projectId: _ignored, counts, moves, ...rest } = progress
    void _ignored
    const patch: Partial<AnalysisState> = { progress: rest }
    if (counts) {
      hasAuthoritativeCounts = true
      patch.counts = {
        selected: counts.selected ?? 0,
        alternative: counts.alternative ?? 0,
        toReview: counts.toReview ?? 0,
        rejected: counts.rejected ?? 0,
      }
    }
    if (moves?.length) {
      const nextMoves = [...s.moves, ...moves.map((m) => ({ ...m, seq: ++moveSeq }))].slice(-MOVES_MAX)
      patch.moves = nextMoves
    }
    set(patch)
  },

  onDone: (summary) => {
    const s = get()
    if (summary.projectId !== s.projectId) return
    // A cancelled run also ends with a summary: only a real end celebrates.
    if (!s.running) return
    // The result and the review stay; the support dialog only when photos were really sorted (not every file failed).
    set({ running: false, lastSummary: summary, progress: null, supportOffered: summary.analyzed > 0 })
    playSound('analysisDone')
  },

  onError: (event) => {
    const s = get()
    if (event.projectId !== s.projectId || event.code === 'cancelled') return
    set({ running: false, progress: null, supportOffered: false, supportOpen: false, error: { code: event.code, message: event.message } })
    notify({ title: t('analysis.errorTitle'), description: event.message, tone: 'danger' })
  },

  dismissError: () => set({ error: null }),

  setSupportOpen: (supportOpen) => set({ supportOpen, supportOffered: false }),
}))
