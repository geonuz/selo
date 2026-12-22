import { DEFAULT_SETTINGS, type AppInfo, type AppSettings, type Language } from '@/lib/contract'
import type { SceneKind } from '@/lib/procedural/types'
import { WEDDING_SCENES } from './shoot'

const DAY = 86_400_000

export const SCENE_LABELS: Record<Language, Record<SceneKind, string>> = {
  ko: {
    prep: '신부대기실',
    ceremony: '본식',
    groups: '원판·단체사진',
    couple: '커플 스냅',
    cocktail: '리셉션',
    dinner: '연회장',
    party: '피로연',
  },
  en: {
    prep: 'Getting ready',
    ceremony: 'Ceremony',
    groups: 'Group photos',
    couple: 'Couple session',
    cocktail: 'Cocktail hour',
    dinner: 'Dinner',
    party: 'Dance party',
  },
}

export const MOCK_APP_INFO: AppInfo = {
  version: '0.1.0',
  platform: 'windows',
  arch: 'x86_64',
  accelerator: 'CPU',
  modelsReady: true,
  capabilities: { faces: true, eyes: true, embeddings: true, aesthetic: true, textSearch: true, maximum: false },
  cpuThreads: 10,
  memoryBytes: 16 * 1024 ** 3,
  cpuCores: 10,
}

export const MOCK_SETTINGS: AppSettings = {
  theme: 'dark',
  language: 'en',
  acceleration: 'auto',
  background: false,
  precision: 'standard',
  cull: { ...DEFAULT_SETTINGS },
  onboarded: true,
  cacheDir: 'C:/Users/user/AppData/Local/app.selo.desktop/cache/previews',
  cacheSizeBytes: 1_934_000_000,
}

export interface MockProjectDef {
  id: string
  name: string
  rootPath: string
  count: number
  seed: number
  scenes: SceneKind[]
  twins: boolean
  shotDaysAgo: number
  openedDaysAgo: number
  analyzed: { daysAgo: number } | null
}

const ROOT = 'D:/Photos/2026'

interface MockProjectTemplate extends Omit<MockProjectDef, 'name' | 'rootPath'> {
  name: Record<Language, string>
  date: string
}

const PROJECTS: MockProjectTemplate[] = [
  {
    id: 'prj-lea-thomas',
    name: { ko: '서연 · 민준 결혼식', en: 'Olivia & James wedding' },
    date: '2026-10-24',
    count: 1284,
    seed: 7,
    scenes: WEDDING_SCENES,
    twins: true,
    shotDaysAgo: 10,
    openedDaysAgo: 0.08,
    analyzed: { daysAgo: 1.2 },
  },
  {
    id: 'prj-ines-karim',
    name: { ko: '지우 · 도윤 결혼식', en: 'Sofia & Daniel wedding' },
    date: '2026-09-12',
    count: 2136,
    seed: 21,
    scenes: WEDDING_SCENES,
    twins: false,
    shotDaysAgo: 52,
    openedDaysAgo: 6,
    analyzed: { daysAgo: 20 },
  },
  {
    id: 'prj-manon-hugo',
    name: { ko: '하은 · 시우 커플 스냅', en: 'Mia & Lucas couple shoot' },
    date: '2026-10-05',
    count: 214,
    seed: 33,
    scenes: ['couple', 'cocktail'],
    twins: false,
    shotDaysAgo: 29,
    openedDaysAgo: 12,
    analyzed: { daysAgo: 27 },
  },
  {
    id: 'prj-bapteme-jules',
    name: { ko: '이준이 돌잔치', en: 'Leo’s first birthday' },
    date: '2026-10-19',
    count: 356,
    seed: 48,
    scenes: ['ceremony', 'groups', 'cocktail', 'dinner'],
    twins: true,
    shotDaysAgo: 15,
    openedDaysAgo: 14,
    analyzed: null,
  },
  {
    id: 'prj-emma-grossesse',
    name: { ko: '수빈 만삭 사진', en: 'Emma maternity' },
    date: '2026-09-28',
    count: 168,
    seed: 57,
    scenes: ['couple'],
    twins: false,
    shotDaysAgo: 49,
    openedDaysAgo: 19,
    analyzed: { daysAgo: 45 },
  },
  {
    id: 'prj-sarah-paul',
    name: { ko: '유진 · 현우 결혼식', en: 'Grace & Henry wedding' },
    date: '2026-09-05',
    count: 1642,
    seed: 55,
    scenes: WEDDING_SCENES,
    twins: true,
    shotDaysAgo: 72,
    openedDaysAgo: 24,
    analyzed: { daysAgo: 63 },
  },
  {
    id: 'prj-le-gall',
    name: { ko: '김씨네 가족사진', en: 'The Millers family portraits' },
    date: '2026-08-30',
    count: 236,
    seed: 64,
    scenes: ['groups', 'couple'],
    twins: false,
    shotDaysAgo: 78,
    openedDaysAgo: 31,
    analyzed: { daysAgo: 70 },
  },
  {
    id: 'prj-clara-evjf',
    name: { ko: '채원 브라이덜 샤워', en: 'Chloe’s bridal shower' },
    date: '2026-08-16',
    count: 412,
    seed: 72,
    scenes: ['cocktail', 'party'],
    twins: true,
    shotDaysAgo: 92,
    openedDaysAgo: 38,
    analyzed: { daysAgo: 88 },
  },
  {
    id: 'prj-camille-antoine',
    name: { ko: '예린 · 지호 결혼식', en: 'Amelia & Ethan wedding' },
    date: '2026-07-25',
    count: 1928,
    seed: 81,
    scenes: WEDDING_SCENES,
    twins: true,
    shotDaysAgo: 114,
    openedDaysAgo: 52,
    analyzed: { daysAgo: 108 },
  },
  {
    id: 'prj-lou-naissance',
    name: { ko: '아윤이 신생아 사진', en: 'Baby Nora newborn' },
    date: '2026-07-11',
    count: 142,
    seed: 86,
    scenes: ['prep', 'couple'],
    twins: false,
    shotDaysAgo: 128,
    openedDaysAgo: 66,
    analyzed: { daysAgo: 125 },
  },
  {
    id: 'prj-helix-corporate',
    name: { ko: '회사 창립 행사', en: 'Company anniversary' },
    date: '2026-06-24',
    count: 318,
    seed: 93,
    scenes: ['groups'],
    twins: true,
    shotDaysAgo: 145,
    openedDaysAgo: 80,
    analyzed: { daysAgo: 140 },
  },
  {
    id: 'prj-julie-mathis',
    name: { ko: '다은 · 준서 결혼식', en: 'Lily & Samuel wedding' },
    date: '2026-06-13',
    count: 1374,
    seed: 104,
    scenes: WEDDING_SCENES,
    twins: true,
    shotDaysAgo: 156,
    openedDaysAgo: 95,
    analyzed: { daysAgo: 150 },
  },
  {
    id: 'prj-alba-bapteme',
    name: { ko: '서아 돌잔치', en: 'Ava’s first birthday' },
    date: '2026-05-31',
    count: 274,
    seed: 117,
    scenes: ['ceremony', 'groups', 'dinner'],
    twins: false,
    shotDaysAgo: 169,
    openedDaysAgo: 120,
    analyzed: { daysAgo: 165 },
  },
]

export function mockProjects(language: Language): MockProjectDef[] {
  return PROJECTS.map(({ name, date, ...project }) => ({ ...project, name: name[language], rootPath: `${ROOT}/${date} ${name[language]}` }))
}

export const NEW_FOLDER = {
  name: '2026-11-01 Hannah & Adam wedding',
  rootPath: `${ROOT}/2026-11-01 Hannah & Adam wedding`,
  count: 1186,
  seed: 91,
}

export function daysAgo(days: number, now = Date.now()): number {
  return Math.round(now - days * DAY)
}

export function shootDay(days: number, now = Date.now()): number {
  const d = new Date(now - days * DAY)
  return Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate())
}

export const MOCK_UPDATE_VERSION = '0.2.0'
export const MOCK_UPDATE_NOTES = `- **Better models** for Maximum precision.
- Faster grid on events of 5,000 photos.

<details><summary>한국어</summary>

- 최고 정밀도에 **더 나은 모델**을 씁니다.
- 5,000장 규모 행사에서 목록이 더 빨라졌습니다.

</details>`
