import { create } from 'zustand'
import type { FinalDecision } from '@/lib/contract'

export type WorkspaceMode = 'grid' | 'loupe' | 'compare'
export type CompareMode = 'burst' | 'promote' | 'trim'

export interface ZoomState {
  active: boolean
  x: number
  y: number
  level?: number
}

export const COMPARE_PAGE_SIZE = 4
export const MAX_ZOOM_LEVEL = 4

export const COMPARE_ROTATION: readonly FinalDecision[] = ['rejected', 'toReview', 'alternative', 'selected']

export function nextRotatedDecision(current: FinalDecision): FinalDecision {
  const idx = COMPARE_ROTATION.indexOf(current)
  return COMPARE_ROTATION[(idx + 1) % COMPARE_ROTATION.length]
}

interface WorkspaceState {
  mode: WorkspaceMode
  compareFrom: 'grid' | 'loupe'
  compareMode: CompareMode
  compareFullIds: string[]
  compareIds: string[]
  comparePage: number
  compareRound: number
  draftDecisions: Record<string, FinalDecision>
  activeDraftBucket: FinalDecision
  compareExitPrompt: boolean
  faceAuditOpen: boolean
  zoom: ZoomState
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
