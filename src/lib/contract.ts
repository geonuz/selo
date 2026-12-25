export type FileKind = 'jpeg' | 'png' | 'tiff' | 'heif' | 'raw'
export type Verdict = 'keep' | 'alternate' | 'maybe' | 'reject'
export type Reason =
  | 'blurry'
  | 'motionBlur'
  | 'subjectOutOfFocus'
  | 'eyesClosed'
  | 'underexposed'
  | 'overexposed'
  | 'duplicate'
  | 'exactDuplicate'
  | 'lowAesthetic'
export type GroupKind = 'burst' | 'similar' | 'exact'
export type Sensitivity = 'strict' | 'balanced' | 'lenient'
export type Flag = 'none' | 'pick' | 'alternative' | 'review' | 'reject'
export type ColorLabel = 'none' | 'red' | 'yellow' | 'green' | 'blue' | 'purple'
export type FinalDecision = 'selected' | 'alternative' | 'toReview' | 'rejected'
export type XmpDecision = 'selected' | 'toReview' | 'rejected'
export type Vote = 'none' | 'pick' | 'veto'
export type ExportScope = 'selected' | 'selectedAndAlternative'
export type Stage = 'scanning' | 'loading' | 'analyzing' | 'grouping' | 'done'
export interface NormRect {
  x: number
  y: number
  w: number
  h: number
}

export interface ScoreBreakdown {
  focus: number
  exposure: number
  eyes: number | null
  smile?: number | null
  aesthetic: number | null
  uniqueness: number
}

export interface Assessment {
  score: number
  verdict: Verdict
  reasons: Reason[]
  groupId: number | null
  groupRank: number
  breakdown: ScoreBreakdown
}

export interface CullSettings {
  sensitivity: Sensitivity
  detectBlur: boolean
  detectMotionBlur: boolean
  detectSubjectFocus: boolean
  artisticBlur: boolean
  detectEyesClosed: boolean
  detectUnderexposed: boolean
  detectOverexposed: boolean
  groupSimilar: boolean
  keepPerGroup: number
  detectExactDuplicates: boolean
  groupWindowS: number
  similarityThreshold: number
  sceneGapS: number
}

export const DEFAULT_SETTINGS: CullSettings = {
  sensitivity: 'balanced',
  detectBlur: true,
  detectMotionBlur: true,
  detectSubjectFocus: true,
  artisticBlur: false,
  detectEyesClosed: true,
  detectUnderexposed: true,
  detectOverexposed: true,
  groupSimilar: true,
  keepPerGroup: 1,
  detectExactDuplicates: true,
  groupWindowS: 45,
  similarityThreshold: 0.9,
  sceneGapS: 900,
}

export interface UserMark {
  flag: Flag
  rating: number
  label: ColorLabel
  retouchNote: string
  voteA: Vote
  voteB: Vote
}

export interface SimilarGroup {
  id: number
  kind: GroupKind
  photoIds: string[]
}

export interface Scene {
  id: number
  startMs: number | null
  endMs: number | null
  photoIds: string[]
  label?: string | null
}

export interface Progress {
  stage: Stage
  done: number
  total: number
  current: string | null
  photosPerSecond: number
  etaMs: number | null
}

export interface FaceView {
  bbox: NormRect
  confidence: number
  rightEyeOpen: number | null
  leftEyeOpen: number | null
  eyesClosed: boolean | null
  sharpness: number | null
  smile?: number | null
}

export interface ExifSummary {
  camera: string | null
  lens: string | null
  iso: number | null
  shutter: string | null
  aperture: number | null
  focalLength: number | null
}

export interface PhotoView {
  id: string
  relPath: string
  fileName: string
  kind: FileKind
  hasRaw: boolean
  hasJpeg: boolean
  sizeBytes: number
  capturedAt: number | null
  width: number | null
  height: number | null
  exif: ExifSummary
  thumbUrl: string | null
  status: 'pending' | 'analyzed' | 'error'
  error: string | null
  assessment: Assessment | null
  faces: FaceView[]
  mark: UserMark
  decision: FinalDecision
  sceneId: number | null
}

export interface DecisionCounts {
  selected: number
  alternative: number
  toReview: number
  rejected: number
}

export interface ProjectSummary {
  id: string
  name: string
  rootPath: string
  photoCount: number
  analyzedCount?: number
  rawCount: number
  createdAt: number
  lastOpenedAt: number
  analyzedAt: number | null
  coverThumbUrl: string | null
  counts: DecisionCounts
  settings: CullSettings
  precision: Precision | null
  targetCount: number | null
  reviewerA: string
  reviewerB: string
  sceneLabels: Record<string, string>
}

export interface ProjectMetaPatch {
  targetCount?: number | null
  reviewerA?: string
  reviewerB?: string
  sceneLabels?: Record<string, string>
}

export interface ProjectData {
  project: ProjectSummary
  photos: PhotoView[]
  groups: SimilarGroup[]
  scenes: Scene[]
}

export interface AnalysisSummary {
  projectId: string
  analyzed: number
  failed: number
  durationMs: number
  counts: DecisionCounts
  reasons: Partial<Record<Reason, number>>
  groups: number
  precision: Precision
}

export interface SearchHit {
  photoId: string
  score: number
}

export type RejectionKey = Reason | 'byYou' | 'other'

export interface AiChanges {
  calls: number
  rescued: number
  dropped: number
  toReview: number
  decided: number
}

export interface MonthStats {
  month: string
  photos: number
  selected: number
}

export interface CameraStats {
  name: string
  photos: number
  selected: number
}

export interface SpeedStats {
  precision: Precision
  photos: number
  durationMs: number
}

export interface ShootStats {
  id: string
  name: string
  shotAt: number
  photos: number
  counts: DecisionCounts
  precision: Precision | null
}

export interface StatsDetail {
  counts: DecisionCounts
  rejections: Partial<Record<RejectionKey, number>>
  changes: AiChanges
  groups: { count: number; photos: number }
  months: MonthStats[]
  cameras: CameraStats[]
  speed: SpeedStats[]
  shoots: ShootStats[]
}

export interface StatsOverview {
  photos: number
  shoots: number
  since: number | null
  detail: StatsDetail | null
}

export interface XmpExportOptions {
  enabled: boolean
  rating: Record<XmpDecision, number>
  label: Record<XmpDecision, ColorLabel>
  labelLanguage?: Language
  keepUserMarks: boolean
}

export interface ZipSelectedOptions {
  enabled: boolean
  destination: string | null
  includeRaw: boolean
  includeJpeg: boolean
}

export interface ExportOptions {
  xmp: XmpExportOptions
  copySelected: {
    enabled: boolean
    destination: string | null
    includeRaw: boolean
    includeJpeg: boolean
    keepStructure: boolean
  }
  moveRejected: {
    enabled: boolean
    folderName: string
  }
  fileList: boolean
  scope?: ExportScope
  retouchCsv?: boolean
  contactSheet?: boolean
  zipSelected?: ZipSelectedOptions
}

export interface ExportReport {
  xmpWritten: number
  copied: number
  moved: number
  fileListPath: string | null
  csvPath?: string | null
  contactSheetPath?: string | null
  zipPath?: string | null
  errors: { photoId: string; message: string }[]
}

export type Language = 'ko' | 'en'
export type Theme = 'system' | 'dark' | 'light'

export interface AppInfo {
  version: string
  platform: 'windows' | 'web'
  arch: string
  accelerator: string
  modelsReady: boolean
  capabilities: {
    faces: boolean
    eyes: boolean
    embeddings: boolean
    aesthetic: boolean
    textSearch: boolean
    maximum: boolean
  }
  cpuThreads: number
  memoryBytes: number | null
  cpuCores: number
}

export type Precision = 'standard' | 'maximum'

export type ModelPackState =
  | { status: 'absent' }
  | { status: 'downloading'; receivedBytes: number; totalBytes: number; bytesPerSecond: number | null }
  | { status: 'preparing'; progress: number }
  | { status: 'ready' }
  | { status: 'failed'; code: ErrorCode | string; message: string; receivedBytes: number; totalBytes: number }

export interface ModelPack {
  sizeBytes: number
  diskBytes: number
  freeBytes: number | null
  state: ModelPackState
}

export interface AppSettings {
  theme: Theme
  language: Language
  acceleration: 'auto' | 'cpu'
  background: boolean
  precision: Precision
  cull: CullSettings
  onboarded: boolean
  cacheDir: string
  cacheSizeBytes: number
}

export interface CullApi {
  appInfo(): Promise<AppInfo>
  getSettings(): Promise<AppSettings>
  setSettings(patch: Partial<Omit<AppSettings, 'cacheDir' | 'cacheSizeBytes'>>): Promise<AppSettings>
  clearCache(): Promise<AppSettings>

  modelPack(): Promise<ModelPack>
  downloadModelPack(): Promise<void>
  cancelModelPack(): Promise<ModelPack>

  pickFolder(): Promise<string | null>
  listProjects(): Promise<ProjectSummary[]>
  openFolder(path: string, recursive: boolean): Promise<ProjectSummary>
  removeProject(projectId: string): Promise<void>
  getProject(projectId: string): Promise<ProjectData>
  updateProjectMeta(projectId: string, patch: ProjectMetaPatch): Promise<ProjectSummary>

  startAnalysis(projectId: string, settings: CullSettings, fresh?: boolean): Promise<void>
  cancelAnalysis(projectId: string): Promise<void>
  recompute(projectId: string, settings: CullSettings): Promise<ProjectData>

  setMarks(projectId: string, photoIds: string[], patch: Partial<UserMark>): Promise<PhotoView[]>
  /** At the size of a screen, or in all its pixels when `full`. */
  largePreview(projectId: string, photoId: string, full?: boolean): Promise<string>
  search(projectId: string, query: string): Promise<SearchHit[]>
  statsOverview(): Promise<StatsOverview>

  exportProject(projectId: string, options: ExportOptions): Promise<ExportReport>
  /** Asks where to save; null when the person gives up. */
  saveBackup(projectId: string): Promise<BackupInfo | null>
  pickBackup(projectId: string): Promise<BackupInfo | null>
  restoreBackup(projectId: string, path: string): Promise<void>

  revealInFolder(path: string): Promise<void>
  openExternal(url: string): Promise<void>

  updateStatus(): Promise<UpdateStatus>
  checkForUpdate(): Promise<UpdateStatus>
  installUpdate(): Promise<void>

  on<E extends keyof CullEvents>(event: E, handler: (payload: CullEvents[E]) => void): () => void
}

/** The choices of a person in a project (decisions, stars, labels, notes, votes), in a file. */
export interface BackupInfo {
  path: string
  name: string
  savedAt: number
  photos: number
  missing: number
}

export interface DecisionMove {
  id: string
  thumbUrl: string
  from: FinalDecision
  to: FinalDecision
}

/** Answered by the desktop shell (`src-tauri/src/updates.rs`), not the engine. */
export type UpdateStatus =
  | { status: 'idle' }
  | { status: 'checking' }
  | { status: 'upToDate' }
  | { status: 'available'; version: string; notes: string | null }
  | { status: 'downloading'; version: string; progress: number | null }
  /** `waiting`: until the job under way is done */
  | { status: 'restarting'; version: string; waiting: boolean }
  /** `version`: the update that failed to install, null when checking failed */
  | { status: 'failed'; code: 'offline' | 'unsupported' | 'signature' | 'internal'; message: string; version: string | null }
  | { status: 'disabled' }

export interface CullEvents {
  'analysis-progress': Progress & { projectId: string; counts?: DecisionCounts; moves?: DecisionMove[] }
  'analysis-photo': { projectId: string; photo: PhotoView }
  'analysis-done': AnalysisSummary
  'analysis-error': { projectId: string; code: string; message: string }
  'model-pack': ModelPack
  'update-status': UpdateStatus
  'photos-updated': { projectId: string; photos: PhotoView[] }
}

export type ErrorCode =
  | 'permissionDenied'
  | 'notFound'
  | 'noPhotos'
  | 'modelsMissing'
  | 'offline'
  | 'diskFull'
  | 'checksum'
  | 'checkFailed'
  | 'unsupported'
  | 'updateRequired'
  | 'cancelled'
  | 'internal'

export const COMMANDS = {
  appInfo: 'app_info',
  getSettings: 'get_settings',
  setSettings: 'set_settings',
  clearCache: 'clear_cache',
  modelPack: 'model_pack',
  downloadModelPack: 'download_model_pack',
  cancelModelPack: 'cancel_model_pack',
  pickFolder: 'pick_folder',
  listProjects: 'list_projects',
  openFolder: 'open_folder',
  removeProject: 'remove_project',
  getProject: 'get_project',
  updateProjectMeta: 'update_project_meta',
  startAnalysis: 'start_analysis',
  cancelAnalysis: 'cancel_analysis',
  recompute: 'recompute',
  setMarks: 'set_marks',
  largePreview: 'large_preview',
  search: 'search',
  statsOverview: 'stats_overview',
  exportProject: 'export_project',
  saveBackup: 'save_backup',
  pickBackup: 'pick_backup',
  restoreBackup: 'restore_backup',
  revealInFolder: 'reveal_in_folder',
  openExternal: 'open_external',
  updateStatus: 'update_status',
  checkForUpdate: 'check_for_update',
  installUpdate: 'install_update',
} as const satisfies Record<Exclude<keyof CullApi, 'on'>, string>
