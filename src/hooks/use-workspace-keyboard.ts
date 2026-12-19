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
  return review.visibleIds.slice(index, index + 2)
}

/** Zoom target of the loupe: the sharpest face, else the centre. */
export function zoomTarget(photoId: string | null): { x: number; y: number } {
  const photo = photoId ? useReviewStore.getState().photos[photoId] : undefined
  const face = [...(photo?.faces ?? [])].sort((a, b) => (b.sharpness ?? 0) * b.bbox.h - (a.sharpness ?? 0) * a.bbox.h)[0]
  return face ? { x: face.bbox.x + face.bbox.w / 2, y: face.bbox.y + face.bbox.h * 0.45 } : { x: 0.5, y: 0.5 }
}

/**
 * Draft-pick (1–4) in the compare view: adds the chosen photo to the draft winners
 * tray, sends the other photos of this page to the draft eliminated tray, and
 * advances to the next page without writing to the database until the user applies.
 */
export function pickCompareWinner(index: number): void {
  const ws = useWorkspaceStore.getState()
  const page = ws.compareIds.slice(ws.comparePage * COMPARE_PAGE_SIZE, ws.comparePage * COMPARE_PAGE_SIZE + COMPARE_PAGE_SIZE)
  const winner = page[index]
  if (!winner) return
  ws.pickCompareDraft(winner, page)
}

/**
 * Applies the completed compare tournament draft in one undoable batch, then closes compare.
 * - `burst`: winners -> `selected` or `alternative`; eliminated -> `rejected`
 * - `promote`: winners -> `selected` (candidates not chosen stay `alternative`)
 * - `trim`: winners stay `selected`; eliminated -> `alternative`
 */
export async function applyCompareDraft(target: 'selected' | 'alternative' = 'selected'): Promise<void> {
  const ws = useWorkspaceStore.getState()
  const winners = ws.draftWinners
  if (!winners.length) return
  const winnerSet = new Set(winners)
  const eliminated = ws.draftEliminated.filter((id) => !winnerSet.has(id))
  const changes: { ids: string[]; patch: { flag: 'pick' | 'alternative' | 'reject' } }[] = []

  if (ws.compareMode === 'promote') {
    changes.push({ ids: winners, patch: { flag: 'pick' } })
  } else if (ws.compareMode === 'trim') {
    changes.push({ ids: winners, patch: { flag: 'pick' } })
    if (eliminated.length) changes.push({ ids: eliminated, patch: { flag: 'alternative' } })
  } else {
    changes.push({ ids: winners, patch: { flag: target === 'alternative' ? 'alternative' : 'pick' } })
    if (eliminated.length) changes.push({ ids: eliminated, patch: { flag: 'reject' } })
  }

  await useReviewStore.getState().markMany(changes, winners[0])
  ws.closeOverlay()
  notify({
    title: t('compare.appliedToast', { count: winners.length }),
    tone: 'success',
    action: { label: t('marks.undo'), run: () => void useReviewStore.getState().undo() },
  })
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
      else if (action.flag === 'reject') void review.toggleDecision('rejected')
      else void review.mark({ flag: action.flag })
      break
    case 'stage':
      void review.toggleDecision(action.stage === 'final' ? 'selected' : 'alternative')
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
      // Face audit modal or full screen first; Esc again leaves the loupe.
      if (ws.faceAuditOpen) ws.setFaceAuditOpen(false)
      else if (ws.fullscreen) ws.exitFullscreen()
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
    case 'zoom':
      if (ws.mode === 'grid') {
        if (!review.focusId) break
        ws.openLoupe()
      }
      ws.setZoom(useWorkspaceStore.getState().zoom.active ? { active: false } : { active: true, ...zoomTarget(review.focusId) })
      break
    case 'undo':
      void review.undo()
      break
    case 'help':
      app.openDialog('shortcuts')
      break
    case 'winner':
      pickCompareWinner(action.index)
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
      // ⌘+ / ⌘− : bigger or smaller thumbnails (the grid has no slider).
      if ((e.metaKey || e.ctrlKey) && !e.altKey && ['=', '+', '-'].includes(e.key) && useWorkspaceStore.getState().mode === 'grid') {
        e.preventDefault()
        const prefs = usePrefsStore.getState()
        prefs.setThumbSize(prefs.thumbSize + (e.key === '-' ? -40 : 40))
        return
      }
      if (isTypingTarget(e.target) || leftToControl(e.key, e.target as KeyTarget | null)) return
      if (document.querySelector('[data-slot="base"][role="dialog"], [role="menu"]')) return
      const action = resolveShortcut(e, useWorkspaceStore.getState().mode)
      if (!action) return
      e.preventDefault()
      run(action)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])
}
