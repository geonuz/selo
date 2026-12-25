import { useEffect } from 'react'
import type { FinalDecision, Flag } from '@/lib/contract'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { DECISION_TO_FLAG } from '@/lib/review/decision'
import { isTypingTarget, leftToControl, resolveShortcut, type KeyTarget, type ShortcutAction } from '@/lib/review/keyboard'
import { useAppStore } from '@/store/app-store'
import { usePrefsStore } from '@/store/prefs-store'
import { useReviewStore } from '@/store/review-store'
import { COMPARE_PAGE_SIZE, comparePageOf, useWorkspaceStore } from '@/store/workspace-store'
import { notifyError } from '@/lib/notify-error'

export function compareCandidates(): string[] {
  const review = useReviewStore.getState()
  const selected = Object.keys(review.selection)
  if (selected.length >= 2) return review.visibleIds.filter((id) => review.selection[id])
  const focus = review.focusId
  if (!focus) return []
  const gid = review.photos[focus]?.assessment?.groupId
  return gid === null || gid === undefined ? [] : (review.groups[gid]?.photoIds ?? [])
}

export function zoomTarget(photoId: string | null): { x: number; y: number } {
  const photo = photoId ? useReviewStore.getState().photos[photoId] : undefined
  const face = [...(photo?.faces ?? [])].sort((a, b) => (b.sharpness ?? 0) * b.bbox.h - (a.sharpness ?? 0) * a.bbox.h)[0]
  return face ? { x: face.bbox.x + face.bbox.w / 2, y: face.bbox.y + face.bbox.h * 0.45 } : { x: 0.5, y: 0.5 }
}

/** Decides the photo under the cursor, then goes to the next one of the page: its last photo keeps the cursor. */
export function decideInCompare(decision: FinalDecision): void {
  const ws = useWorkspaceStore.getState()
  const id = ws.compareIds[ws.compareIndex]
  if (!id) return
  ws.setDraftDecision([id], decision)
  const next = ws.compareIndex + 1
  if (!ws.compareSolo && usePrefsStore.getState().autoAdvance && comparePageOf(next) === comparePageOf(ws.compareIndex)) ws.setCompareIndex(next)
}

export function decideComparePage(decision: FinalDecision): void {
  const ws = useWorkspaceStore.getState()
  const start = comparePageOf(ws.compareIndex) * COMPARE_PAGE_SIZE
  const ids = ws.compareSolo ? ws.compareIds.slice(ws.compareIndex, ws.compareIndex + 1) : ws.compareIds.slice(start, start + COMPARE_PAGE_SIZE)
  ws.setDraftDecision(ids, decision)
}

const FLAG_TO_DECISION: Partial<Record<Flag, FinalDecision>> = { pick: 'selected', alternative: 'alternative', review: 'toReview', reject: 'rejected' }

function focusedPhotoId(): string | null {
  const ws = useWorkspaceStore.getState()
  return (ws.mode === 'compare' ? ws.compareIds[ws.compareIndex] : undefined) ?? useReviewStore.getState().focusId
}

export function countCompareChanges(): number {
  const ws = useWorkspaceStore.getState()
  const photos = useReviewStore.getState().photos
  let changed = 0
  for (const [id, next] of Object.entries(ws.draftDecisions ?? {})) {
    if (photos[id] && photos[id].decision !== next) changed += 1
  }
  return changed
}

export function requestCloseCompare(): void {
  const ws = useWorkspaceStore.getState()
  if (ws.mode === 'compare' && countCompareChanges() > 0) {
    ws.setCompareExitPrompt(true)
    return
  }
  ws.closeOverlay()
}

let applyingCompare = false

export async function applyCompareDraft(): Promise<void> {
  if (applyingCompare) return
  applyingCompare = true
  try {
    const ws = useWorkspaceStore.getState()
    const review = useReviewStore.getState()
    const buckets: Record<FinalDecision, string[]> = { selected: [], alternative: [], toReview: [], rejected: [] }
    let changedCount = 0
    let firstChangedId: string | undefined

    for (const [id, next] of Object.entries(ws.draftDecisions)) {
      const photo = review.photos[id]
      if (!photo || photo.decision === next) continue
      changedCount += 1
      if (!firstChangedId) firstChangedId = id
      buckets[next].push(id)
    }

    if (changedCount === 0) {
      ws.closeOverlay()
      return
    }

    const changes = (Object.entries(buckets) as [FinalDecision, string[]][])
      .filter(([, ids]) => ids.length > 0)
      .map(([decision, ids]) => ({ ids, patch: { flag: DECISION_TO_FLAG[decision] } }))

    await review.markMany(changes, firstChangedId)
    ws.closeOverlay()
    notify({
      title: t('compare.appliedToast', { count: changedCount }),
      tone: 'success',
      action: { label: t('marks.undo'), run: () => void useReviewStore.getState().undo() },
    })
  } catch (error) {
    notifyError(error)
  } finally {
    applyingCompare = false
  }
}

const ZOOM_STEPS = [1, 1.5, 2.25, 3, 4] as const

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
      if (ws.mode === 'compare') {
        ws.moveInCompare(action.dir)
        break
      }
      review.move(action.dir)
      if (ws.mode === 'loupe') ws.resetZoom()
      break
    case 'groupMove':
      review.moveInGroup(action.delta)
      if (ws.mode === 'loupe') ws.resetZoom()
      break
    case 'flag': {
      const decision = FLAG_TO_DECISION[action.flag]
      if (!decision) void review.mark({ flag: action.flag })
      else if (ws.mode === 'compare') decideInCompare(decision)
      else void review.toggleDecision(decision)
      break
    }
    case 'flagPage': {
      const decision = FLAG_TO_DECISION[action.flag]
      if (decision) decideComparePage(decision)
      break
    }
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
      void review.mark({ rating: action.rating }, { advance: false })
      break
    case 'label':
      void review.mark({ label: action.label }, { advance: false })
      break
    case 'loupe':
      if (ws.mode === 'compare') ws.setCompareSolo(!ws.compareSolo)
      else if (review.focusId) ws.toggleLoupe()
      break
    case 'escape':
      if (ws.compareExitPrompt) ws.setCompareExitPrompt(false)
      else if (ws.faceAuditOpen) ws.setFaceAuditOpen(false)
      else if (ws.fullscreen) ws.exitFullscreen()
      else if (ws.mode === 'compare' && ws.compareSolo) ws.setCompareSolo(false)
      else if (ws.mode === 'compare') requestCloseCompare()
      else if (ws.mode !== 'grid') ws.closeOverlay()
      else if (review.selectionCount) review.clearSelection()
      else if (review.search.hits) review.clearSearch()
      break
    case 'compare': {
      const ids = compareCandidates()
      if (ids.length >= 2) ws.openCompare(ids)
      else if (review.focusId) notify({ title: t('compare.nothingSimilar'), description: t('compare.nothingSimilarHint') })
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
      ws.setZoom(useWorkspaceStore.getState().zoom.active ? { active: false } : { active: true, level: 1, ...zoomTarget(focusedPhotoId()) })
      break
    }
    case 'zoomStep':
      stepZoom(action.dir, focusedPhotoId())
      break
    case 'undo':
      if (ws.mode === 'compare') ws.undoDraftDecision()
      else void review.undo()
      break
    case 'help':
      app.openDialog('shortcuts')
      break
    case 'page':
      ws.setComparePage(comparePageOf(ws.compareIndex) + action.delta)
      break
    case 'pane':
      ws.setCompareIndex(comparePageOf(ws.compareIndex) * COMPARE_PAGE_SIZE + action.index)
      break
  }
}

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
      // WebView2 would zoom the whole page.
      if ((e.metaKey || e.ctrlKey) && !e.altKey && ['=', '+', '-'].includes(e.key)) {
        e.preventDefault()
        const ws = useWorkspaceStore.getState()
        if (ws.mode === 'grid') {
          const prefs = usePrefsStore.getState()
          prefs.setThumbSize(prefs.thumbSize + (e.key === '-' ? -40 : 40))
        } else {
          stepZoom(e.key === '-' ? -1 : 1, focusedPhotoId())
        }
        return
      }
      if (isTypingTarget(e.target) || leftToControl(e.key, e.target as KeyTarget | null)) return
      if (document.querySelector('[data-slot="base"][role="dialog"], [role="menu"]')) return
      const action = resolveShortcut(e, useWorkspaceStore.getState().mode)
      if (!action) return
      if (action.type === 'switchReviewer' && !useReviewStore.getState().jointMode) return
      e.preventDefault()
      run(action)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])
}
