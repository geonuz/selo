/**
 * Contract between the Pelli Instant interface and its engine.
 *
 * The engine (Rust: `crates/cull-engine`, exposed by `src-tauri` as Tauri
 * commands, and by `pelli-cull serve` over HTTP for development) implements
 * `CullApi`. JSON field names are camelCase, mirroring
 * `crates/cull-types/src/lib.rs`. Change both sides together.
 *
 * Transports (see `src/lib/api/`):
 * - Tauri:  `invoke(command, args)` + `listen(event)`;
 * - HTTP dev bridge: `POST {base}/invoke/{command}` with JSON body `args`,
 *   response JSON (`{ "error": { "code", "message" } }` with status >= 400 on
 *   failure); events as Server-Sent Events on `GET {base}/events`
 *   (`event:` = event name, `data:` = JSON payload);
 * - mock: in-memory fake engine for UI development and screenshots.
 *
 * Command names are snake_case (Rust side) — listed in `COMMANDS`.
 */

// ---------------------------------------------------------------------------
// Shared engine types (mirror cull-types)
// ---------------------------------------------------------------------------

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
/** 3-bucket decision mapping used for Lightroom/Bridge XMP sidecars (`PerDecision<T>`). */
export type XmpDecision = 'selected' | 'toReview' | 'rejected'
/** Event preset for non-professional event photo selection workflows. */
export type EventType = 'general' | 'wedding' | 'doljanchi'
/** 3-stage selection funnel: none -> shortlist (찜) -> final (최종 확정). */
export type SelectionStage = 'none' | 'shortlist' | 'final'
/** Independent reviewer vote in 2-person joint selection mode. */
export type Vote = 'none' | 'pick' | 'veto'
/** Which subset of photos to include in studio delivery exports. */
export type ExportScope = 'selected' | 'selectedAndAlternative' | 'finalOnly' | 'shortlistAndFinal'
/** `loading`: the Maximum pack's models load, before the first photo. */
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
  /** 0..100 */
  score: number
  verdict: Verdict
  reasons: Reason[]
  groupId: number | null
  /** 0 = best of its group */
  groupRank: number
  breakdown: ScoreBreakdown
}

/**
 * What the culling looks for: one switch per reason the engine gives (a
 * detection turned off never produces its reason). Per project, and the
 * app's defaults for new projects (`AppSettings.cull`). Older engines stored
 * `detectBlur` for the three kinds of blur and `detectExposure` for both
 * directions: the engine reads them into the split switches.
 */
export interface CullSettings {
  sensitivity: Sensitivity
  /** whole frame out of focus (`blurry`) */
  detectBlur: boolean
  /** camera shake or subject motion (`motionBlur`) */
  detectMotionBlur: boolean
  /** main face soft while something else is sharp (`subjectOutOfFocus`) */
  detectSubjectFocus: boolean
  /**
   * respect artistic blur (bokeh, shallow depth of field, blur on purpose):
   * blur only rejects a photo when nothing in it is sharp, clearly soft
   * photos go to review, and `subjectOutOfFocus` is not raised
   */
  artisticBlur: boolean
  detectEyesClosed: boolean
  detectUnderexposed: boolean
  detectOverexposed: boolean
  /**
   * keep only the best `keepPerGroup` frames of each burst or group of
   * similar shots, the others get `duplicate`; groups exist (and are stacked
   * in the review) either way
   */
  groupSimilar: boolean
  /** 1..5 */
  keepPerGroup: number
  /** reject copies of the same image (`exactDuplicate`) */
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
  /** 0..5 */
  rating: number
  label: ColorLabel
  /** 3-stage funnel stage (`none` | `shortlist` | `final`) */
  stage: SelectionStage
  /** per-photo retouching note for the studio/photographer */
  retouchNote: string
  /** Reviewer A independent vote in 2-person joint selection mode */
  voteA: Vote
  /** Reviewer B independent vote in 2-person joint selection mode */
  voteB: Vote
}

export interface SimilarGroup {
  id: number
  kind: GroupKind
  /** best first */
  photoIds: string[]
}

export interface Scene {
  id: number
  startMs: number | null
  endMs: number | null
  photoIds: string[]
  /**
   * Optional name of the moment ("Cérémonie", "Cocktail"…), localised in the
   * app language. UI addition: the UI falls back to "Moment {n}" when absent.
   */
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

// ---------------------------------------------------------------------------
// UI-facing views (built by cull-engine)
// ---------------------------------------------------------------------------

export interface FaceView {
  bbox: NormRect
  confidence: number
  /** null when unknown */
  rightEyeOpen: number | null
  leftEyeOpen: number | null
  /** true = both eyes closed, null = unknown */
  eyesClosed: boolean | null
  /** 0..1 */
  sharpness: number | null
  /** 0..1 smile score from MediaPipe Face Blendshapes */
  smile?: number | null
}

export interface ExifSummary {
  camera: string | null
  lens: string | null
  iso: number | null
  /** formatted: "1/250", "2\"" */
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
  /** upright source size */
  width: number | null
  height: number | null
  exif: ExifSummary
  /** URL usable in <img src> (asset protocol / http bridge), null until generated */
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
  /**
   * Precision of the last analysis, null before the first one. A project
   * analysed in 'standard' can be re-analysed in 'maximum' once the pack is
   * ready: `startAnalysis` re-measures its photos.
   */
  precision: Precision | null
  /** target photo count for retouching delivery (e.g. 50, 60, 80); null = no quota */
  targetCount: number | null
  /** optional backup/reserve picks count beyond the target quota */
  reserveCount: number
  /** event preset (`general`, `wedding`, `doljanchi`) */
  eventType: EventType
  /** custom Reviewer A display name (empty = localized preset default) */
  reviewerA: string
  /** custom Reviewer B display name (empty = localized preset default) */
  reviewerB: string
  /** custom chapter/scene labels keyed by scene id */
  sceneLabels: Record<string, string>
}

export interface ProjectMetaPatch {
  targetCount?: number | null
  reserveCount?: number
  eventType?: EventType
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
  /** precision actually used (falls back to 'standard' when the pack is not ready) */
  precision: Precision
}

export interface SearchHit {
  photoId: string
  /** cosine similarity, higher = better */
  score: number
}

// ---------------------------------------------------------------------------
// Statistics, computed by the engine on this computer and never sent
// ---------------------------------------------------------------------------

/**
 * Why a photo ended up rejected: the main reason the AI gave (its most
 * severe), `byYou` (rejected by the photographer, not by the AI) or `other`
 * (rejected by the AI on its score alone).
 */
export type RejectionKey = Reason | 'byYou' | 'other'

/** What the photographer did with the AI's verdicts. */
export interface AiChanges {
  /** photos the AI kept or rejected */
  calls: number
  /** rejected by the AI, kept by the photographer */
  rescued: number
  /** kept by the AI, rejected by the photographer */
  dropped: number
  /** photos the AI left to review */
  toReview: number
  /** of those, the ones the photographer kept or rejected */
  decided: number
}

export interface MonthStats {
  /** month of capture, "2026-07" (EXIF, read as UTC) */
  month: string
  photos: number
  selected: number
}

export interface CameraStats {
  name: string
  photos: number
  selected: number
}

/** Analyses in one precision, timed from the scan of the folder to the decisions. */
export interface SpeedStats {
  precision: Precision
  photos: number
  durationMs: number
}

export interface ShootStats {
  /** the project's id */
  id: string
  name: string
  /** capture time of its first photo (EXIF, read as UTC), else when the project was created */
  shotAt: number
  /** photos analysed */
  photos: number
  counts: DecisionCounts
  precision: Precision | null
}

export interface StatsDetail {
  /** final decisions of the photos analysed */
  counts: DecisionCounts
  rejections: Partial<Record<RejectionKey, number>>
  changes: AiChanges
  /** groups of similar shots (bursts, near-identical frames, copies) and the photos in them */
  groups: { count: number; photos: number }
  /** photos per month of capture, oldest first; photos without a date are left out */
  months: MonthStats[]
  /** the most used cameras (5 at most) */
  cameras: CameraStats[]
  /** measured speed, per precision used */
  speed: SpeedStats[]
  /** every shoot with a photo analysed, the latest first */
  shoots: ShootStats[]
}

/**
 * Statistics across every shoot of the library.
 */
export interface StatsOverview {
  /** photos analysed, in every shoot */
  photos: number
  /** shoots with at least one photo analysed */
  shoots: number
  /** date of the first of them, null without any */
  since: number | null
  detail: StatsDetail | null
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

export interface XmpExportOptions {
  enabled: boolean
  /** stars written per final decision (0..5, -1 = rejected) */
  rating: Record<XmpDecision, number>
  /** colour label written per final decision */
  label: Record<XmpDecision, ColorLabel>
  /**
   * language of the colour names written in `xmp:Label`: Lightroom Classic
   * shows a label in colour only when its name matches its Color Label Set,
   * whose names follow Lightroom's language. Absent: the app language.
   */
  labelLanguage?: Language
  /** user stars/labels/flags override the mapping when set */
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
    /** include RAW and/or JPEG twin */
    includeRaw: boolean
    includeJpeg: boolean
    /** keep sub-folder structure */
    keepStructure: boolean
  }
  moveRejected: {
    enabled: boolean
    /** sub-folder created next to each rejected photo */
    folderName: string
  }
  /** write selo-selection.txt (file names, comma separated) */
  fileList: boolean
  /** which subset to export: all selected, final only, or shortlist+final */
  scope?: ExportScope
  /** write UTF-8 BOM CSV with filenames, stage, rating and retouching notes */
  retouchCsv?: boolean
  /** write self-contained printable HTML contact sheet */
  contactSheet?: boolean
  /** package chosen photos into a ZIP archive */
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

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

export type Language = 'ko' | 'en'
export type Theme = 'system' | 'dark' | 'light'

export interface AppInfo {
  version: string
  platform: 'macos' | 'windows' | 'linux' | 'web'
  arch: string
  /**
   * "CoreML", "DirectML", "CUDA", "CPU": where the heavy model runs. "CPU" on
   * Apple Silicon (measured faster than CoreML there).
   */
  accelerator: string
  modelsReady: boolean
  capabilities: {
    faces: boolean
    eyes: boolean
    embeddings: boolean
    aesthetic: boolean
    textSearch: boolean
    /** the Maximum pack is installed and its models load */
    maximum: boolean
  }
  cpuThreads: number
  /** total memory of the computer in bytes, null when unknown */
  memoryBytes: number | null
  cpuCores: number
}

/**
 * 'standard': the models shipped with the app, free. 'maximum': the optional
 * Maximum pack (bigger models, slower, finer results), part of Plus; only
 * used with Plus and when `ModelPack.state.status === 'ready'`, otherwise
 * analyses run in 'standard'.
 */
export type Precision = 'standard' | 'maximum'

/** Download and installation of the optional Maximum pack. */
export type ModelPackState =
  | { status: 'absent' }
  /** resumable: a cancelled or interrupted download restarts where it stopped */
  | { status: 'downloading'; receivedBytes: number; totalBytes: number; bytesPerSecond: number | null }
  /** checking the files and loading the models once (CoreML compile cache…) */
  | { status: 'preparing'; progress: number }
  | { status: 'ready' }
  /** keeps the downloaded part; `downloadModelPack` resumes it */
  | { status: 'failed'; code: ErrorCode | string; message: string; receivedBytes: number; totalBytes: number }

export interface ModelPack {
  id: 'maximum'
  /** total download size in bytes */
  sizeBytes: number
  /** space used on disk once installed (models + compiled cache), bytes */
  diskBytes: number
  /** free space on the disk that receives the pack, null when unknown */
  freeBytes: number | null
  state: ModelPackState
}

export interface AppSettings {
  theme: Theme
  language: Language
  acceleration: 'auto' | 'cpu'
  /**
   * Analyse in the background: fewer threads at below-normal priority so the
   * computer stays fluid; false = every core at full priority (fastest).
   */
  background: boolean
  /** 'maximum' is kept even while the pack is missing (analyses then run in 'standard') */
  precision: Precision
  /** default criteria: every project opened for the first time starts from them */
  cull: CullSettings
  /** the welcome tour was finished once (first launch); default false */
  onboarded: boolean
  cacheDir: string
  cacheSizeBytes: number
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

export interface CullApi {
  appInfo(): Promise<AppInfo>
  getSettings(): Promise<AppSettings>
  setSettings(patch: Partial<Omit<AppSettings, 'cacheDir' | 'cacheSizeBytes'>>): Promise<AppSettings>
  clearCache(): Promise<AppSettings>

  /** state of the optional Maximum pack */
  modelPack(): Promise<ModelPack>
  /** Starts or resumes the download, returns immediately; progress via `model-pack` events. */
  downloadModelPack(): Promise<void>
  /** stops the download and keeps the part already downloaded */
  cancelModelPack(): Promise<ModelPack>
  /** deletes the pack; `precision` stays as set */
  removeModelPack(): Promise<ModelPack>

  /** native folder picker; null when cancelled */
  pickFolder(): Promise<string | null>
  listProjects(): Promise<ProjectSummary[]>
  /** scan the folder (creating the project or reusing the existing one) */
  openFolder(path: string, recursive: boolean): Promise<ProjectSummary>
  /** forget a project (deletes cached previews, never the photos) */
  removeProject(projectId: string): Promise<void>
  getProject(projectId: string): Promise<ProjectData>
  updateProjectMeta(projectId: string, patch: ProjectMetaPatch): Promise<ProjectSummary>

  /** Returns immediately; progress via events. `fresh` discards cached AI measures. */
  startAnalysis(projectId: string, settings: CullSettings, fresh?: boolean): Promise<void>
  cancelAnalysis(projectId: string): Promise<void>
  /** re-run decisions on cached measures (instant, no re-analysis) */
  recompute(projectId: string, settings: CullSettings): Promise<ProjectData>

  setMarks(projectId: string, photoIds: string[], patch: Partial<UserMark>): Promise<PhotoView[]>
  /** large preview URL, generated on demand */
  largePreview(projectId: string, photoId: string): Promise<string>
  /** local CLIP natural-language search */
  search(projectId: string, query: string): Promise<SearchHit[]>
  /** statistics across every shoot, computed locally */
  statsOverview(): Promise<StatsOverview>

  exportProject(projectId: string, options: ExportOptions): Promise<ExportReport>

  revealInFolder(path: string): Promise<void>
  openExternal(url: string): Promise<void>

  on<E extends keyof CullEvents>(event: E, handler: (payload: CullEvents[E]) => void): () => void
}

export interface DecisionMove {
  id: string
  thumbUrl: string
  from: FinalDecision
  to: FinalDecision
}

export interface CullEvents {
  'analysis-progress': Progress & { projectId: string; counts?: DecisionCounts; moves?: DecisionMove[] }
  /** a photo finished (streamed so the grid fills in live) */
  'analysis-photo': { projectId: string; photo: PhotoView }
  'analysis-done': AnalysisSummary
  'analysis-error': { projectId: string; code: string; message: string }
  /** every state change of the Maximum pack, at most ~4 per second while downloading */
  'model-pack': ModelPack
  /** photos changed outside an analysis */
  'photos-updated': { projectId: string; photos: PhotoView[] }
}

/**
 * Error codes the interface handles specifically.
 */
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

/** CullApi method → engine command name */
export const COMMANDS = {
  appInfo: 'app_info',
  getSettings: 'get_settings',
  setSettings: 'set_settings',
  clearCache: 'clear_cache',
  modelPack: 'model_pack',
  downloadModelPack: 'download_model_pack',
  cancelModelPack: 'cancel_model_pack',
  removeModelPack: 'remove_model_pack',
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
  revealInFolder: 'reveal_in_folder',
  openExternal: 'open_external',
} as const satisfies Record<Exclude<keyof CullApi, 'on'>, string>

export type CommandName = (typeof COMMANDS)[keyof typeof COMMANDS]
