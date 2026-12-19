import { useCallback, useEffect, useRef, useState, type MutableRefObject } from 'react'
import { pickCompareWinner } from '@/hooks/use-workspace-keyboard'
import type { FinalDecision } from '@/lib/contract'
import { isTypingTarget } from '@/lib/review/keyboard'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'
import { CROSS_DEADZONE, RadialMarkMenu, resolveCrossDirection, type CrossMenuSession } from './RadialMarkMenu'

const HOLD_DELAY_MS = 140

function digitFromEvent(e: KeyboardEvent): number | null {
  const m = /^(?:Digit|Numpad)(\d)$/.exec(e.code)
  if (m) return Number(m[1])
  return /^\d$/.test(e.key) ? Number(e.key) : null
}

function clampMenuCenter(x: number, y: number): { centerX: number; centerY: number } {
  const padX = 140
  const padY = 120
  const w = typeof window !== 'undefined' ? window.innerWidth : 1280
  const h = typeof window !== 'undefined' ? window.innerHeight : 800
  return {
    centerX: Math.min(Math.max(padX, x), Math.max(padX, w - padX)),
    centerY: Math.min(Math.max(padY, y), Math.max(padY, h - padY)),
  }
}

/**
 * Isolated controller for the 4-way cross radial menu (keyboard `1`–`4` hold or
 * pane badge press-and-hold). Keeping pointer-move state here ensures CompareView's
 * 4 high-res panes and dock thumbnails never re-render while dragging.
 */
export function CompareRadialOverlay({
  pageIds,
  startPointerRef,
}: {
  pageIds: string[]
  startPointerRef: MutableRefObject<((index: number, photoId: string, x: number, y: number) => void) | null>
}) {
  const [crossSession, setCrossSession] = useState<CrossMenuSession | null>(null)
  const sessionRef = useRef<(CrossMenuSession & { trigger: 'key' | 'pointer'; digit?: number }) | null>(null)
  const holdTimerRef = useRef<number | undefined>(undefined)
  const lastMouseRef = useRef({
    x: typeof window !== 'undefined' ? window.innerWidth / 2 : 640,
    y: typeof window !== 'undefined' ? window.innerHeight / 2 : 400,
  })
  const pageIdsRef = useRef(pageIds)
  pageIdsRef.current = pageIds

  const clearCrossSession = useCallback(() => {
    window.clearTimeout(holdTimerRef.current)
    sessionRef.current = null
    setCrossSession(null)
  }, [])

  const startCrossSession = useCallback(
    (index: number, photoId: string, originX: number, originY: number, trigger: 'key' | 'pointer', digit?: number) => {
      window.clearTimeout(holdTimerRef.current)
      const { centerX, centerY } = clampMenuCenter(originX, originY)
      const next: CrossMenuSession & { trigger: 'key' | 'pointer'; digit?: number } = {
        index,
        photoId,
        originX,
        originY,
        centerX,
        centerY,
        dx: 0,
        dy: 0,
        visible: false,
        trigger,
        digit,
      }
      sessionRef.current = next
      setCrossSession(next)
      holdTimerRef.current = window.setTimeout(() => {
        const cur = sessionRef.current
        if (!cur || cur.photoId !== photoId) return
        cur.visible = true
        setCrossSession({ ...cur })
      }, HOLD_DELAY_MS)
    },
    [],
  )

  const commitCrossSession = useCallback(() => {
    const cur = sessionRef.current
    if (!cur) return
    clearCrossSession()
    if (cur.visible) {
      const chosen = resolveCrossDirection(cur.dx, cur.dy)
      if (chosen) useWorkspaceStore.getState().setDraftDecision(cur.photoId, chosen)
    } else {
      pickCompareWinner(cur.index)
    }
  }, [clearCrossSession])

  useEffect(() => {
    startPointerRef.current = (index, photoId, x, y) => {
      lastMouseRef.current = { x, y }
      startCrossSession(index, photoId, x, y, 'pointer')
    }
    return () => {
      startPointerRef.current = null
    }
  }, [startCrossSession, startPointerRef])

  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      lastMouseRef.current = { x: e.clientX, y: e.clientY }
      const cur = sessionRef.current
      if (!cur) return
      if (!cur.visible) {
        const dragDist = Math.hypot(e.clientX - cur.originX, e.clientY - cur.originY)
        if (dragDist >= CROSS_DEADZONE) {
          window.clearTimeout(holdTimerRef.current)
          cur.visible = true
          cur.dx = e.clientX - cur.centerX
          cur.dy = e.clientY - cur.centerY
          setCrossSession({ ...cur })
        }
        return
      }
      cur.dx = e.clientX - cur.centerX
      cur.dy = e.clientY - cur.centerY
      setCrossSession({ ...cur })
    }

    const onPointerUp = () => {
      if (sessionRef.current?.trigger === 'pointer') {
        commitCrossSession()
      }
    }

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return
      if (useAppStore.getState().dialog || useWorkspaceStore.getState().compareExitPrompt) return
      if (isTypingTarget(e.target)) return
      const digit = digitFromEvent(e)
      if (digit === null || digit < 1 || digit > 4) return
      const photoId = pageIdsRef.current[digit - 1]
      if (!photoId) return
      e.preventDefault()
      const { x, y } = lastMouseRef.current
      startCrossSession(digit - 1, photoId, x, y, 'key', digit)
    }

    const onKeyUp = (e: KeyboardEvent) => {
      const cur = sessionRef.current
      if (!cur || cur.trigger !== 'key') return
      const digit = digitFromEvent(e)
      if (digit === cur.digit) {
        e.preventDefault()
        commitCrossSession()
      }
    }

    const onBlur = () => clearCrossSession()

    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', onPointerUp)
    window.addEventListener('pointercancel', onBlur)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('keyup', onKeyUp)
    window.addEventListener('blur', onBlur)
    return () => {
      window.clearTimeout(holdTimerRef.current)
      window.removeEventListener('pointermove', onPointerMove)
      window.removeEventListener('pointerup', onPointerUp)
      window.removeEventListener('pointercancel', onBlur)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('keyup', onKeyUp)
      window.removeEventListener('blur', onBlur)
    }
  }, [clearCrossSession, commitCrossSession, startCrossSession])

  if (!crossSession) return null
  const currentDecision: FinalDecision =
    useWorkspaceStore.getState().draftDecisions[crossSession.photoId] ??
    useReviewStore.getState().photos[crossSession.photoId]?.decision ??
    'toReview'

  return <RadialMarkMenu session={crossSession} currentDecision={currentDecision} />
}
