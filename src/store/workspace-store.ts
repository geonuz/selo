import { create } from 'zustand'
import type { FinalDecision } from '@/lib/contract'
import type { Direction } from '@/lib/review/selection'

export type WorkspaceMode = 'grid' | 'loupe' | 'compare'

export interface ZoomState {
  active: boolean
  x: number
  y: number
  level?: number
}

export const COMPARE_PAGE_SIZE = 4
export const MAX_ZOOM_LEVEL = 4

export function comparePageOf(index: number): number {
  return Math.floor(index / COMPARE_PAGE_SIZE)
}

interface WorkspaceState {
  mode: WorkspaceMode
  compareFrom: 'grid' | 'loupe'
  /** The tab being narrowed down, null for a burst or a selection. */
  compareBucket: FinalDecision | null
  compareFullIds: string[]
  compareIds: string[]
  /** The photo the keys act on; its page is shown. */
  compareIndex: number
  /** That photo alone, with its scores. The draft stays as it is. */
  compareSolo: boolean
  compareRound: number
  draftDecisions: Record<string, FinalDecision>
  draftHistory: Record<string, FinalDecision>[]
  activeDraftBucket: FinalDecision
  compareExitPrompt: boolean
  faceAuditOpen: boolean
  zoom: ZoomState
  fullscreen: boolean
  searchFocusTick: number
  openLoupe: () => void
  closeOverlay: () => void
  toggleLoupe: () => void
  openCompare: (ids: string[], bucket?: FinalDecision | null) => void
  setDraftDecision: (photoIds: string[], decision: FinalDecision) => void
  undoDraftDecision: () => void
  setActiveDraftBucket: (bucket: FinalDecision) => void
  setCompareExitPrompt: (open: boolean) => void
  recompareBucket: (bucketIds: string[]) => void
  resetCompareDraft: () => void
  setCompareIndex: (index: number) => void
  setComparePage: (page: number) => void
  moveInCompare: (dir: Direction) => void
  setCompareSolo: (solo: boolean) => void
  setFaceAuditOpen: (open: boolean) => void
  setZoom: (zoom: Partial<ZoomState>) => void
  resetZoom: () => void
  toggleFullscreen: () => void
  exitFullscreen: () => void
  requestSearchFocus: () => void
  reset: () => void
}

const NO_ZOOM: ZoomState = { active: false, x: 0.5, y: 0.5, level: 1 }

const EMPTY_COMPARE = {
  compareBucket: null as FinalDecision | null,
  compareFullIds: [] as string[],
  compareIds: [] as string[],
  compareIndex: 0,
  compareSolo: false,
  compareRound: 1,
  draftDecisions: {} as Record<string, FinalDecision>,
  draftHistory: [] as Record<string, FinalDecision>[],
  activeDraftBucket: 'selected' as FinalDecision,
  compareExitPrompt: false,
}

export const useWorkspaceStore = create<WorkspaceState>((set, get) => ({
  mode: 'grid',
  compareFrom: 'grid',
  ...EMPTY_COMPARE,
  faceAuditOpen: false,
  zoom: NO_ZOOM,
  fullscreen: false,
  searchFocusTick: 0,

  openLoupe: () => set({ mode: 'loupe', zoom: NO_ZOOM }),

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

  openCompare: (ids, compareBucket = null) => {
    if (ids.length < 2) return
    const { mode, compareFrom } = get()
    set({
      mode: 'compare',
      compareFrom: mode === 'compare' ? compareFrom : mode,
      ...EMPTY_COMPARE,
      compareBucket,
      compareFullIds: [...ids],
      compareIds: [...ids],
      zoom: NO_ZOOM,
      fullscreen: false,
    })
  },

  setDraftDecision: (photoIds, decision) => {
    set((s) => ({
      draftDecisions: { ...s.draftDecisions, ...Object.fromEntries(photoIds.map((id) => [id, decision])) },
      draftHistory: [...s.draftHistory.slice(-49), s.draftDecisions],
      activeDraftBucket: decision,
    }))
  },

  undoDraftDecision: () => {
    const { draftHistory } = get()
    const draftDecisions = draftHistory.at(-1)
    if (draftDecisions) set({ draftDecisions, draftHistory: draftHistory.slice(0, -1) })
  },

  setActiveDraftBucket: (bucket) => set({ activeDraftBucket: bucket }),

  setCompareExitPrompt: (compareExitPrompt) => set({ compareExitPrompt }),

  recompareBucket: (bucketIds) => {
    if (bucketIds.length < 2) return
    set((s) => ({
      compareIds: [...bucketIds],
      compareIndex: 0,
      compareSolo: false,
      compareRound: s.compareRound + 1,
      zoom: NO_ZOOM,
    }))
  },

  resetCompareDraft: () => {
    const s = get()
    set({
      ...EMPTY_COMPARE,
      compareBucket: s.compareBucket,
      compareFullIds: s.compareFullIds,
      compareIds: [...s.compareFullIds],
      zoom: NO_ZOOM,
    })
  },

  setCompareIndex: (index) => set({ compareIndex: Math.max(0, Math.min(get().compareIds.length - 1, index)) }),

  setComparePage: (page) => {
    const last = comparePageOf(Math.max(0, get().compareIds.length - 1))
    set({ compareIndex: Math.min(last, Math.max(0, page)) * COMPARE_PAGE_SIZE })
  },

  moveInCompare: (dir) => {
    const { compareIndex: index, compareIds, compareSolo } = get()
    if (dir === 'left' || dir === 'right') {
      get().setCompareIndex(index + (dir === 'left' ? -1 : 1))
      return
    }
    const page = comparePageOf(index)
    const next = index + (dir === 'up' ? -2 : 2)
    // Only a full page has two rows.
    const twoRows = !compareSolo && compareIds.length >= (page + 1) * COMPARE_PAGE_SIZE
    if (twoRows && next >= 0 && comparePageOf(next) === page) set({ compareIndex: next })
  },

  setCompareSolo: (compareSolo) => set({ compareSolo, zoom: NO_ZOOM }),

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
