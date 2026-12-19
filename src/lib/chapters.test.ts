import { describe, expect, it } from 'vitest'
import { sortFacesForAudit } from '@/components/loupe/FaceAuditModal'
import type { FaceView, Scene } from '@/lib/contract'
import { translate, type Translate } from '@/lib/i18n'
import { photo } from '@/test/fixtures'
import { computeChapterStats, formatChapterTime, getChapterPresets, resolveReviewerNames } from './chapters'

const tKo: Translate = (key, vars) => translate('ko', key, vars)

describe('chapters and balance helpers', () => {
  it('computes chapter labels, untimed fallback, shares, and zero-pick imbalance warnings', () => {
    const scenes: Scene[] = [
      { id: 1, startMs: Date.UTC(2026, 4, 10, 11, 0), endMs: Date.UTC(2026, 4, 10, 11, 45), photoIds: ['p1', 'p2', 'p3'], label: null },
      { id: 2, startMs: Date.UTC(2026, 4, 10, 12, 30), endMs: Date.UTC(2026, 4, 10, 13, 15), photoIds: ['p4', 'p5'], label: null },
      { id: 3, startMs: Date.UTC(2026, 4, 10, 14, 0), endMs: Date.UTC(2026, 4, 10, 14, 40), photoIds: ['p6'], label: null },
      { id: 4, startMs: null, endMs: null, photoIds: ['p7'], label: null },
    ]
    const photos = {
      p1: { ...photo('p1'), mark: { ...photo('p1').mark, stage: 'final' as const } },
      p2: { ...photo('p2'), mark: { ...photo('p2').mark, stage: 'final' as const } },
      p3: { ...photo('p3'), mark: { ...photo('p3').mark, stage: 'final' as const } },
      p4: photo('p4'),
      p5: photo('p5'),
      p6: { ...photo('p6'), mark: { ...photo('p6').mark, stage: 'final' as const } },
      p7: photo('p7'),
    }
    const stats = computeChapterStats(scenes, photos, { '2': '본식 입장' }, 'wedding', 'final', (n) => `챕터 ${n}`, '날짜 미상', 'ko')
    expect(stats[0]).toMatchObject({ label: '신부대기실', isCustom: false, picked: 3, total: 3, share: 0.75, needsAttention: false })
    expect(stats[1]).toMatchObject({ label: '본식 입장', isCustom: true, picked: 0, total: 2, share: 0, needsAttention: true })
    expect(stats[2]).toMatchObject({ label: '입장 · 본식', isCustom: false, picked: 1, total: 1, share: 0.25, needsAttention: false })
    expect(stats[3]).toMatchObject({ label: '날짜 미상', isCustom: false, picked: 0, total: 1, needsAttention: false })

    // CLIP auto-summarized topic (`scene.label`) takes priority over static presets when present,
    // while switching event type still updates chapters without an auto label.
    const withAutoTopic: Scene[] = [{ ...scenes[0], startMs: null, endMs: null, label: '한옥 대문 · 야외' }]
    const autoStats = computeChapterStats(withAutoTopic, photos, {}, 'doljanchi', 'final', (n) => `챕터 ${n}`, '날짜 미상', 'ko')
    expect(autoStats[0].label).toBe('한옥 대문 · 야외')

    const dolStats = computeChapterStats([scenes[0]], photos, {}, 'doljanchi', 'final', (n) => `챕터 ${n}`, '날짜 미상', 'ko')
    expect(dolStats[0].label).toBe('스냅 · 준비')
  })

  it('provides localized event presets and formats EXIF UTC times', () => {
    expect(getChapterPresets('wedding', 'ko')).toContain('신부대기실')
    expect(getChapterPresets('doljanchi', 'ko')).toContain('돌잡이')
    expect(getChapterPresets('wedding', 'en')).toContain('Ceremony')
    expect(formatChapterTime(Date.UTC(2026, 0, 1, 11, 5), Date.UTC(2026, 0, 1, 12, 30))).toBe('11:05–12:30')
    expect(formatChapterTime(null, null)).toBeNull()
  })

  it('resolves reviewer display names with custom overrides', () => {
    expect(resolveReviewerNames({ eventType: 'wedding', reviewerA: '', reviewerB: '' }, tKo)).toEqual({ a: '신부', b: '신랑' })
    expect(resolveReviewerNames({ eventType: 'doljanchi', reviewerA: '', reviewerB: '' }, tKo)).toEqual({ a: '엄마', b: '아빠' })
    expect(resolveReviewerNames({ eventType: 'wedding', reviewerA: '민지', reviewerB: '준호' }, tKo)).toEqual({ a: '민지', b: '준호' })
  })
})

describe('group photo face audit sorting', () => {
  it('places closed-eye faces first, then soft faces, then sharp open-eye faces', () => {
    const mk = (eyesClosed: boolean | null, sharpness: number | null): FaceView => ({
      bbox: { x: 0.1, y: 0.1, w: 0.1, h: 0.1 },
      confidence: 0.95,
      rightEyeOpen: eyesClosed ? 0.1 : 0.9,
      leftEyeOpen: eyesClosed ? 0.1 : 0.9,
      eyesClosed,
      sharpness,
    })
    const faces = [mk(false, 0.9), mk(false, 0.3), mk(true, 0.8), mk(false, 0.85)]
    const sorted = sortFacesForAudit(faces)
    expect(sorted.map((s) => s.index)).toEqual([2, 1, 0, 3])
    expect(sorted[0].closed).toBe(true)
    expect(sorted[1].soft).toBe(true)
    expect(sorted[2].hasIssue).toBe(false)
  })
})
