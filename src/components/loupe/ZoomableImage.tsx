import { useEffect, useRef, useState, type PointerEvent } from 'react'
import { useElementSize } from '@/hooks/use-element-size'
import { ensureImageDecoded, isImageDecoded } from '@/hooks/use-large-preview'
import type { FaceView, NormRect } from '@/lib/contract'
import { cn } from '@/lib/cn'
import { MAX_ZOOM_LEVEL, type ZoomState } from '@/store/workspace-store'

const PREVIEW_EDGE = 2048
const PADDING = 24

export interface ViewTransform {
  scale: number
  tx: number
  ty: number
  width: number
  height: number
}

/**
 * Fit / Zoom transform keeping the zoom centre in view (clamped to the image).
 * `band`: height kept free at the bottom for a floating bar. The photo fits
 * above it, and when zoomed its bottom edge can always be panned above it.
 */
export function computeTransform(cw: number, ch: number, iw: number, ih: number, zoom: ZoomState, padding = PADDING, band = 0): ViewTransform {
  const vh = Math.max(1, ch - band)
  const fit = Math.min((cw - padding * 2) / iw, (vh - padding * 2) / ih)
  // "100 %": one preview pixel per CSS pixel (at least 2.5× the fitted size).
  const actual = Math.max(1, fit * 2.5)
  const level = zoom.level ?? 1
  const scale = zoom.active ? Math.max(fit, actual * level) : Math.max(0.01, fit)
  const width = iw * scale
  const height = ih * scale
  const place = (container: number, size: number, center: number) => {
    if (!zoom.active || size <= container) return (container - size) / 2
    const t = container / 2 - center * size
    return Math.min(0, Math.max(container - size, t))
  }
  return { scale, width, height, tx: place(cw, width, zoom.x), ty: place(vh, height, zoom.y) }
}

/**
 * Pointer-anchored mouse wheel / trackpad pinch zoom step.
 * Scrolling up zooms in smoothly up to `MAX_ZOOM_LEVEL` (400% of default click zoom);
 * scrolling down snaps cleanly back to Fit once close to the fitted size.
 */
export function computeWheelZoom(
  cw: number,
  ch: number,
  iw: number,
  ih: number,
  zoom: ZoomState,
  deltaY: number,
  pointerX: number,
  pointerY: number,
  padding = PADDING,
  band = 0,
): ZoomState | null {
  if (!cw || !ch || Math.abs(deltaY) < 0.01) return null
  const vh = Math.max(1, ch - band)
  const fit = Math.min((cw - padding * 2) / iw, (vh - padding * 2) / ih)
  const actual = Math.max(1, fit * 2.5)
  const fitLevel = fit / actual
  const view = computeTransform(cw, ch, iw, ih, zoom, padding, band)
  const currentLevel = zoom.active ? Math.max(fitLevel, zoom.level ?? 1) : fitLevel

  const clampedDelta = Math.max(-180, Math.min(180, deltaY))
  const multiplier = Math.exp(-clampedDelta * 0.0022)
  const nextLevel = Math.min(MAX_ZOOM_LEVEL, currentLevel * multiplier)

  if (deltaY > 0 && nextLevel <= fitLevel * 1.04) {
    return zoom.active ? { active: false, x: 0.5, y: 0.5, level: 1 } : null
  }
  if (deltaY < 0 && zoom.active && Math.abs(nextLevel - currentLevel) < 1e-4) {
    return null
  }

  const u = Math.min(1, Math.max(0, (pointerX - view.tx) / view.width))
  const v = Math.min(1, Math.max(0, (pointerY - view.ty) / view.height))
  const nextScale = Math.max(fit, actual * nextLevel)
  const nextWidth = iw * nextScale
  const nextHeight = ih * nextScale
  const nextX = Math.min(1, Math.max(0, u - (pointerX - cw / 2) / nextWidth))
  const nextY = Math.min(1, Math.max(0, v - (pointerY - vh / 2) / nextHeight))

  return { active: true, x: nextX, y: nextY, level: nextLevel }
}

/** Preview box of a photo in CSS px (long edge = preview size), from its aspect. */
export function previewBox(width: number | null, height: number | null): { iw: number; ih: number } {
  const aspect = width && height ? width / height : 3 / 2
  return aspect >= 1 ? { iw: PREVIEW_EDGE, ih: PREVIEW_EDGE / aspect } : { iw: PREVIEW_EDGE * aspect, ih: PREVIEW_EDGE }
}

/**
 * Large preview with click-to-zoom (100 %), mouse-wheel continuous zoom (up to 400 %)
 * and drag-to-pan. Keeps `fallbackSrc` visible until the high-res image is fully
 * decoded so navigating pages never flashes a black frame.
 */
export function ZoomableImage({
  src,
  fallbackSrc,
  photoWidth,
  photoHeight,
  zoom,
  onZoom,
  dim = false,
  highlight,
  faces = [],
  padding = PADDING,
  band = 0,
  label,
}: {
  src: string | null
  fallbackSrc: string | null
  photoWidth: number | null
  photoHeight: number | null
  zoom: ZoomState
  onZoom: (zoom: Partial<ZoomState>) => void
  dim?: boolean
  highlight?: number | null
  faces?: FaceView[]
  padding?: number
  /** height kept free at the bottom (the loupe's floating bar) */
  band?: number
  label: string
}) {
  const ref = useRef<HTMLDivElement>(null)
  const { width: cw, height: ch } = useElementSize(ref)
  const drag = useRef<{ x: number; y: number; cx: number; cy: number; moved: boolean } | null>(null)
  const wheelTimer = useRef<number | undefined>(undefined)
  const [dragging, setDragging] = useState(false)
  const [wheeling, setWheeling] = useState(false)
  const [decodedSrc, setDecodedSrc] = useState<string | null>(() => (src && isImageDecoded(src) ? src : null))

  // Keep latest values for the non-passive wheel listener without re-binding on every pan/zoom frame.
  const latest = useRef({ cw, ch, iw: PREVIEW_EDGE, ih: PREVIEW_EDGE, zoom, onZoom, padding, band })
  const { iw, ih } = previewBox(photoWidth, photoHeight)
  latest.current = { cw, ch, iw, ih, zoom, onZoom, padding, band }

  useEffect(() => {
    if (!src) {
      setDecodedSrc(null)
      return
    }
    if (isImageDecoded(src)) {
      setDecodedSrc(src)
      return
    }
    let alive = true
    void ensureImageDecoded(src)
      .then((ready) => {
        if (alive) setDecodedSrc(ready)
      })
      .catch(() => {
        if (alive) setDecodedSrc(src)
      })
    return () => {
      alive = false
    }
  }, [src])

  useEffect(() => {
    const el = ref.current
    if (!el) return
    const onWheel = (e: WheelEvent) => {
      e.preventDefault()
      const s = latest.current
      const rect = el.getBoundingClientRect()
      const px = e.clientX - rect.left
      const py = e.clientY - rect.top
      const next = computeWheelZoom(s.cw, s.ch, s.iw, s.ih, s.zoom, e.deltaY, px, py, s.padding, s.band)
      if (!next) return
      setWheeling(true)
      window.clearTimeout(wheelTimer.current)
      wheelTimer.current = window.setTimeout(() => setWheeling(false), 140)
      s.onZoom(next)
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    return () => {
      el.removeEventListener('wheel', onWheel)
      window.clearTimeout(wheelTimer.current)
    }
  }, [])

  const view = cw && ch ? computeTransform(cw, ch, iw, ih, zoom, padding, band) : null
  const highResReady = Boolean(src && (isImageDecoded(src) || decodedSrc === src))
  const shown = highResReady ? src : (fallbackSrc ?? src)

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return
    drag.current = { x: e.clientX, y: e.clientY, cx: zoom.x, cy: zoom.y, moved: false }
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current
    if (!d || !view || !zoom.active) return
    const dx = e.clientX - d.x
    const dy = e.clientY - d.y
    if (!d.moved && Math.hypot(dx, dy) < 4) return
    d.moved = true
    setDragging(true)
    onZoom({ x: Math.min(1, Math.max(0, d.cx - dx / view.width)), y: Math.min(1, Math.max(0, d.cy - dy / view.height)) })
  }
  const onPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current
    drag.current = null
    setDragging(false)
    if (!d || d.moved || !view) return
    if (zoom.active) {
      onZoom({ active: false, level: 1 })
      return
    }
    const rect = e.currentTarget.getBoundingClientRect()
    const u = (e.clientX - rect.left - view.tx) / view.width
    const v = (e.clientY - rect.top - view.ty) / view.height
    if (u < 0 || u > 1 || v < 0 || v > 1) return
    onZoom({ active: true, x: u, y: v, level: 1 })
  }

  const box = (r: NormRect) =>
    view && {
      left: view.tx + r.x * view.width,
      top: view.ty + r.y * view.height,
      width: r.w * view.width,
      height: r.h * view.height,
    }
  const highlighted = highlight !== null && highlight !== undefined ? faces[highlight] : undefined
  const hbox = highlighted ? box(highlighted.bbox) : null
  const photoIdentity = fallbackSrc ?? src ?? ''
  const prevIdentityRef = useRef(photoIdentity)
  const photoSwitched = prevIdentityRef.current !== photoIdentity
  if (photoSwitched) prevIdentityRef.current = photoIdentity

  return (
    <div
      ref={ref}
      role="img"
      aria-label={label}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={() => {
        drag.current = null
        setDragging(false)
      }}
      className={cn('relative h-full w-full touch-none overflow-hidden', zoom.active ? (dragging ? 'cursor-grabbing' : 'cursor-grab') : 'cursor-zoom-in')}
    >
      {view && shown && (
        <img
          src={shown}
          alt=""
          decoding="async"
          draggable={false}
          className={cn('absolute left-0 top-0 max-w-none origin-top-left select-none', dim && 'opacity-60')}
          style={{
            width: iw,
            height: ih,
            transform: `translate3d(${view.tx}px, ${view.ty}px, 0) scale(${view.scale})`,
            transition: dragging || wheeling || photoSwitched ? 'none' : 'transform 220ms cubic-bezier(0.22, 1, 0.36, 1)',
            willChange: dragging || wheeling ? 'transform' : undefined,
          }}
        />
      )}
      {hbox && (
        <span
          aria-hidden
          className="pointer-events-none absolute rounded-md border-2 border-[#f0ca8e] shadow-[0_0_0_9999px_rgba(0,0,0,0.28)] transition-[left,top,width,height] duration-200"
          style={{ left: hbox.left - 4, top: hbox.top - 4, width: hbox.width + 8, height: hbox.height + 8 }}
        />
      )}
    </div>
  )
}
