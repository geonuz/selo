import { create } from 'zustand'
import type { FinalDecision } from '@/lib/contract'

export type WorkspaceMode = 'grid' | 'loupe' | 'compare'
export type CompareMode = 'burst' | 'promote' | 'trim'

/** Normalised zoom state shared by the loupe and the compare panes. */
export interface ZoomState {
  active: boolean
  /** point of the image kept at the centre of the view, 0..1 */
  x: number
  y: number
  /**
   * Zoom multiplier relative to the default click-zoom (100%) scale.
   * 1 = default click zoom (100%), <1 = intermediate between fit and 100%, up to 4 = 400%.
   */
  level?: number
}

export const COMPARE_PAGE_SIZE = 4
export const MAX_ZOOM_LEVEL = 4

/** Keyboard 1–4 rotation order requested by user: 제외 -> 보류 -> 후보 -> 선택. */
export const COMPARE_ROTATION: readonly FinalDecision[] = ['rejected', 'toReview', 'alternative', 'selected']

export function nextRotatedDecision(current: FinalDecision): FinalDecision {
  const idx = COMPARE_ROTATION.indexOf(current)
  return COMPARE_ROTATION[(idx + 1) % COMPARE_ROTATION.length]
}

interface WorkspaceState {
  mode: WorkspaceMode
  /** where the compare view was opened from: closing it goes back there */
  compareFrom: 'grid' | 'loupe'
  /** burst = similar-shots compare; promote = Alternative -> Selected curate; trim = over-quota Selected refine */
  compareMode: CompareMode
  /** full source pool before optional re-compare narrowing */
  compareFullIds: string[]
  /** active round pool shown in the compare grid */
  compareIds: string[]
  comparePage: number
  compareRound: number
  /** per-photo draft overrides (only modified photos live here; nothing persisted until Apply) */
  draftDecisions: Record<string, FinalDecision>
  /** currently inspected category bucket in the bottom dock (used by the Re-compare button) */
  activeDraftBucket: FinalDecision
  /** shows confirmation dialog when leaving compare with unapplied draft edits */
  compareExitPrompt: boolean
  /** Timeline chapter bar visibility. */
  chaptersOpen: boolean
  /** Opens the Group Photo Face Audit modal inside Loupe. */
  faceAuditOpen: boolean
  zoom: ZoomState
  /** the loupe's photo alone, the window in full screen (F); only in the loupe */
  fullscreen: boolean
  searchFocusTick: number
  openLoupe: () => void
  closeOverlay: () => void
  toggleLoupe: () => void
  openCompare: (ids: string[], mode?: CompareMode) => void
  setDraftDecision: (photoId: string, decision: FinalDecision) => void
  cycleDraftDecision: (photoId: string, currentDecision: FinalDecision) => void
  setActiveDraftBucket: (bucket: FinalDecision) => void
  setCompareExitPrompt: (open: boolean) => void
  recompareBucket: (bucketIds: string[]) => void
  resetCompareDraft: () => void
  setComparePage: (page: number) => void
  toggleChapters: () => void
  setFaceAuditOpen: (open: boolean) => void
  setZoom: (zoom: Partial<ZoomState>) => void
  resetZoom: () => void
  /** F: enters full screen (opening the loupe from the grid) or leaves it */
  toggleFullscreen: () => void
  /** leaves full screen (Esc, or the window left it: the green button) */
  exitFullscreen: () => void
  requestSearchFocus: () => void
  reset: () => void
}

const NO_ZOOM: ZoomState = { active: false, x: 0.5, y: 0.5, level: 1 }

const EMPTY_COMPARE = {
  compareMode: 'burst' as CompareMode,
  compareFullIds: [] as string[],
  compareIds: [] as string[],
  comparePage: 0,
  compareRound: 1,
  draftDecisions: {} as Record<string, FinalDecision>,
  activeDraftBucket: 'selected' as FinalDecision,
  compareExitPrompt: false,
}

export const useWorkspaceStore = create<WorkspaceState>((set, get) => ({
  mode: 'grid',
  compareFrom: 'grid',
  ...EMPTY_COMPARE,
  chaptersOpen: true,
  faceAuditOpen: false,
  zoom: NO_ZOOM,
  fullscreen: false,
  searchFocusTick: 0,

  openLoupe: () => set({ mode: 'loupe', zoom: NO_ZOOM }),

  // Compare opened from the loupe goes back to it (same photo); anything else to the grid.
  // Closing compare discards any unapplied draft changes.
  closeOverlay: () => {
    const { mode, compareFrom } = get()
    set({
      mode: mode === 'compare' && compareFrom === 'loupe' ? 'loupe' : 'grid',
      compareFrom: 'grid',
      zoom: NO_ZOOM,
      ...EMPTY_COMPARE,
      faceAuditOpen: false,
      fullscreen: false,
    })
  },

  toggleLoupe: () => set({ mode: get().mode === 'loupe' ? 'grid' : 'loupe', zoom: NO_ZOOM, faceAuditOpen: false, fullscreen: false }),

  openCompare: (ids, compareMode = 'burst') => {
    if (ids.length < 2) return
    const { mode, compareFrom } = get()
    set({
      mode: 'compare',
      compareFrom: mode === 'compare' ? compareFrom : mode,
      compareMode,
      compareFullIds: [...ids],
      compareIds: [...ids],
      comparePage: 0,
      compareRound: 1,
      draftDecisions: {},
      activeDraftBucket: 'selected',
      zoom: NO_ZOOM,
      fullscreen: false,
    })
  },

  setDraftDecision: (photoId, decision) => {
    set((s) => ({
      draftDecisions: { ...s.draftDecisions, [photoId]: decision },
      activeDraftBucket: decision,
    }))
  },

  cycleDraftDecision: (photoId, currentDecision) => {
    const next = nextRotatedDecision(currentDecision)
    set((s) => ({
      draftDecisions: { ...s.draftDecisions, [photoId]: next },
      activeDraftBucket: next,
    }))
  },

  setActiveDraftBucket: (bucket) => set({ activeDraftBucket: bucket }),

  setCompareExitPrompt: (compareExitPrompt) => set({ compareExitPrompt }),

  recompareBucket: (bucketIds) => {
    if (bucketIds.length < 2) return
    set((s) => ({
      compareIds: [...bucketIds],
      comparePage: 0,
      compareRound: s.compareRound + 1,
      zoom: NO_ZOOM,
    }))
  },

  resetCompareDraft: () => {
    const s = get()
    set({
      compareIds: [...s.compareFullIds],
      comparePage: 0,
      compareRound: 1,
      draftDecisions: {},
      activeDraftBucket: 'selected',
      zoom: NO_ZOOM,
    })
  },

  setComparePage: (page) => {
    const pages = Math.max(1, Math.ceil(get().compareIds.length / COMPARE_PAGE_SIZE))
    set({ comparePage: Math.min(pages - 1, Math.max(0, page)) })
  },

  toggleChapters: () => set({ chaptersOpen: !get().chaptersOpen }),
  setFaceAuditOpen: (faceAuditOpen) => set({ faceAuditOpen }),
  setZoom: (zoom) => {
    const prev = get().zoom
    const next = { ...prev, ...zoom }
    if (!next.active) {
      set({ zoom: NO_ZOOM })
    } else {
      set({ zoom: { ...next, level: next.level ?? (prev.active ? (prev.level ?? 1) : 1) } })
    }
  },
  resetZoom: () => set({ zoom: NO_ZOOM }),

  toggleFullscreen: () => {
    const { mode, fullscreen } = get()
    if (fullscreen) set({ fullscreen: false })
    else if (mode === 'loupe') set({ fullscreen: true, faceAuditOpen: false })
    else if (mode === 'grid') set({ mode: 'loupe', zoom: NO_ZOOM, faceAuditOpen: false, fullscreen: true })
  },

  exitFullscreen: () => {
    if (get().fullscreen) set({ fullscreen: false })
  },

  requestSearchFocus: () => set({ searchFocusTick: get().searchFocusTick + 1 }),

  reset: () =>
    set({
      mode: 'grid',
      compareFrom: 'grid',
      ...EMPTY_COMPARE,
      faceAuditOpen: false,
      zoom: NO_ZOOM,
      fullscreen: false,
    }),
}))

if (import.meta.hot) {
  import.meta.hot.accept(() => window.location.reload())
}
