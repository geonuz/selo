import { create } from 'zustand'
import { createJSONStorage, persist, type StateStorage } from 'zustand/middleware'
import type { ColorLabel, Language, XmpDecision, XmpExportOptions } from '@/lib/contract'
import { isLanguage } from '@/lib/i18n'
import { resolveLabelLanguage } from '@/lib/label-names'

export interface XmpMapping {
  rating: Record<XmpDecision, number>
  label: Record<XmpDecision, ColorLabel>
  labelLanguage: Language | null
}

export const DEFAULT_XMP_MAPPING: XmpMapping = {
  rating: { selected: 3, toReview: 0, rejected: -1 },
  label: { selected: 'green', toReview: 'yellow', rejected: 'red' },
  labelLanguage: null,
}

export interface PrefsState {
  thumbSize: number
  sidebarOpen: boolean
  inspectorOpen: boolean
  autoAdvance: boolean
  includeSubfolders: boolean
  sounds: boolean
  xmpMapping: XmpMapping
  dismissedUpdate: string | null
  setThumbSize: (size: number) => void
  toggleSidebar: () => void
  toggleInspector: () => void
  setAutoAdvance: (value: boolean) => void
  setIncludeSubfolders: (value: boolean) => void
  setSounds: (value: boolean) => void
  setXmpMapping: (decision: XmpDecision, patch: { rating?: number; label?: ColorLabel }) => void
  setLabelLanguage: (language: Language | null) => void
  setDismissedUpdate: (version: string) => void
}

export const THUMB_MIN = 120
export const THUMB_MAX = 360

export function xmpExportMapping(mapping: XmpMapping, appLanguage: Language): Pick<XmpExportOptions, 'rating' | 'label' | 'labelLanguage'> {
  return { rating: mapping.rating, label: mapping.label, labelLanguage: resolveLabelLanguage(mapping.labelLanguage, appLanguage) }
}

export function migratePrefs(persisted: unknown): Partial<PrefsState> {
  const state = (persisted && typeof persisted === 'object' ? persisted : {}) as Partial<PrefsState>
  const mapping = state.xmpMapping as Partial<XmpMapping> | undefined
  if (!mapping || typeof mapping !== 'object') return { ...state, xmpMapping: DEFAULT_XMP_MAPPING }
  return {
    ...state,
    xmpMapping: {
      rating: { ...DEFAULT_XMP_MAPPING.rating, ...mapping.rating },
      label: { ...DEFAULT_XMP_MAPPING.label, ...mapping.label },
      labelLanguage: isLanguage(mapping.labelLanguage) ? mapping.labelLanguage : null,
    },
  }
}

const memory = new Map<string, string>()
const safeStorage: StateStorage = {
  getItem: (name) => {
    try {
      return localStorage.getItem(name)
    } catch {
      return memory.get(name) ?? null
    }
  },
  setItem: (name, value) => {
    try {
      localStorage.setItem(name, value)
    } catch {
      memory.set(name, value)
    }
  },
  removeItem: (name) => {
    try {
      localStorage.removeItem(name)
    } catch {
      memory.delete(name)
    }
  },
}

export const usePrefsStore = create<PrefsState>()(
  persist(
    (set) => ({
      thumbSize: 208,
      sidebarOpen: true,
      inspectorOpen: true,
      autoAdvance: true,
      includeSubfolders: true,
      sounds: true,
      xmpMapping: DEFAULT_XMP_MAPPING,
      dismissedUpdate: null,
      setThumbSize: (size) => set({ thumbSize: Math.round(Math.min(THUMB_MAX, Math.max(THUMB_MIN, size))) }),
      toggleSidebar: () => set((s) => ({ sidebarOpen: !s.sidebarOpen })),
      toggleInspector: () => set((s) => ({ inspectorOpen: !s.inspectorOpen })),
      setAutoAdvance: (autoAdvance) => set({ autoAdvance }),
      setIncludeSubfolders: (includeSubfolders) => set({ includeSubfolders }),
      setSounds: (sounds) => set({ sounds }),
      setXmpMapping: (decision, patch) =>
        set(({ xmpMapping }) => ({
          xmpMapping: {
            rating: patch.rating === undefined ? xmpMapping.rating : { ...xmpMapping.rating, [decision]: patch.rating },
            label: patch.label === undefined ? xmpMapping.label : { ...xmpMapping.label, [decision]: patch.label },
            labelLanguage: xmpMapping.labelLanguage,
          },
        })),
      setLabelLanguage: (labelLanguage) => set(({ xmpMapping }) => ({ xmpMapping: { ...xmpMapping, labelLanguage } })),
      setDismissedUpdate: (dismissedUpdate) => set({ dismissedUpdate }),
    }),
    {
      name: 'pelli-cull:prefs',
      version: 2,
      storage: createJSONStorage(() => safeStorage),
      migrate: (persisted) => migratePrefs(persisted) as PrefsState,
      merge: (persisted, current) => ({ ...current, ...migratePrefs(persisted) }),
      partialize: (s) => ({
        thumbSize: s.thumbSize,
        sidebarOpen: s.sidebarOpen,
        inspectorOpen: s.inspectorOpen,
        autoAdvance: s.autoAdvance,
        includeSubfolders: s.includeSubfolders,
        sounds: s.sounds,
        xmpMapping: s.xmpMapping,
        dismissedUpdate: s.dismissedUpdate,
      }),
    },
  ),
)
