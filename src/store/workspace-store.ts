import { create } from 'zustand'

export type WorkspaceMode = 'grid' | 'loupe' | 'compare'
export type CompareMode = 'burst' | 'promote' | 'trim'

/** Normalised zoom state shared by the loupe and the compare panes. */
export interface ZoomState {
  active: boolean
  /** point of the image kept at the centre of the view, 0..1 */
  x: number
  y: number
}

export const COMPARE_PAGE_SIZE = 4
export const COMPARE_TOP_LIMIT = 12

interface WorkspaceState {
  mode: WorkspaceMode
  /** where the compare view was opened from: closing it goes back there */
  compareFrom: 'grid' | 'loupe'
  /** burst = similar-shots compare; promote = Alternative -> Selected world cup; trim = over-quota Selected diet */
  compareMode: CompareMode
  /** full source pool before optional top-N cap */
  compareFullIds: string[]
  /** when true on large bursts (>12), focus on the top 12 AI-ranked frames first */
  compareTopOnly: boolean
  /** active round pool */
  compareIds: string[]
  comparePage: number
  compareRound: number
  /** draft winners chosen in the current round (not persisted until Apply) */
  draftWinners: string[]
  /** draft eliminated frames across rounds (not persisted until Apply) */
  draftEliminated: string[]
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
  toggleCompareTopOnly: () => void
  pickCompareDraft: (winnerId: string, pageIds: string[]) => void
  toggleCompareWinner: (photoId: string) => void
  restoreCompareEliminated: (photoId: string) => void
  advanceCompareRound: () => void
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

const NO_ZOOM: ZoomState = { active: false, x: 0.5, y: 0.5 }

const EMPTY_COMPARE = {
  compareMode: 'burst' as CompareMode,
  compareFullIds: [] as string[],
  compareTopOnly: false,
  compareIds: [] as string[],
  comparePage: 0,
  compareRound: 1,
  draftWinners: [] as string[],
  draftEliminated: [] as string[],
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
    const topOnly = compareMode === 'burst' && ids.length > COMPARE_TOP_LIMIT
    const activeIds = topOnly ? ids.slice(0, COMPARE_TOP_LIMIT) : [...ids]
    set({
      mode: 'compare',
      compareFrom: mode === 'compare' ? compareFrom : mode,
      compareMode,
      compareFullIds: [...ids],
      compareTopOnly: topOnly,
      compareIds: activeIds,
      comparePage: 0,
      compareRound: 1,
      draftWinners: [],
      draftEliminated: [],
      zoom: NO_ZOOM,
      fullscreen: false,
    })
  },

  toggleCompareTopOnly: () => {
    const s = get()
    if (s.compareFullIds.length <= COMPARE_TOP_LIMIT) return
    const nextTop = !s.compareTopOnly
    set({
      compareTopOnly: nextTop,
      compareIds: nextTop ? s.compareFullIds.slice(0, COMPARE_TOP_LIMIT) : [...s.compareFullIds],
      comparePage: 0,
      compareRound: 1,
      draftWinners: [],
      draftEliminated: [],
      zoom: NO_ZOOM,
    })
  },

  pickCompareDraft: (winnerId, pageIds) => {
    const s = get()
    const winners = s.draftWinners.includes(winnerId) ? [...s.draftWinners] : [...s.draftWinners, winnerId]
    const winnerSet = new Set(winners)
    const eliminatedSet = new Set(s.draftEliminated.filter((id) => !winnerSet.has(id)))
    for (const id of pageIds) {
      if (id !== winnerId && !winnerSet.has(id)) eliminatedSet.add(id)
    }
    const pages = Math.max(1, Math.ceil(s.compareIds.length / COMPARE_PAGE_SIZE))
    const nextPage = s.comparePage + 1 < pages ? s.comparePage + 1 : s.comparePage
    set({
      draftWinners: winners,
      draftEliminated: [...eliminatedSet],
      comparePage: nextPage,
    })
  },

  toggleCompareWinner: (photoId) => {
    const s = get()
    if (s.draftWinners.includes(photoId)) {
      set({ draftWinners: s.draftWinners.filter((id) => id !== photoId) })
    } else {
      set({
        draftWinners: [...s.draftWinners, photoId],
        draftEliminated: s.draftEliminated.filter((id) => id !== photoId),
      })
    }
  },

  restoreCompareEliminated: (photoId) => {
    const s = get()
    set({
      draftEliminated: s.draftEliminated.filter((id) => id !== photoId),
      draftWinners: s.draftWinners.includes(photoId) ? s.draftWinners : [...s.draftWinners, photoId],
    })
  },

  advanceCompareRound: () => {
    const s = get()
    if (s.draftWinners.length < 2) return
    set({
      compareIds: [...s.draftWinners],
      comparePage: 0,
      compareRound: s.compareRound + 1,
      draftWinners: [],
      zoom: NO_ZOOM,
    })
  },

  resetCompareDraft: () => {
    const s = get()
    const activeIds = s.compareTopOnly ? s.compareFullIds.slice(0, COMPARE_TOP_LIMIT) : [...s.compareFullIds]
    set({
      compareIds: activeIds,
      comparePage: 0,
      compareRound: 1,
      draftWinners: [],
      draftEliminated: [],
      zoom: NO_ZOOM,
    })
  },

  setComparePage: (page) => {
    const pages = Math.max(1, Math.ceil(get().compareIds.length / COMPARE_PAGE_SIZE))
    set({ comparePage: Math.min(pages - 1, Math.max(0, page)) })
  },

  toggleChapters: () => set({ chaptersOpen: !get().chaptersOpen }),
  setFaceAuditOpen: (faceAuditOpen) => set({ faceAuditOpen }),
  setZoom: (zoom) => set({ zoom: { ...get().zoom, ...zoom } }),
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
