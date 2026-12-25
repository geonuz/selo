import { beforeEach, describe, expect, it, vi } from 'vitest'
import { setApi } from '@/lib/api'
import { createMockApi } from '@/lib/api/mock'
import { MOCK_APP_INFO, MOCK_SETTINGS } from '@/lib/api/mock/fixtures'
import { type CullApi, DEFAULT_SETTINGS } from '@/lib/contract'
import { setNotifier, type ToastInput } from '@/lib/notify'
import { useAppStore } from './app-store'

describe('app store', () => {
  let api: CullApi
  let toasts: ToastInput[]

  beforeEach(() => {
    api = createMockApi({ storage: null, latency: 0, speed: 50 })
    setApi(api)
    toasts = []
    setNotifier((toast) => toasts.push(toast))
    useAppStore.setState({ appInfo: MOCK_APP_INFO, settings: { ...MOCK_SETTINGS }, screen: 'home', dialog: null, pendingAnalysis: null, opening: null, openError: null, projects: [] })
  })

  it('says when a project could not be removed', async () => {
    const projects = await api.listProjects()
    useAppStore.setState({ projects })
    vi.spyOn(api, 'removeProject').mockRejectedValue(new Error('disk full'))
    await useAppStore.getState().removeProject(projects[0].id)
    expect(toasts.map((toast) => toast.description)).toEqual(['disk full'])
    await vi.waitFor(() => expect(useAppStore.getState().projects).toHaveLength(projects.length))
  })

  it('saves the target before the first analysis', async () => {
    const start = vi.spyOn(api, 'startAnalysis').mockResolvedValue()
    const [project] = await api.listProjects()
    useAppStore.setState({ pendingAnalysis: project })
    await useAppStore.getState().confirmAnalysis(DEFAULT_SETTINGS, false, { targetCount: 60 })
    expect((await api.getProject(project.id)).project.targetCount).toBe(60)
    expect(start).toHaveBeenCalledOnce()
    expect(toasts).toEqual([])
  })

  it('says when the target could not be saved, and still analyses', async () => {
    const start = vi.spyOn(api, 'startAnalysis').mockResolvedValue()
    vi.spyOn(api, 'updateProjectMeta').mockRejectedValue(new Error('locked'))
    const [project] = await api.listProjects()
    useAppStore.setState({ pendingAnalysis: project })
    await useAppStore.getState().confirmAnalysis(DEFAULT_SETTINGS, false, { targetCount: 60 })
    expect(toasts).toMatchObject([{ tone: 'danger', description: 'locked' }])
    expect(start).toHaveBeenCalledOnce()
  })

  it('does not analyse before the models are there', async () => {
    const start = vi.spyOn(api, 'startAnalysis').mockResolvedValue()
    useAppStore.setState({ appInfo: { ...MOCK_APP_INFO, modelsReady: false } })
    const [project] = await api.listProjects()
    await useAppStore.getState().analyze(project)
    expect(start).not.toHaveBeenCalled()
    expect(useAppStore.getState().screen).toBe('home')
    expect(toasts).toMatchObject([{ tone: 'warning' }])
  })

  it('puts a setting back when the engine refuses it', async () => {
    vi.spyOn(api, 'setSettings').mockRejectedValue(new Error('read-only'))
    const before = useAppStore.getState().settings?.background
    await useAppStore.getState().updateSettings({ background: !before })
    expect(useAppStore.getState().settings?.background).toBe(before)
    expect(toasts).toHaveLength(1)
  })

  it('keeps the folder and the code of an opening that failed', async () => {
    vi.spyOn(api, 'openFolder').mockRejectedValue({ code: 'noPhotos', message: 'empty' })
    await useAppStore.getState().openFolder('D:/Empty')
    expect(useAppStore.getState()).toMatchObject({ opening: null, openError: { code: 'noPhotos', path: 'D:/Empty' } })
  })
})
