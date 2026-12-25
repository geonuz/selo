import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { clearPreviewCaches, ensureImageDecoded, isImageDecoded } from './use-large-preview'

/** A 45-megapixel photo: four of them fill the memory given to decoded photos. */
class FakeImage {
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  complete = false
  naturalWidth = 9000
  naturalHeight = 5000
  set src(url: string) {
    if (url) queueMicrotask(() => (url.includes('gone') ? this.onerror?.() : this.onload?.()))
  }
}

describe('decoded photos', () => {
  beforeEach(() => vi.stubGlobal('Image', FakeImage))
  afterEach(() => {
    clearPreviewCaches()
    vi.unstubAllGlobals()
  })

  it('forgets the photos unused for the longest once the memory is full', async () => {
    for (const url of ['a', 'b', 'c', 'd']) await ensureImageDecoded(url)
    expect(isImageDecoded('a')).toBe(true)
    await ensureImageDecoded('e')
    expect(['b', 'a', 'c', 'd', 'e'].filter(isImageDecoded)).toEqual(['a', 'c', 'd', 'e'])
  })

  it('reports a photo that does not load', async () => {
    await expect(ensureImageDecoded('gone')).rejects.toThrow('gone')
    expect(isImageDecoded('gone')).toBe(false)
  })
})
