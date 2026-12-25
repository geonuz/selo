import { create } from 'zustand'
import type { AppInfo, AppSettings, CullSettings, ProjectMetaPatch, ProjectSummary } from '@/lib/contract'
import { api, initApi, toCullError } from '@/lib/api'
import { clearPreviewCaches } from '@/hooks/use-large-preview'
import { detectLanguage, isLanguage, t, useI18nStore } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { useAnalysisStore } from './analysis-store'
import { usePrefsStore } from './prefs-store'
import { useReviewStore } from './review-store'
import { useWorkspaceStore } from './workspace-store'
import { notifyError } from '@/lib/notify-error'

export type Screen = 'onboarding' | 'home' | 'analysis' | 'workspace'
export type Dialog = 'settings' | 'export' | 'shortcuts' | 'preAnalysis'
export type SettingsTab = 'general' | 'analysis' | 'privacy' | 'cache' | 'about'

export type SettingsPatch = Partial<Pick<AppSettings, 'theme' | 'language' | 'acceleration' | 'background' | 'precision' | 'cull' | 'onboarded'>>

export interface OpenError {
  code: string
  message: string
  path: string
}

export interface AppState {
  phase: 'boot' | 'ready' | 'error'
  bootError: string | null
  screen: Screen
  appInfo: AppInfo | null
  settings: AppSettings | null
  projects: ProjectSummary[]
  projectsLoaded: boolean
  opening: string | null
  openError: OpenError | null
  loadingProject: boolean
  dialog: Dialog | null
  settingsTab: SettingsTab
  pendingAnalysis: ProjectSummary | null

  boot: () => Promise<void>
  updateSettings: (patch: SettingsPatch) => Promise<void>
  clearCache: () => Promise<void>
  refreshProjects: () => Promise<void>
  startOnboarding: () => void
  finishOnboarding: () => void
  homeIntro: boolean
  consumeHomeIntro: () => void
  pickAndOpen: () => Promise<void>
  openFolder: (path: string) => Promise<void>
  openProject: (project: ProjectSummary) => Promise<void>
  removeProject: (projectId: string) => Promise<void>
  analyze: (project: ProjectSummary, settings?: CullSettings, fresh?: boolean) => Promise<void>
  confirmAnalysis: (settings: CullSettings, remember: boolean, meta?: ProjectMetaPatch) => Promise<void>
  dismissAnalysis: () => void
  cancelAnalysis: () => Promise<void>
  reviewResults: () => void
  dismissOpenError: () => void
  goHome: () => void
  openDialog: (dialog: Dialog, tab?: SettingsTab) => void
  closeDialog: () => void
}

function openBestTab(): void {
  const review = useReviewStore.getState()
  const counts = review.tabCounts
  review.setTab(
    counts.selected > 0
      ? 'selected'
      : counts.alternative > 0
        ? 'alternative'
        : counts.toReview > 0
          ? 'toReview'
          : counts.rejected > 0
            ? 'rejected'
            : 'all',
  )
}

async function firstLanguage(engine: Awaited<ReturnType<typeof initApi>>): Promise<AppSettings> {
  const language = detectLanguage()
  const saved = await engine.setSettings({ language })
  return { ...saved, language }
}

let openSeq = 0

export const useAppStore = create<AppState>((set, get) => ({
  phase: 'boot',
  bootError: null,
  screen: 'home',
  appInfo: null,
  settings: null,
  projects: [],
  projectsLoaded: false,
  opening: null,
  openError: null,
  loadingProject: false,
  dialog: null,
  settingsTab: 'general',
  pendingAnalysis: null,

  boot: async () => {
    try {
      const engine = await initApi()
      const [appInfo, stored] = await Promise.all([engine.appInfo(), engine.getSettings()])
      const settings = isLanguage(stored.language) ? stored : await firstLanguage(engine)
      useI18nStore.getState().setLanguage(settings.language)
      const screen: Screen = settings.onboarded === false ? 'onboarding' : 'home'
      set({ appInfo, settings, phase: 'ready', screen, homeIntro: screen === 'home' })
      void get().refreshProjects()
    } catch (error) {
      set({ phase: 'error', bootError: toCullError(error).message })
    }
  },

  updateSettings: async (patch) => {
    const prev = get().settings
    if (prev) set({ settings: { ...prev, ...patch } })
    if (patch.language) useI18nStore.getState().setLanguage(patch.language)
    try {
      const settings = await api().setSettings(patch)
      set({ settings })
    } catch (error) {
      if (prev) {
        const current = get().settings ?? prev
        const rolledBack: AppSettings = { ...current }
        for (const k of Object.keys(patch) as (keyof SettingsPatch)[]) {
          if (current[k] === patch[k]) {
            ;(rolledBack as unknown as Record<string, unknown>)[k] = prev[k]
          }
        }
        set({ settings: rolledBack })
        if (patch.language && current.language === patch.language) {
          useI18nStore.getState().setLanguage(prev.language)
        }
      }
      notifyError(error)
    }
  },

  clearCache: async () => {
    try {
      const settings = await api().clearCache()
      clearPreviewCaches()
      set({ settings })
      notify({ title: t('settings.cache.cleared'), tone: 'success' })
    } catch (error) {
      notifyError(error)
    }
  },

  refreshProjects: async () => {
    try {
      const projects = await api().listProjects()
      set({ projects, projectsLoaded: true })
    } catch (error) {
      set({ projectsLoaded: true })
      notifyError(error)
    }
  },

  startOnboarding: () => set({ screen: 'onboarding', dialog: null }),

  homeIntro: false,
  consumeHomeIntro: () => set({ homeIntro: false }),

  finishOnboarding: () => {
    const settings = get().settings
    if (settings && !settings.onboarded) void get().updateSettings({ onboarded: true })
    set({ screen: 'home', homeIntro: true })
    void get().refreshProjects()
  },

  pickAndOpen: async () => {
    const path = await api().pickFolder()
    if (path) await get().openFolder(path)
  },

  openFolder: async (path) => {
    if (get().opening) return
    set({ opening: path, openError: null })
    try {
      const project = await api().openFolder(path, usePrefsStore.getState().includeSubfolders)
      set({ opening: null })
      if (project.photoCount === 0) {
        set({ openError: { code: 'noPhotos', message: '', path } })
        return
      }
      void get().refreshProjects()
      await get().openProject(project)
    } catch (error) {
      const e = toCullError(error)
      set({ opening: null, openError: { code: e.code, message: e.message, path } })
    }
  },

  openProject: async (project) => {
    const analysis = useAnalysisStore.getState()
    const hasPartial =
      (project.analyzedCount ?? 0) > 0 ||
      project.counts.selected + (project.counts.alternative ?? 0) + project.counts.toReview + project.counts.rejected > 0
    if (!project.analyzedAt && !hasPartial && !(analysis.running && analysis.projectId === project.id)) {
      set({ pendingAnalysis: project, dialog: 'preAnalysis' })
      return
    }
    if (analysis.running && analysis.projectId === project.id) {
      set({ screen: 'analysis' })
      return
    }
    const seq = ++openSeq
    useWorkspaceStore.getState().reset()
    set({ screen: 'workspace', loadingProject: true })
    try {
      const data = await api().getProject(project.id)
      if (seq !== openSeq) return
      useReviewStore.getState().load(data)
      openBestTab()
    } catch (error) {
      if (seq !== openSeq) return
      notifyError(error)
      set({ screen: 'home' })
    } finally {
      if (seq === openSeq) set({ loadingProject: false })
    }
  },

  removeProject: async (projectId) => {
    const remaining = get().projects.filter((p) => p.id !== projectId)
    const wasActive = get().screen === 'workspace' && useReviewStore.getState().projectId === projectId
    set({ projects: remaining })
    try {
      await api().removeProject(projectId)
      clearPreviewCaches()
      if (wasActive) {
        if (remaining.length > 0) await get().openProject(remaining[0])
        else get().goHome()
      }
    } catch (error) {
      notifyError(error)
    } finally {
      void get().refreshProjects()
    }
  },

  analyze: async (project, settings = project.settings, fresh = false) => {
    if (!get().appInfo?.modelsReady) {
      notify({ title: t('models.notReadyTitle'), description: t('models.needed'), tone: 'warning' })
      return
    }
    const seq = ++openSeq
    useWorkspaceStore.getState().reset()
    useAnalysisStore.getState().prepare({ ...project, settings }, fresh)
    set({ screen: 'analysis', dialog: null, pendingAnalysis: null })
    try {
      const data = await api().getProject(project.id)
      if (seq !== openSeq) return
      useReviewStore.getState().load(data)
    } catch (error) {
      notifyError(error)
    }
    if (seq !== openSeq) return
    await useAnalysisStore.getState().start(project.id, settings, fresh)
  },

  confirmAnalysis: async (settings, remember, meta) => {
    const project = get().pendingAnalysis
    if (!project) return
    if (remember) void get().updateSettings({ cull: settings })
    let nextProject = project
    if (meta) {
      try {
        nextProject = await api().updateProjectMeta(project.id, meta)
      } catch (error) {
        notifyError(error)
      }
    }
    await get().analyze(nextProject, settings)
  },

  dismissAnalysis: () => set({ dialog: null, pendingAnalysis: null }),

  cancelAnalysis: async () => {
    const analysis = useAnalysisStore.getState()
    const projectId = analysis.projectId
    const analyzedCount =
      analysis.counts.selected + (analysis.counts.alternative ?? 0) + analysis.counts.toReview + analysis.counts.rejected
    await analysis.cancel()
    if (!projectId) {
      get().goHome()
      return
    }
    const review = useReviewStore.getState()
    const hasAnalyzedInReview =
      review.projectId === projectId && Object.values(review.photos).some((p) => p.status === 'analyzed')
    if (analyzedCount > 0 || hasAnalyzedInReview) {
      try {
        const data = await api().getProject(projectId)
        useReviewStore.getState().load(data, { keepView: false })
      } catch (error) {
        notifyError(error)
      }
      get().reviewResults()
      void get().refreshProjects()
    } else {
      get().goHome()
    }
  },

  reviewResults: () => {
    openBestTab()
    useWorkspaceStore.getState().reset()
    set({ screen: 'workspace' })
  },
  dismissOpenError: () => set({ openError: null }),

  goHome: () => {
    openSeq += 1
    useWorkspaceStore.getState().reset()
    set({ screen: 'home', loadingProject: false, dialog: null, pendingAnalysis: null })
    void get().refreshProjects()
  },

  openDialog: (dialog, tab) => set({ dialog, settingsTab: tab ?? get().settingsTab }),
  closeDialog: () => set({ dialog: null }),
}))

if (import.meta.hot) {
  import.meta.hot.accept(() => window.location.reload())
}
