import { useEffect } from 'react'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { isTypingTarget, leftToControl, resolveShortcut, type KeyTarget, type ShortcutAction } from '@/lib/review/keyboard'
import { useAppStore } from '@/store/app-store'
import { usePrefsStore } from '@/store/prefs-store'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, useWorkspaceStore } from '@/store/workspace-store'

/** Ids compared with C: the multi-selection, else the focused group, else focus + next. */
export function compareCandidates(): string[] {
  const review = useReviewStore.getState()
  const selected = Object.keys(review.selection)
  if (selected.length >= 2) return review.visibleIds.filter((id) => review.selection[id])
  const focus = review.focusId
  if (!focus) return []
  const gid = review.photos[focus]?.assessment?.groupId
  if (gid !== null && gid !== undefined && review.groups[gid]) return review.groups[gid].photoIds
  const index = review.visibleIds.indexOf(focus)
  if (index === -1) return []
  if (index === review.visibleIds.length - 1 && index > 0) return review.visibleIds.slice(index - 1, index + 1)
  return review.visibleIds.slice(index, index + 2)
}

/** Zoom target of the loupe: the sharpest face, else the centre. */
export function zoomTarget(photoId: string | null): { x: number; y: number } {
  const photo = photoId ? useReviewStore.getState().photos[photoId] : undefined
  const face = [...(photo?.faces ?? [])].sort((a, b) => (b.sharpness ?? 0) * b.bbox.h - (a.sharpness ?? 0) * a.bbox.h)[0]
  return face ? { x: face.bbox.x + face.bbox.w / 2, y: face.bbox.y + face.bbox.h * 0.45 } : { x: 0.5, y: 0.5 }
}

/**
 * Keyboard 1–4 in the compare view: rotates the photo at `index` on the current page
 * through 제외 -> 보류 -> 후보 -> 선택 without writing to the database until applied.
 */
export function pickCompareWinner(index: number): void {
  const ws = useWorkspaceStore.getState()
  const review = useReviewStore.getState()
  const page = ws.compareIds.slice(ws.comparePage * COMPARE_PAGE_SIZE, ws.comparePage * COMPARE_PAGE_SIZE + COMPARE_PAGE_SIZE)
  const photoId = page[index]
  if (!photoId) return
  const photo = review.photos[photoId]
  if (!photo) return
  const current = ws.draftDecisions[photoId] ?? photo.decision
  ws.cycleDraftDecision(photoId, current)
}

/** Counts how many photos in the compare draft differ from their saved decision. */
export function countCompareChanges(): number {
  const ws = useWorkspaceStore.getState()
  const photos = useReviewStore.getState().photos
  let changed = 0
  for (const [id, next] of Object.entries(ws.draftDecisions ?? {})) {
    if (photos[id] && photos[id].decision !== next) changed += 1
  }
  return changed
}

/**
 * Safely exits the compare overlay: if unapplied draft edits exist, opens the
 * confirmation modal instead of silently discarding the user's work.
 */
export function requestCloseCompare(): void {
  const ws = useWorkspaceStore.getState()
  if (ws.mode === 'compare' && countCompareChanges() > 0) {
    ws.setCompareExitPrompt(true)
    return
  }
  ws.closeOverlay()
}

let applyingCompare = false

/**
 * Applies all modified per-photo 4-tier decisions in one undoable batch, then closes compare.
 */
export async function applyCompareDraft(): Promise<void> {
  if (applyingCompare) return
  applyingCompare = true
  try {
    const ws = useWorkspaceStore.getState()
    const review = useReviewStore.getState()
    const buckets: Record<'pick' | 'alternative' | 'review' | 'reject', string[]> = {
      pick: [],
      alternative: [],
      review: [],
      reject: [],
    }
    let changedCount = 0
    let firstChangedId: string | undefined

    for (const [id, next] of Object.entries(ws.draftDecisions)) {
      const photo = review.photos[id]
      if (!photo || photo.decision === next) continue
      changedCount += 1
      if (!firstChangedId) firstChangedId = id
      const flag = next === 'selected' ? 'pick' : next === 'alternative' ? 'alternative' : next === 'toReview' ? 'review' : 'reject'
      buckets[flag].push(id)
    }

    if (changedCount === 0) {
      ws.closeOverlay()
      return
    }

    const changes = (Object.entries(buckets) as [('pick' | 'alternative' | 'review' | 'reject'), string[]][])
      .filter(([, ids]) => ids.length > 0)
      .map(([flag, ids]) => ({ ids, patch: { flag } }))

    await review.markMany(changes, firstChangedId)
    ws.closeOverlay()
    notify({
      title: t('compare.appliedToast', { count: changedCount }),
      tone: 'success',
      action: { label: t('marks.undo'), run: () => void useReviewStore.getState().undo() },
    })
  } catch (error) {
    notify({ title: t('errors.generic'), description: String(error instanceof Error ? error.message : ''), tone: 'danger' })
  } finally {
    applyingCompare = false
  }
}

const ZOOM_STEPS = [1, 1.5, 2.25, 3, 4] as const

/** Steps zoom in or out smoothly via keyboard `+` / `-` in Loupe and Compare. */
export function stepZoom(dir: 1 | -1, fallbackPhotoId: string | null): void {
  const ws = useWorkspaceStore.getState()
  if (ws.mode === 'grid') return
  const z = ws.zoom
  if (dir > 0) {
    if (!z.active) {
      ws.setZoom({ active: true, level: 1, ...zoomTarget(fallbackPhotoId) })
      return
    }
    const cur = z.level ?? 1
    const next = ZOOM_STEPS.find((s) => s > cur + 0.05) ?? ZOOM_STEPS[ZOOM_STEPS.length - 1]
    ws.setZoom({ active: true, level: next })
  } else {
    if (!z.active) return
    const cur = z.level ?? 1
    const prev = [...ZOOM_STEPS].reverse().find((s) => s < cur - 0.05)
    if (prev === undefined) ws.setZoom({ active: false })
    else ws.setZoom({ active: true, level: prev })
  }
}

function run(action: ShortcutAction): void {
  const review = useReviewStore.getState()
  const ws = useWorkspaceStore.getState()
  const app = useAppStore.getState()
  switch (action.type) {
    case 'move':
      review.move(action.dir)
      if (ws.mode === 'loupe') ws.resetZoom()
      break
    case 'groupMove':
      review.moveInGroup(action.delta)
      if (ws.mode === 'loupe') ws.resetZoom()
      break
    case 'flag':
      if (action.flag === 'pick') void review.toggleDecision('selected')
      else if (action.flag === 'alternative') void review.toggleDecision('alternative')
      else if (action.flag === 'review') void review.toggleDecision('toReview')
      else if (action.flag === 'reject') void review.toggleDecision('rejected')
      else void review.mark({ flag: action.flag })
      break
    case 'vote':
      if (review.jointMode) void review.vote(action.vote)
      break
    case 'switchReviewer':
      if (review.jointMode) review.setActiveReviewer(review.activeReviewer === 'a' ? 'b' : 'a')
      break
    case 'choose':
      void review.choose()
      break
    case 'fullscreen':
      if (ws.mode === 'grid' && !review.focusId) break
      ws.toggleFullscreen()
      break
    case 'rating':
      void review.mark({ rating: action.rating })
      break
    case 'label':
      void review.mark({ label: action.label })
      break
    case 'loupe':
      if (review.focusId) ws.toggleLoupe()
      break
    case 'escape':
      // Face audit modal, compare exit prompt, or full screen first; Esc again leaves overlay.
      if (ws.compareExitPrompt) ws.setCompareExitPrompt(false)
      else if (ws.faceAuditOpen) ws.setFaceAuditOpen(false)
      else if (ws.fullscreen) ws.exitFullscreen()
      else if (ws.mode === 'compare') requestCloseCompare()
      else if (ws.mode !== 'grid') ws.closeOverlay()
      else if (review.selectionCount) review.clearSelection()
      else if (review.search.hits) review.clearSearch()
      break
    case 'compare': {
      const ids = compareCandidates()
      if (ids.length >= 2) ws.openCompare(ids)
      break
    }
    case 'group': {
      const gid = review.focusId ? review.photos[review.focusId]?.assessment?.groupId : null
      if (gid !== null && gid !== undefined) {
        if (!review.filters.stackGroups) review.setStackGroups(true)
        review.toggleGroup(gid)
      }
      break
    }
    case 'selectAll':
      review.selectAllVisible()
      break
    case 'search':
      ws.requestSearchFocus()
      break
    case 'export':
      app.openDialog('export')
      break
    case 'zoom': {
      if (ws.mode === 'grid') {
        if (!review.focusId) break
        ws.openLoupe()
      }
      const targetId =
        ws.mode === 'compare'
          ? (ws.compareIds[ws.comparePage * COMPARE_PAGE_SIZE] ?? review.focusId)
          : review.focusId
      ws.setZoom(useWorkspaceStore.getState().zoom.active ? { active: false } : { active: true, level: 1, ...zoomTarget(targetId) })
      break
    }
    case 'zoomStep': {
      const targetId =
        ws.mode === 'compare'
          ? (ws.compareIds[ws.comparePage * COMPARE_PAGE_SIZE] ?? review.focusId)
          : review.focusId
      stepZoom(action.dir, targetId)
      break
    }
    case 'undo':
      void review.undo()
      break
    case 'help':
      app.openDialog('shortcuts')
      break
    case 'page':
      ws.setComparePage(ws.comparePage + action.delta)
      break
  }
}

/** Global keyboard of the review workspace (Lightroom/Photo Mechanic keys). */
export function useWorkspaceKeyboard(): void {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing) return
      const app = useAppStore.getState()
      if ((e.metaKey || e.ctrlKey) && e.key === ',') {
        e.preventDefault()
        app.openDialog('settings')
        return
      }
      if (app.dialog || app.openError || app.screen !== 'workspace') return
      // ⌘+ / ⌘− : resize grid thumbnails, or zoom photo in Loupe/Compare (blocks WebView2 page zoom).
      if ((e.metaKey || e.ctrlKey) && !e.altKey && ['=', '+', '-'].includes(e.key)) {
        e.preventDefault()
        const ws = useWorkspaceStore.getState()
        if (ws.mode === 'grid') {
          const prefs = usePrefsStore.getState()
          prefs.setThumbSize(prefs.thumbSize + (e.key === '-' ? -40 : 40))
        } else {
          const review = useReviewStore.getState()
          const targetId =
            ws.mode === 'compare'
              ? (ws.compareIds[ws.comparePage * COMPARE_PAGE_SIZE] ?? review.focusId)
              : review.focusId
          stepZoom(e.key === '-' ? -1 : 1, targetId)
        }
        return
      }
      if (isTypingTarget(e.target) || leftToControl(e.key, e.target as KeyTarget | null)) return
      if (document.querySelector('[data-slot="base"][role="dialog"], [role="menu"]')) return
      const action = resolveShortcut(e, useWorkspaceStore.getState().mode)
      if (!action) return
      // Leave Tab alone for native focus navigation unless Joint Mode is active.
      if (action.type === 'switchReviewer' && !useReviewStore.getState().jointMode) return
      e.preventDefault()
      run(action)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])
}
