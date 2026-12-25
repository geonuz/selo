import { COMMANDS, type CullApi, type CullEvents } from '@/lib/contract'
import { toCullError } from './errors'

export type Invoke = (command: string, args: Record<string, unknown>) => Promise<unknown>
export type Subscribe = <E extends keyof CullEvents>(
  event: E,
  handler: (payload: CullEvents[E]) => void,
) => () => void

export function createInvokeApi(rawInvoke: Invoke, on: Subscribe): CullApi {
  async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    try {
      return (await rawInvoke(command, args)) as T
    } catch (error) {
      throw toCullError(error)
    }
  }

  return {
    appInfo: () => call(COMMANDS.appInfo),
    getSettings: () => call(COMMANDS.getSettings),
    setSettings: (patch) => call(COMMANDS.setSettings, { patch }),
    clearCache: () => call(COMMANDS.clearCache),

    modelPack: () => call(COMMANDS.modelPack),
    downloadModelPack: () => call(COMMANDS.downloadModelPack),
    cancelModelPack: () => call(COMMANDS.cancelModelPack),

    pickFolder: () => call(COMMANDS.pickFolder),
    listProjects: () => call(COMMANDS.listProjects),
    openFolder: (path, recursive) => call(COMMANDS.openFolder, { path, recursive }),
    removeProject: (projectId) => call(COMMANDS.removeProject, { projectId }),
    getProject: (projectId) => call(COMMANDS.getProject, { projectId }),
    updateProjectMeta: (projectId, patch) => call(COMMANDS.updateProjectMeta, { projectId, patch }),

    startAnalysis: (projectId, settings, fresh) =>
      call(COMMANDS.startAnalysis, fresh ? { projectId, settings, fresh: true } : { projectId, settings }),
    cancelAnalysis: (projectId) => call(COMMANDS.cancelAnalysis, { projectId }),
    recompute: (projectId, settings) => call(COMMANDS.recompute, { projectId, settings }),

    setMarks: (projectId, photoIds, patch) => call(COMMANDS.setMarks, { projectId, photoIds, patch }),
    largePreview: (projectId, photoId, full = false) => call(COMMANDS.largePreview, { projectId, photoId, full }),
    search: (projectId, query) => call(COMMANDS.search, { projectId, query }),
    statsOverview: () => call(COMMANDS.statsOverview),

    exportProject: (projectId, options) => call(COMMANDS.exportProject, { projectId, options }),
    saveBackup: (projectId) => call(COMMANDS.saveBackup, { projectId }),
    pickBackup: (projectId) => call(COMMANDS.pickBackup, { projectId }),
    restoreBackup: (projectId, path) => call(COMMANDS.restoreBackup, { projectId, path }),

    revealInFolder: (path) => call(COMMANDS.revealInFolder, { path }),
    openExternal: (url) => call(COMMANDS.openExternal, { url }),

    updateStatus: () => call(COMMANDS.updateStatus),
    checkForUpdate: () => call(COMMANDS.checkForUpdate),
    installUpdate: () => call(COMMANDS.installUpdate),

    on,
  }
}
