import { beforeEach, describe, expect, it, vi } from 'vitest'
import { setApi } from '@/lib/api'
import { createMockApi } from '@/lib/api/mock'
import { DEFAULT_SETTINGS } from '@/lib/contract'
import { useAnalysisStore } from './analysis-store'
import { useAppStore } from './app-store'
import { useReviewStore } from './review-store'

describe('cancelAnalysis navigation', () => {
  beforeEach(() => {
    const mock = createMockApi()
    setApi(mock)
    vi.spyOn(mock, 'startAnalysis').mockResolvedValue()
    vi.spyOn(mock, 'cancelAnalysis').mockResolvedValue()
    useAppStore.setState({ screen: 'analysis', dialog: null, pendingAnalysis: null })
    useAnalysisStore.setState({
      projectId: null,
      project: null,
      recent: [],
      counts: { selected: 0, alternative: 0, toReview: 0, rejected: 0 },
      running: false,
      cancelled: false,
      progress: null,
      lastSummary: null,
      error: null,
      supportOffered: false,
      supportOpen: false,
    })
  })

  it('returns to home when cancelled before any photo is analyzed', async () => {
    await useAnalysisStore.getState().start('proj-1', DEFAULT_SETTINGS)
    await useAppStore.getState().cancelAnalysis()
    expect(useAnalysisStore.getState().running).toBe(false)
    expect(useAnalysisStore.getState().cancelled).toBe(true)
    expect(useAppStore.getState().screen).toBe('home')
  })

  it('opens workspace with partial results when photos were already analyzed', async () => {
    const mock = createMockApi()
    const projects = await mock.listProjects()
    const target = projects.find((p) => p.analyzedAt !== null) ?? projects[0]
    setApi(mock)
    vi.spyOn(mock, 'startAnalysis').mockResolvedValue()
    vi.spyOn(mock, 'cancelAnalysis').mockResolvedValue()

    await useAnalysisStore.getState().start(target.id, DEFAULT_SETTINGS)
    useAnalysisStore.setState({ counts: { selected: 3, alternative: 2, toReview: 1, rejected: 2 } })

    await useAppStore.getState().cancelAnalysis()
    expect(useAnalysisStore.getState().cancelled).toBe(true)
    expect(useAppStore.getState().screen).toBe('workspace')
    expect(useReviewStore.getState().projectId).toBe(target.id)
  })

  it('reopens partially analyzed project directly in workspace instead of pre-analysis dialog', async () => {
    const mock = createMockApi()
    const projects = await mock.listProjects()
    const base = projects.find((p) => p.analyzedAt !== null) ?? projects[0]
    const partial = { ...base, analyzedAt: null, analyzedCount: 12 }
    setApi(mock)
    useAppStore.setState({ screen: 'home', dialog: null, pendingAnalysis: null })

    await useAppStore.getState().openProject(partial)
    expect(useAppStore.getState().dialog).toBeNull()
    expect(useAppStore.getState().screen).toBe('workspace')
    expect(useReviewStore.getState().projectId).toBe(partial.id)
  })

  it('keeps authoritative counts steady and queues pile-to-pile moves from analysis-progress', async () => {
    await useAnalysisStore.getState().start('proj-1', DEFAULT_SETTINGS)
    useAnalysisStore.getState().onProgress({
      projectId: 'proj-1',
      stage: 'analyzing',
      done: 40,
      total: 100,
      current: null,
      photosPerSecond: 10,
      etaMs: 6000,
      counts: { selected: 30, alternative: 8, toReview: 1, rejected: 1 },
      moves: [{ id: 'p1', thumbUrl: 'thumb://p1', from: 'selected', to: 'alternative' }],
    })
    // Subsequent photo batch should not inflate authoritative counts.
    useAnalysisStore.getState().onPhotos('proj-1', [
      {
        id: 'p2',
        relPath: 'p2.jpg',
        fileName: 'p2.jpg',
        kind: 'jpeg',
        hasRaw: false,
        hasJpeg: true,
        sizeBytes: 100,
        capturedAt: null,
        width: 100,
        height: 100,
        exif: { camera: null, lens: null, iso: null, shutter: null, aperture: null, focalLength: null },
        thumbUrl: 'thumb://p2',
        status: 'analyzed',
        error: null,
        assessment: null,
        faces: [],
        mark: { flag: 'none', rating: 0, label: 'none', stage: 'none', retouchNote: '', voteA: 'none', voteB: 'none' },
        decision: 'selected',
        sceneId: null,
      },
    ])
    expect(useAnalysisStore.getState().counts).toEqual({ selected: 30, alternative: 8, toReview: 1, rejected: 1 })
    expect(useAnalysisStore.getState().moves).toHaveLength(1)
    expect(useAnalysisStore.getState().moves[0]).toMatchObject({ id: 'p1', from: 'selected', to: 'alternative' })
  })
})
