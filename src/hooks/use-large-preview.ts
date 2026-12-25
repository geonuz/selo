import { useEffect, useState } from 'react'
import { api } from '@/lib/api'
import { ignoreFailure } from '@/lib/ignore-failure'

const MAX_URLS = 400
/** About 40 photos at the size of a screen, or 5 of a 33-megapixel camera: 4 bytes each. */
const MAX_DECODED_PIXELS = 180e6

const urlCache = new Map<string, Promise<string>>()
const decodedCache = new Map<string, HTMLImageElement>()
const inFlightDecodes = new Map<string, Promise<string>>()

function releaseImage(img: HTMLImageElement | undefined): void {
  if (!img) return
  img.onload = null
  img.onerror = null
  img.src = ''
}

function touchDecoded(url: string, img: HTMLImageElement): void {
  decodedCache.delete(url)
  decodedCache.set(url, img)
  let pixels = 0
  for (const kept of decodedCache.values()) pixels += kept.naturalWidth * kept.naturalHeight
  for (const [oldest, evicted] of decodedCache) {
    if (pixels <= MAX_DECODED_PIXELS || oldest === url) break
    pixels -= evicted.naturalWidth * evicted.naturalHeight
    decodedCache.delete(oldest)
    releaseImage(evicted)
  }
}

export function clearPreviewCaches(): void {
  urlCache.clear()
  inFlightDecodes.clear()
  for (const img of decodedCache.values()) releaseImage(img)
  decodedCache.clear()
}

export function isImageDecoded(url: string | null | undefined): boolean {
  if (!url) return false
  const img = decodedCache.get(url)
  if (!img) return false
  touchDecoded(url, img)
  return true
}

export function ensureImageDecoded(url: string): Promise<string> {
  if (!url) return Promise.resolve('')
  const existing = decodedCache.get(url)
  if (existing) {
    touchDecoded(url, existing)
    return Promise.resolve(url)
  }
  let pending = inFlightDecodes.get(url)
  if (pending) return pending

  pending = new Promise<string>((resolve, reject) => {
    const img = new Image()
    img.decoding = 'async'
    let settled = false
    const finish = () => {
      if (settled) return
      settled = true
      img.onload = null
      img.onerror = null
      inFlightDecodes.delete(url)
      touchDecoded(url, img)
      resolve(url)
    }
    const fail = () => {
      if (settled) return
      settled = true
      img.onload = null
      img.onerror = null
      inFlightDecodes.delete(url)
      reject(new Error(`Failed to load preview: ${url}`))
    }
    img.onload = () => {
      if (typeof img.decode === 'function') {
        img.decode().then(finish, finish)
      } else {
        finish()
      }
    }
    img.onerror = fail
    img.src = url
    if (img.complete && img.naturalWidth > 0) {
      if (typeof img.decode === 'function') {
        img.decode().then(finish, finish)
      } else {
        finish()
      }
    }
  })

  inFlightDecodes.set(url, pending)
  return pending
}

export function loadLargePreview(projectId: string, photoId: string, full = false): Promise<string> {
  const key = `${projectId}:${photoId}${full ? ':full' : ''}`
  let promise = urlCache.get(key)
  if (promise) {
    urlCache.delete(key)
    urlCache.set(key, promise)
    return promise
  }
  promise = api().largePreview(projectId, photoId, full)
  promise.catch(() => urlCache.delete(key))
  urlCache.set(key, promise)
  while (urlCache.size > MAX_URLS) {
    const oldest = urlCache.keys().next().value
    if (oldest === undefined) break
    urlCache.delete(oldest)
  }
  return promise
}

export function usePreloadLargePreviews(
  projectId: string | null,
  photoIds: (string | null | undefined)[],
  delayMs = 160,
): void {
  const key = photoIds.filter(Boolean).join('|')

  useEffect(() => {
    if (!projectId || !key) return
    const queue = key.split('|')
    let cancelled = false

    const timer = window.setTimeout(() => {
      if (cancelled) return
      let cursor = 0
      const workers = Math.min(3, queue.length)
      const pump = async () => {
        while (!cancelled && cursor < queue.length) {
          const id = queue[cursor++]
          if (!id) continue
          const url = await loadLargePreview(projectId, id).catch(ignoreFailure)
          if (cancelled || !url) continue
          await ensureImageDecoded(url).catch(ignoreFailure)
        }
      }
      for (let i = 0; i < workers; i += 1) void pump()
    }, delayMs)

    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [projectId, key, delayMs])
}

/** The screen-size copies of the photos to come, made in the background without showing them. */
export function usePreparePreviews(projectId: string | null, photoIds: readonly string[]): void {
  const key = photoIds.join('|')

  useEffect(() => {
    if (!projectId || !key) return
    let cancelled = false
    const timer = window.setTimeout(async () => {
      for (const id of key.split('|')) {
        if (cancelled) return
        await loadLargePreview(projectId, id).catch(ignoreFailure)
      }
    }, 500)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [projectId, key])
}

/** The photo in all its pixels, once ready to be shown. A quick look must not load 15 MB. */
export function useFullPreview(projectId: string | null, photoId: string | null, wanted: boolean): string | null {
  const [ready, setReady] = useState<{ id: string; url: string } | null>(null)

  useEffect(() => {
    if (!projectId || !photoId || !wanted) return
    let alive = true
    const timer = window.setTimeout(async () => {
      const url = await loadLargePreview(projectId, photoId, true).catch(ignoreFailure)
      if (!alive || !url) return
      await ensureImageDecoded(url)
        .then(() => alive && setReady({ id: photoId, url }))
        .catch(ignoreFailure)
    }, 150)
    return () => {
      alive = false
      window.clearTimeout(timer)
    }
  }, [projectId, photoId, wanted])

  return wanted && ready?.id === photoId ? ready.url : null
}

export function useLargePreview(
  projectId: string | null,
  photoId: string | null,
  preload: (string | null | undefined)[] = [],
  preloadDelayMs = 140,
): string | null {
  const cacheKey = projectId && photoId ? `${projectId}:${photoId}` : null
  const [state, setState] = useState<{ key: string | null; url: string | null }>({ key: null, url: null })

  useEffect(() => {
    if (!projectId || !photoId || !cacheKey) return
    let alive = true
    void loadLargePreview(projectId, photoId)
      .then((url) => {
        if (!alive) return
        setState({ key: cacheKey, url: url || null })
      })
      .catch(() => alive && setState({ key: cacheKey, url: null }))
    return () => {
      alive = false
    }
  }, [projectId, photoId, cacheKey])

  usePreloadLargePreviews(projectId, preload, preloadDelayMs)

  return state.key === cacheKey ? state.url : null
}
