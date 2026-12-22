import { describe, expect, it } from 'vitest'
import { photo } from '@/test/fixtures'
import {
  appendRetouchPreset,
  assessRetouchability,
  computeQuotaStatus,
  formatSelectionList,
  matchesExportScope,
  parseTargetCount,
  reasonRetouchability,
  stripExtension,
} from './retouch'

describe('retouch helpers', () => {
  it('reads a target count', () => {
    expect(parseTargetCount(' 50 ')).toBe(50)
    for (const none of ['', '0', '-3', 'abc']) expect(parseTargetCount(none)).toBeNull()
  })

  it('classifies unrecoverable vs retouchable reasons', () => {
    expect(reasonRetouchability('blurry')).toBe('unrecoverable')
    expect(reasonRetouchability('motionBlur')).toBe('unrecoverable')
    expect(reasonRetouchability('subjectOutOfFocus')).toBe('unrecoverable')
    expect(reasonRetouchability('eyesClosed')).toBe('unrecoverable')
    expect(reasonRetouchability('underexposed')).toBe('retouchable')
    expect(reasonRetouchability('overexposed')).toBe('retouchable')
    expect(reasonRetouchability('duplicate')).toBe('neutral')

    expect(assessRetouchability(['underexposed'])).toBe('retouchable')
    expect(assessRetouchability(['underexposed', 'eyesClosed'])).toBe('unrecoverable')
    expect(assessRetouchability(['duplicate', 'lowAesthetic'])).toBeNull()
    expect(assessRetouchability([])).toBeNull()
  })

  it('computes quota states accurately', () => {
    expect(computeQuotaStatus(30, 50)).toMatchObject({ delta: -20, state: 'under', ratio: 0.6 })
    expect(computeQuotaStatus(50, 50)).toMatchObject({ delta: 0, state: 'exact', ratio: 1 })
    expect(computeQuotaStatus(62, 50)).toMatchObject({ delta: 12, state: 'over', ratio: 1 })
  })

  it('formats selection filename lists with options', () => {
    const p1 = photo('IMG_0001')
    const p2 = photo('IMG_0002')
    const a = { ...p1, mark: { ...p1.mark, flag: 'pick' as const, rating: 5, retouchNote: '팔뚝 정리' } }
    const b = { ...p2, mark: { ...p2.mark, flag: 'pick' as const, rating: 4, retouchNote: '' } }
    expect(stripExtension('IMG_0001.CR3')).toBe('IMG_0001')
    expect(formatSelectionList([a, b], { separator: 'comma', withExtension: false, includeNotes: false })).toBe('IMG_0001, IMG_0002')
    expect(formatSelectionList([a, b], { separator: 'newline', withExtension: true, includeNotes: true })).toBe(
      'IMG_0001.CR3 — 팔뚝 정리\nIMG_0002.CR3',
    )
    const spare = photo('IMG_0003', { verdict: 'alternate' })
    expect([p1, spare].map((p) => matchesExportScope(p, 'selected'))).toEqual([true, false])
    const rejected = photo('IMG_0004', { verdict: 'reject' })
    expect([p1, spare, rejected].map((p) => matchesExportScope(p, 'selectedAndAlternative'))).toEqual([true, true, false])
  })

  it('appends retouch preset chips without duplicating', () => {
    expect(appendRetouchPreset('', '팔뚝·얼굴선 정리')).toBe('팔뚝·얼굴선 정리')
    expect(appendRetouchPreset('팔뚝·얼굴선 정리', '배경 사람 제거')).toBe('팔뚝·얼굴선 정리, 배경 사람 제거')
    expect(appendRetouchPreset('팔뚝·얼굴선 정리, 배경 사람 제거', '팔뚝·얼굴선 정리')).toBe('팔뚝·얼굴선 정리, 배경 사람 제거')
  })
})
