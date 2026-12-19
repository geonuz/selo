import type { ProjectSummary } from '@/lib/contract'

export const RECENT_COUNT = 5
export const RECENT_COUNT_NARROW = 4
export const SEARCH_THRESHOLD = 12

export function sortProjects(projects: readonly ProjectSummary[]): ProjectSummary[] {
  return [...projects].sort((a, b) => b.lastOpenedAt - a.lastOpenedAt || b.createdAt - a.createdAt)
}

export function foldText(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
}

export function filterProjects(projects: readonly ProjectSummary[], query: string): ProjectSummary[] {
  const words = foldText(query).split(/\s+/).filter(Boolean)
  if (!words.length) return [...projects]
  return projects.filter((p) => {
    const haystack = foldText(`${p.name} ${p.rootPath.split(/[\\/]/).pop() ?? ''}`)
    return words.every((w) => haystack.includes(w))
  })
}

export function hasMoreProjects(projects: readonly ProjectSummary[], shown = RECENT_COUNT): boolean {
  return projects.length > shown
}
