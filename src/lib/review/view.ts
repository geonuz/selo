import type { PhotoView, Reason, SimilarGroup } from '@/lib/contract'

export type FilterTab = 'selected' | 'alternative' | 'toReview' | 'rejected' | 'all' | 'duplicates'
export type SortKey = 'date' | 'score' | 'name' | 'relevance'
export type ConsensusFilter = 'all' | 'bothPick' | 'onePick' | 'vetoed'

export const TABS: FilterTab[] = ['selected', 'alternative', 'toReview', 'rejected', 'all', 'duplicates']

export const REASONS: Reason[] = [
  'blurry',
  'motionBlur',
  'subjectOutOfFocus',
  'eyesClosed',
  'underexposed',
  'overexposed',
  'duplicate',
  'lowAesthetic',
]

export interface ViewFilters {
  tab: FilterTab
  sort: SortKey
  reason: Reason | null
  consensus: ConsensusFilter
  stackGroups: boolean
  expanded: Readonly<Record<number, true>>
}

export interface ReviewData {
  photos: Readonly<Record<string, PhotoView>>
  dateOrder: readonly string[]
  groups: Readonly<Record<number, SimilarGroup>>
}

export type SearchHits = Readonly<Record<string, number>> | null

export const DEFAULT_FILTERS: ViewFilters = {
  tab: 'all',
  sort: 'date',
  reason: null,
  consensus: 'all',
  stackGroups: true,
  expanded: {},
}

export function groupIdOf(photo: PhotoView): number | null {
  return photo.assessment?.groupId ?? null
}

function hasReason(photo: PhotoView, reason: Reason): boolean {
  const reasons = photo.assessment?.reasons
  if (!reasons) return false
  if (reason === 'duplicate') return reasons.includes('duplicate') || reasons.includes('exactDuplicate')
  return reasons.includes(reason)
}

export function inScope(photo: PhotoView, filters: ViewFilters, hits: SearchHits): boolean {
  if (hits && hits[photo.id] === undefined) return false
  if (filters.reason !== null && !hasReason(photo, filters.reason)) return false
  return filters.consensus === 'all' || consensusOf(photo) === filters.consensus
}

/** A veto wins over the other reviewer's pick. */
function consensusOf({ mark: { voteA, voteB } }: PhotoView): Exclude<ConsensusFilter, 'all'> | null {
  if (voteA === 'veto' || voteB === 'veto') return 'vetoed'
  if (voteA === 'pick' && voteB === 'pick') return 'bothPick'
  return voteA === 'pick' || voteB === 'pick' ? 'onePick' : null
}

export interface ConsensusCounts {
  bothPick: number
  onePick: number
  vetoed: number
  votedA: number
  votedB: number
  promotableMutual: number
}

export function inTab(photo: PhotoView, tab: FilterTab): boolean {
  if (tab === 'all') return true
  if (photo.status !== 'analyzed') return false
  if (tab === 'duplicates') return groupIdOf(photo) !== null
  return photo.decision === tab
}

export function effectiveSort(sort: SortKey, hits: SearchHits): SortKey {
  return sort === 'relevance' && !hits ? 'date' : sort
}

const dateIndexes = new WeakMap<readonly string[], Map<string, number>>()

export function dateIndex(dateOrder: readonly string[]): Map<string, number> {
  let index = dateIndexes.get(dateOrder)
  if (!index) {
    index = new Map(dateOrder.map((id, i) => [id, i]))
    dateIndexes.set(dateOrder, index)
  }
  return index
}

const byName = (photos: ReviewData['photos']) => (a: string, b: string) =>
  (photos[a]?.fileName ?? '').localeCompare(photos[b]?.fileName ?? '', undefined, { numeric: true })

export function groupOrder(group: SimilarGroup, sort: SortKey, data: ReviewData): string[] {
  if (sort === 'score' || sort === 'relevance') return group.photoIds
  if (sort === 'name') return [...group.photoIds].sort(byName(data.photos))
  const index = dateIndex(data.dateOrder)
  return [...group.photoIds].sort((a, b) => (index.get(a) ?? Infinity) - (index.get(b) ?? Infinity))
}

export function isBest(group: SimilarGroup | undefined, id: string): boolean {
  return group !== undefined && group.photoIds.length > 1 && group.photoIds[0] === id
}

export function framePosition(group: SimilarGroup | undefined, id: string, sort: SortKey, hits: SearchHits, data: ReviewData): number {
  return group ? groupOrder(group, effectiveSort(sort, hits), data).indexOf(id) : -1
}

export function isStackClosed(groupId: number, filters: ViewFilters): boolean {
  return filters.tab === 'all' && filters.stackGroups && !filters.expanded[groupId]
}

export function burstFrames(group: SimilarGroup, data: ReviewData, filters: ViewFilters, hits: SearchHits): string[] {
  return groupOrder(group, effectiveSort(filters.sort, hits), data).filter((id) => {
    const p = data.photos[id]
    return p !== undefined && (p.status === 'analyzed' || filters.tab === 'all') && inScope(p, filters, hits)
  })
}

export function stackCover(group: SimilarGroup, photos: ReviewData['photos'], passes: (id: string) => boolean): string | undefined {
  const members = group.photoIds.filter(passes)
  return (
    members.find((id) => photos[id]?.mark.flag === 'pick') ??
    members.find((id) => photos[id]?.decision === 'selected') ??
    members.find((id) => photos[id]?.decision === 'alternative') ??
    members[0]
  )
}

export function sortIds(data: ReviewData, sort: SortKey, hits: SearchHits, subset?: readonly string[]): string[] {
  const ids = [...(subset ?? data.dateOrder)]
  const { photos } = data
  if (sort === 'date') return ids
  if (sort === 'relevance' && hits) return ids.sort((a, b) => (hits[b] ?? 0) - (hits[a] ?? 0))
  if (sort === 'name') return ids.sort(byName(photos))
  const score = (id: string) => photos[id].assessment?.score ?? -1
  return ids.sort((a, b) => score(b) - score(a))
}

export function computeVisible(data: ReviewData, filters: ViewFilters, hits: SearchHits): string[] {
  if (filters.tab === 'duplicates') return computeGroupRows(data, filters, hits).flatMap((row) => row.ids)

  const passes = (id: string) => {
    const p = data.photos[id]
    return p !== undefined && inTab(p, filters.tab) && inScope(p, filters, hits)
  }

  const matching: string[] = []
  for (const id of data.dateOrder) {
    if (passes(id)) matching.push(id)
  }
  const sorted = sortIds(data, effectiveSort(filters.sort, hits), hits, matching)

  const shouldStack = filters.tab === 'all' && filters.stackGroups
  if (!shouldStack) return sorted

  const out: string[] = []
  const emitted = new Set<number>()
  for (const id of sorted) {
    const gid = groupIdOf(data.photos[id])
    const group = gid === null ? undefined : data.groups[gid]
    if (!group) {
      out.push(id)
      continue
    }
    if (emitted.has(group.id)) continue
    emitted.add(group.id)
    if (filters.expanded[group.id]) out.push(...burstFrames(group, data, filters, hits))
    else out.push(stackCover(group, data.photos, passes) ?? id)
  }
  return out
}

export interface GroupRow {
  group: SimilarGroup
  ids: string[]
}

export function computeGroupRows(data: ReviewData, filters: ViewFilters, hits: SearchHits): GroupRow[] {
  const rows: GroupRow[] = []
  const seen = new Set<number>()
  for (const id of data.dateOrder) {
    const p = data.photos[id]
    if (!p) continue
    const gid = groupIdOf(p)
    if (gid === null || seen.has(gid)) continue
    seen.add(gid)
    const group = data.groups[gid]
    if (!group) continue
    const ids = groupOrder(group, effectiveSort(filters.sort, hits), data).filter((pid) => {
      const member = data.photos[pid]
      return member !== undefined && member.status === 'analyzed' && inScope(member, filters, hits)
    })
    if (ids.length > 1) rows.push({ group, ids })
  }
  return rows
}

export type TabCounts = Record<FilterTab, number>

export function computeAllCounts(
  data: ReviewData,
  filters: ViewFilters,
  hits: SearchHits,
): {
  tabCounts: TabCounts
  selectedCount: number
  consensusCounts: ConsensusCounts
  tabReasonCounts: Partial<Record<Reason, number>>
} {
  const tabCounts: TabCounts = { selected: 0, alternative: 0, toReview: 0, rejected: 0, all: 0, duplicates: 0 }
  let selectedCount = 0
  const consensusCounts: ConsensusCounts = { bothPick: 0, onePick: 0, vetoed: 0, votedA: 0, votedB: 0, promotableMutual: 0 }
  const tabReasonCounts: Partial<Record<Reason, number>> = {}
  const groupSizes = new Map<number, number>()
  const wantReasons = filters.tab === 'toReview' || filters.tab === 'rejected'

  for (const id of data.dateOrder) {
    const p = data.photos[id]
    if (!p) continue

    if (p.status === 'analyzed') {
      if (p.decision === 'selected') selectedCount += 1
      if (wantReasons && p.decision === filters.tab) {
        const reasons = p.assessment?.reasons
        if (reasons && reasons.length > 0) {
          let sawDup = false
          for (const r of reasons) {
            const key = r === 'exactDuplicate' ? 'duplicate' : r
            if (key === 'duplicate') {
              if (sawDup) continue
              sawDup = true
            }
            tabReasonCounts[key] = (tabReasonCounts[key] ?? 0) + 1
          }
        }
      }
    }

    const { voteA, voteB } = p.mark
    if (voteA !== 'none') consensusCounts.votedA += 1
    if (voteB !== 'none') consensusCounts.votedB += 1
    const consensus = consensusOf(p)
    if (consensus) consensusCounts[consensus] += 1
    if (consensus === 'bothPick' && p.mark.flag !== 'reject' && p.decision !== 'selected') consensusCounts.promotableMutual += 1

    if (!inScope(p, filters, hits)) continue
    tabCounts.all += 1
    if (p.status !== 'analyzed') continue
    tabCounts[p.decision] += 1
    const gid = groupIdOf(p)
    if (gid !== null) groupSizes.set(gid, (groupSizes.get(gid) ?? 0) + 1)
  }

  let dupGroups = 0
  for (const n of groupSizes.values()) if (n > 1) dupGroups += 1
  tabCounts.duplicates = dupGroups

  return { tabCounts, selectedCount, consensusCounts, tabReasonCounts }
}

export function sameIds(a: readonly string[], b: readonly string[]): boolean {
  if (a === b) return true
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false
  return true
}

export function captureOrder(photos: readonly PhotoView[]): string[] {
  return [...photos]
    .sort((a, b) => (a.capturedAt ?? Number.MAX_SAFE_INTEGER) - (b.capturedAt ?? Number.MAX_SAFE_INTEGER) || a.relPath.localeCompare(b.relPath))
    .map((p) => p.id)
}
