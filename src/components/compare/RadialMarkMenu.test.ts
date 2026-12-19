import { describe, expect, it } from 'vitest'
import { CROSS_DEADZONE, resolveCrossDirection } from './RadialMarkMenu'

describe('4-way cross radial menu geometry', () => {
  it('returns null inside the centre deadzone', () => {
    expect(resolveCrossDirection(0, 0)).toBeNull()
    expect(resolveCrossDirection(10, -10)).toBeNull()
    expect(resolveCrossDirection(CROSS_DEADZONE - 1, 0)).toBeNull()
  })

  it('maps the 4 cardinal directions to selected (up), alternative (right), toReview (left), rejected (down)', () => {
    expect(resolveCrossDirection(0, -40)).toBe('selected')
    expect(resolveCrossDirection(15, -40)).toBe('selected')
    expect(resolveCrossDirection(45, 5)).toBe('alternative')
    expect(resolveCrossDirection(-45, -10)).toBe('toReview')
    expect(resolveCrossDirection(0, 40)).toBe('rejected')
    expect(resolveCrossDirection(-12, 38)).toBe('rejected')
  })
})
