import { describe, expect, it } from 'vitest'
import { data, photo } from '@/test/fixtures'
import { applyMarkPatch, EMPTY_MARK, finalDecision } from './decision'
import { burstFrames, computeGroupRows, computeAllCounts, computeVisible, DEFAULT_FILTERS, framePosition, groupOrder, isBest, sameIds, stackCover, type ViewFilters } from './view'

const burst = { id: 1, kind: 'burst' as const, photoIds: ['p3', 'p2', 'p4'] }

function fixture() {
  return data(
    [
      photo('p1', { verdict: 'keep', score: 80 }),
      photo('p2', { verdict: 'reject', reasons: ['duplicate'], score: 70, groupId: 1 }),
      photo('p3', { verdict: 'keep', score: 90, groupId: 1 }),
      photo('p4', { verdict: 'reject', reasons: ['duplicate', 'eyesClosed'], score: 40, groupId: 1 }),
      photo('p5', { verdict: 'maybe', reasons: ['lowAesthetic'], score: 55 }),
      photo('p6', { verdict: 'reject', reasons: ['blurry'], score: 20 }),
      photo('p7', { pending: true }),
    ],
    [burst],
  )
}

const someFound = { p1: 0.3, p2: 0.3, p3: 0.3 }

const filters = (patch: Partial<ViewFilters> = {}): ViewFilters => ({ ...DEFAULT_FILTERS, ...patch })

describe('final decision', () => {
  it('lets the photographer flag win over the AI verdict', () => {
    expect(finalDecision('reject', { ...EMPTY_MARK, flag: 'pick' })).toBe('selected')
    expect(finalDecision('keep', { ...EMPTY_MARK, flag: 'reject' })).toBe('rejected')
    expect(finalDecision('maybe', { ...EMPTY_MARK, rating: 3, label: 'red' })).toBe('toReview')
    expect(finalDecision(null, EMPTY_MARK)).toBe('toReview')
  })

  it('recomputes the decision when a mark is applied', () => {
    const p = applyMarkPatch(photo('p1', { verdict: 'reject' }), { flag: 'pick' })
    expect(p.decision).toBe('selected')
    expect(applyMarkPatch(p, { flag: 'none' }).decision).toBe('rejected')
  })
})

describe('visible photos', () => {
  it('stacks a group behind its best visible member, at the place of its first frame', () => {
    expect(computeVisible(fixture(), filters(), null)).toEqual(['p1', 'p3', 'p5', 'p6', 'p7'])
  })

  it('expands a group in the order of the sort: capture order by date, best first by score', () => {
    expect(computeVisible(fixture(), filters({ expanded: { 1: true } }), null)).toEqual(['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'p7'])
    expect(computeVisible(fixture(), filters({ sort: 'score', expanded: { 1: true } }), null)).toEqual(['p3', 'p2', 'p4', 'p1', 'p5', 'p6', 'p7'])
  })

  it('shows every frame when stacking is off', () => {
    expect(computeVisible(fixture(), filters({ stackGroups: false }), null)).toEqual(['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'p7'])
  })

  it('filters by decision tab, unstacks decision tabs 1:1, and keeps pending photos out of decided tabs', () => {
    expect(computeVisible(fixture(), filters({ tab: 'selected' }), null)).toEqual(['p1', 'p3'])
    expect(computeVisible(fixture(), filters({ tab: 'rejected' }), null)).toEqual(['p2', 'p4', 'p6'])
    expect(computeVisible(fixture(), filters({ tab: 'toReview' }), null)).toEqual(['p5'])
  })

  it('shows the whole burst when a group is expanded in the all tab, while decision tabs stay exact', () => {
    expect(computeVisible(fixture(), filters({ tab: 'all', expanded: { 1: true } }), someFound)).toEqual(['p1', 'p2', 'p3'])
    expect(computeVisible(fixture(), filters({ tab: 'selected', expanded: { 1: true } }), null)).toEqual(['p1', 'p3'])
    expect(computeVisible(fixture(), filters({ tab: 'rejected', expanded: { 1: true } }), null)).toEqual(['p2', 'p4', 'p6'])
    expect(computeVisible(fixture(), filters({ tab: 'toReview', expanded: { 1: true } }), null)).toEqual(['p5'])
  })

  it('filters by reason (duplicates include exact duplicates)', () => {
    expect(computeVisible(fixture(), filters({ reason: 'eyesClosed', stackGroups: false }), null)).toEqual(['p4'])
    expect(computeVisible(fixture(), filters({ reason: 'duplicate', stackGroups: false }), null)).toEqual(['p2', 'p4'])
  })

  it('restricts to search hits ordered by relevance', () => {
    const hits = { p6: 0.31, p1: 0.22, p5: 0.27 }
    expect(computeVisible(fixture(), filters({ sort: 'relevance' }), hits)).toEqual(['p6', 'p5', 'p1'])
  })

  it('sorts by score, pending photos last', () => {
    expect(computeVisible(fixture(), filters({ sort: 'score', stackGroups: false }), null)).toEqual(['p3', 'p1', 'p2', 'p5', 'p4', 'p6', 'p7'])
  })

  it('builds the duplicates rows and counts groups in the tab', () => {
    const rows = computeGroupRows(fixture(), filters({ tab: 'duplicates' }), null)
    expect(rows).toHaveLength(1)
    expect(rows[0].ids).toEqual(['p2', 'p3', 'p4'])
    expect(computeVisible(fixture(), filters({ tab: 'duplicates' }), null)).toEqual(['p2', 'p3', 'p4'])
    expect(computeGroupRows(fixture(), filters({ tab: 'duplicates', sort: 'score' }), null)[0].ids).toEqual(['p3', 'p2', 'p4'])
  })

  it('covers a stack with the photographer’s kept photo, else the best selected one, else the best', () => {
    const burst3 = [{ id: 1, kind: 'burst' as const, photoIds: ['p1', 'p2', 'p3'] }]
    const frames = [
      photo('p1', { verdict: 'reject', reasons: ['eyesClosed'], score: 90, groupId: 1 }),
      photo('p2', { verdict: 'keep', score: 70, groupId: 1 }),
      photo('p3', { verdict: 'reject', reasons: ['duplicate'], score: 60, groupId: 1 }),
    ]
    expect(computeVisible(data(frames, burst3), filters(), null)).toEqual(['p2'])
    const kept = data([frames[0], frames[1], applyMarkPatch(frames[2], { flag: 'pick' })], burst3)
    expect(computeVisible(kept, filters(), null)).toEqual(['p3'])
    expect(computeVisible(kept, filters({ tab: 'rejected' }), null)).toEqual(['p1'])
    const none = data([photo('p1', { verdict: 'reject', score: 90, groupId: 1 }), photo('p2', { verdict: 'maybe', score: 70, groupId: 1 })], [{ id: 1, kind: 'burst', photoIds: ['p1', 'p2'] }])
    expect(stackCover(none.groups[1], none.photos, () => true)).toBe('p1')
  })

  it('orders a burst like the grid, the best staying the best', () => {
    const named = (id: string, fileName: string, score: number) => ({ ...photo(id, { score, groupId: 1 }), fileName })
    const d = data([named('p1', 'IMG_0200.CR3', 40), named('p2', 'IMG_0300.CR3', 90), named('p3', 'IMG_0100.CR3', 60)], [{ id: 1, kind: 'burst', photoIds: ['p2', 'p3', 'p1'] }])
    const group = d.groups[1]
    expect(groupOrder(group, 'date', d)).toEqual(['p1', 'p2', 'p3'])
    expect(groupOrder(group, 'score', d)).toEqual(['p2', 'p3', 'p1'])
    expect(groupOrder(group, 'relevance', d)).toEqual(['p2', 'p3', 'p1'])
    expect(groupOrder(group, 'name', d)).toEqual(['p3', 'p1', 'p2'])
    expect(framePosition(group, 'p2', 'date', null, d)).toBe(1)
    expect(framePosition(group, 'p2', 'relevance', null, d)).toBe(1)
    expect(isBest(group, 'p2')).toBe(true)
    expect(isBest(group, 'p1')).toBe(false)
  })

  it('walks every frame of a burst within the scope, whatever its decision', () => {
    expect(burstFrames(fixture().groups[1], fixture(), filters({ tab: 'selected' }), null)).toEqual(['p2', 'p3', 'p4'])
    expect(burstFrames(fixture().groups[1], fixture(), filters(), someFound)).toEqual(['p2', 'p3'])
    expect(burstFrames(fixture().groups[1], fixture(), filters({ sort: 'score' }), null)).toEqual(['p3', 'p2', 'p4'])
  })

  it('counts tabs within the sidebar scope', () => {
    expect(computeAllCounts(fixture(), filters(), null).tabCounts).toEqual({ selected: 2, alternative: 0, toReview: 1, rejected: 3, all: 7, duplicates: 1 })
    expect(computeAllCounts(fixture(), filters({ reason: 'duplicate' }), null).tabCounts).toEqual({ selected: 0, alternative: 0, toReview: 0, rejected: 2, all: 2, duplicates: 1 })
  })

  it('counts reasons once per photo', () => {
    const both = photo('p8', { verdict: 'reject', reasons: ['duplicate', 'exactDuplicate'] })
    const photos = data([...Object.values(fixture().photos), both], [burst])
    expect(computeAllCounts(photos, filters({ tab: 'rejected' }), null).tabReasonCounts).toEqual({ duplicate: 3, eyesClosed: 1, blurry: 1 })
  })

  it('shows as many photos as each consensus filter announces, a veto winning over a pick', () => {
    const voted = data([
      applyMarkPatch(photo('p1'), { voteA: 'pick', voteB: 'pick' }),
      applyMarkPatch(photo('p2'), { voteA: 'pick' }),
      applyMarkPatch(photo('p3'), { voteA: 'pick', voteB: 'veto' }),
      photo('p4'),
    ])
    const { consensusCounts } = computeAllCounts(voted, filters(), null)
    expect(consensusCounts).toMatchObject({ bothPick: 1, onePick: 1, vetoed: 1 })
    expect(computeVisible(voted, filters({ consensus: 'bothPick' }), null)).toEqual(['p1'])
    expect(computeVisible(voted, filters({ consensus: 'onePick' }), null)).toEqual(['p2'])
    expect(computeVisible(voted, filters({ consensus: 'vetoed' }), null)).toEqual(['p3'])
  })

  it('compares id lists by content', () => {
    expect(sameIds(['a', 'b'], ['a', 'b'])).toBe(true)
    expect(sameIds(['a', 'b'], ['b', 'a'])).toBe(false)
  })
})
