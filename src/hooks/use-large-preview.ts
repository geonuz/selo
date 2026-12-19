import { useEffect, useState } from 'react'
import { api } from '@/lib/api'

/**
 * Bounded LRU caches for large previews:
 * - `urlCache`: resolved URL promises from the engine (`large_preview` IPC).
 * - `decodedCache`: decoded `HTMLImageElement` references so active + adjacent
 *   pages render instantly with zero black frames, while evicting old textures
 *   (`img.src = ''`) keeps WebView2 RAM/VRAM bounded on 12 GB machines.
 */
const MAX_URLS = 48
const MAX_DECODED = 16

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
  while (decodedCache.size > MAX_DECODED) {
    const oldest = decodedCache.keys().next().value
    if (oldest === undefined) break
    const evicted = decodedCache.get(oldest)
    decodedCache.delete(oldest)
    releaseImage(evicted)
  }
}

/** Clears cached preview URLs and releases decoded image textures (e.g. after Clear Cache or project removal). */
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

/**
 * Fetches and asynchronously decodes `url` into the bounded LRU cache.
 * Safe to call multiple times for the same URL (deduplicated).
 */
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

export function loadLargePreview(projectId: string, photoId: string): Promise<string> {
  const key = `${projectId}:${photoId}`
  let promise = urlCache.get(key)
  if (promise) {
    // Refresh LRU order.
    urlCache.delete(key)
    urlCache.set(key, promise)
    return promise
  }
  promise = api().largePreview(projectId, photoId)
  promise.catch(() => urlCache.delete(key))
  urlCache.set(key, promise)
  while (urlCache.size > MAX_URLS) {
    const oldest = urlCache.keys().next().value
    if (oldest === undefined) break
    urlCache.delete(oldest)
  }
  return promise
}

/**
 * Background preloader that waits `delayMs` after navigation settles (so rapid
 * arrow-key flipping never floods NAS/disk I/O), then warms both the engine URL
 * and the browser's decoded image cache with bounded concurrency.
 */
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
      const workers = Math.min(2, queue.length)
      const pump = async () => {
        while (!cancelled && cursor < queue.length) {
          const id = queue[cursor++]
          if (!id) continue
          try {
            const url = await loadLargePreview(projectId, id)
            if (cancelled || !url) continue
            await ensureImageDecoded(url)
          } catch {
            // Background preload failure is non-fatal.
          }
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

/** Large preview of `photoId`; neighbours are preloaded & decoded for instant navigation. */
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
