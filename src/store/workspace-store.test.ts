import { beforeEach, describe, expect, it } from 'vitest'
import { useWorkspaceStore } from './workspace-store'

describe('workspace store', () => {
  beforeEach(() => useWorkspaceStore.getState().reset())

  it('closes the compare view back to the loupe it was opened from', () => {
    const ws = useWorkspaceStore.getState()
    ws.openLoupe()
    ws.openCompare(['a', 'b'])
    expect(useWorkspaceStore.getState().mode).toBe('compare')
    useWorkspaceStore.getState().closeOverlay()
    expect(useWorkspaceStore.getState().mode).toBe('loupe')
    useWorkspaceStore.getState().closeOverlay()
    expect(useWorkspaceStore.getState().mode).toBe('grid')
  })

  it('closes the compare view opened from the grid back to the grid', () => {
    useWorkspaceStore.getState().openCompare(['a', 'b', 'c'])
    useWorkspaceStore.getState().closeOverlay()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'grid', compareIds: [] })
  })

  it('remembers the origin when another comparison opens from the compare view', () => {
    useWorkspaceStore.getState().openLoupe()
    useWorkspaceStore.getState().openCompare(['a', 'b'])
    useWorkspaceStore.getState().openCompare(['c', 'd'])
    useWorkspaceStore.getState().closeOverlay()
    expect(useWorkspaceStore.getState().mode).toBe('loupe')
  })

  it('moves the cursor of the compare view among the photos and the pages', () => {
    const ws = () => useWorkspaceStore.getState()
    ws().openCompare(['a', 'b', 'c', 'd', 'e', 'f', 'g'])
    const path = (['up', 'right', 'down', 'down', 'right', 'down', 'left', 'up', 'left'] as const).map((dir) => {
      ws().moveInCompare(dir)
      return ws().compareIds[ws().compareIndex]
    })
    expect(path).toEqual(['a', 'b', 'd', 'd', 'e', 'e', 'd', 'b', 'a'])
    ws().setComparePage(1)
    expect(ws().compareIndex).toBe(4)
    ws().setComparePage(5)
    expect(ws().compareIndex).toBe(4)
    ws().setCompareIndex(7)
    expect(ws().compareIndex).toBe(6)
  })

  it('enters full screen from the loupe, or from the grid by opening the loupe', () => {
    useWorkspaceStore.getState().toggleFullscreen()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'loupe', fullscreen: true })
    useWorkspaceStore.getState().toggleFullscreen()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'loupe', fullscreen: false })
    useWorkspaceStore.getState().toggleFullscreen()
    expect(useWorkspaceStore.getState().fullscreen).toBe(true)
  })

  it('leaves full screen first (Esc, the window’s green button), the loupe stays', () => {
    useWorkspaceStore.getState().toggleFullscreen()
    useWorkspaceStore.getState().exitFullscreen()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'loupe', fullscreen: false })
    useWorkspaceStore.getState().exitFullscreen()
    expect(useWorkspaceStore.getState().mode).toBe('loupe')
  })

  it('is full screen only in the loupe: leaving it or comparing ends it', () => {
    useWorkspaceStore.getState().toggleFullscreen()
    useWorkspaceStore.getState().openCompare(['a', 'b'])
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'compare', fullscreen: false })
    useWorkspaceStore.getState().closeOverlay()
    useWorkspaceStore.getState().toggleFullscreen()
    useWorkspaceStore.getState().closeOverlay()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'grid', fullscreen: false })
    useWorkspaceStore.getState().openCompare(['a', 'b'])
    useWorkspaceStore.getState().toggleFullscreen()
    expect(useWorkspaceStore.getState()).toMatchObject({ mode: 'compare', fullscreen: false })
  })
})
