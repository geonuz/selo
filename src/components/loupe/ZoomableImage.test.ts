import { describe, expect, it } from 'vitest'
import { computeTransform, computeWheelZoom } from './ZoomableImage'

const FIT = { active: false, x: 0.5, y: 0.5 }
const ACTUAL = (y: number) => ({ active: true, x: 0.5, y })

describe('loupe transform', () => {
  it('fits the photo above the band kept for the floating bar', () => {
    // A 3:2 photo in a 1100 × 760 loupe, 20 px padding, a 60 px band at the bottom.
    const view = computeTransform(1100, 760, 2048, 2048 / 1.5, FIT, 20, 60)
    expect(view.ty).toBeGreaterThanOrEqual(20)
    expect(view.ty + view.height).toBeLessThanOrEqual(760 - 60 - 20 + 1e-6)
    // Centred in the space above the band.
    expect(view.ty).toBeCloseTo((760 - 60 - view.height) / 2)
    // Without a band the photo uses the whole height, as in the compare panes.
    const plain = computeTransform(1100, 760, 2048, 2048 / 1.5, FIT, 20)
    expect(plain.height).toBeGreaterThan(view.height)
  })

  it('lets the bottom edge be panned above the band at 100 %', () => {
    const bottom = computeTransform(1100, 760, 2048, 2048 / 1.5, ACTUAL(1), 20, 60)
    expect(bottom.ty + bottom.height).toBeCloseTo(760 - 60)
    const top = computeTransform(1100, 760, 2048, 2048 / 1.5, ACTUAL(0), 20, 60)
    expect(top.ty).toBe(0)
  })

  it('uses the whole screen in full screen (no band, no padding)', () => {
    const view = computeTransform(1512, 982, 2048, 2048 / 1.5, FIT, 0, 0)
    expect(Math.min(view.tx, view.ty)).toBeCloseTo(0)
    expect(view.width).toBeCloseTo(1473, 0)
  })

  it('scales beyond 100% when level > 1 and zooms smoothly via mouse wheel', () => {
    const base = computeTransform(1000, 700, 2048, 2048 / 1.5, { active: true, x: 0.5, y: 0.5, level: 1 }, 14)
    const double = computeTransform(1000, 700, 2048, 2048 / 1.5, { active: true, x: 0.5, y: 0.5, level: 2 }, 14)
    expect(double.scale).toBeCloseTo(base.scale * 2)

    // Scroll up from 100% zooms in further.
    const zoomedIn = computeWheelZoom(1000, 700, 2048, 2048 / 1.5, { active: true, x: 0.5, y: 0.5, level: 1 }, -100, 500, 350, 14)
    expect(zoomedIn?.active).toBe(true)
    expect(zoomedIn?.level).toBeGreaterThan(1)

    // Scroll down from Fit stays Fit (no-op).
    const noop = computeWheelZoom(1000, 700, 2048, 2048 / 1.5, FIT, 100, 500, 350, 14)
    expect(noop).toBeNull()

    // Scroll up from Fit enters zoom smoothly; scrolling back down returns to Fit.
    const fromFit = computeWheelZoom(1000, 700, 2048, 2048 / 1.5, FIT, -100, 500, 350, 14)
    expect(fromFit?.active).toBe(true)
    const backToFit = computeWheelZoom(1000, 700, 2048, 2048 / 1.5, fromFit!, 180, 500, 350, 14)
    expect(backToFit?.active).toBe(false)
  })
})
