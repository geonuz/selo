import { beforeEach, describe, expect, it } from 'vitest'
import { setApi } from '@/lib/api'
import { createMockApi } from '@/lib/api/mock'
import { MOCK_SETTINGS } from '@/lib/api/mock/fixtures'
import type { ExportOptions } from '@/lib/contract'
import { useAppStore } from './app-store'
import { useExportStore } from './export-store'

const PROJECT = 'prj-lea-thomas'
const LOCAL_OPTIONS: ExportOptions = {
  xmp: { enabled: false, rating: { selected: 3, toReview: 0, rejected: -1 }, label: { selected: 'green', toReview: 'yellow', rejected: 'red' }, keepUserMarks: true },
  copySelected: { enabled: false, destination: null, includeRaw: true, includeJpeg: true, keepStructure: true },
  moveRejected: { enabled: false, folderName: '_selo_rejected' },
  fileList: true,
}
const CONTEXT = { revealPath: '/Users/camille/Photos', rejectsFolder: '_selo_rejected', xmp: false }

describe('export store: local export', () => {
  beforeEach(() => {
    const api = createMockApi({ thumbnails: false, storage: null, latency: 0, speed: 50 })
    setApi(api)
    useExportStore.getState().reset()
    useAppStore.setState({ settings: { ...MOCK_SETTINGS }, dialog: null })
  })

  it('exports locally and transitions to done with report', async () => {
    await useExportStore.getState().run(PROJECT, LOCAL_OPTIONS, CONTEXT)
    expect(useExportStore.getState()).toMatchObject({ phase: 'done', error: null })
    expect(useExportStore.getState().report?.fileListPath).toBeTruthy()
  })

  it('resets back to configure cleanly', async () => {
    await useExportStore.getState().run(PROJECT, LOCAL_OPTIONS, CONTEXT)
    useExportStore.getState().reset()
    expect(useExportStore.getState()).toMatchObject({ phase: 'configure', report: null, error: null })
  })
})
