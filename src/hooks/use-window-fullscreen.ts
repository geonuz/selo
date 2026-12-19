import { useEffect } from 'react'
import { currentTransport } from '@/lib/api'
import { useWorkspaceStore } from '@/store/workspace-store'
import { ignoreFailure } from '@/lib/ignore-failure'

interface FullscreenTarget {
  isFullscreen: () => Promise<boolean>
  setFullscreen: (on: boolean) => Promise<void>
  onChange: (run: () => void) => Promise<() => void>
}

async function fullscreenTarget(): Promise<FullscreenTarget> {
  if (currentTransport() === 'tauri') {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    const win = getCurrentWindow()
    return {
      isFullscreen: () => win.isFullscreen(),
      setFullscreen: (on) => win.setFullscreen(on),
      onChange: (run) => win.onResized(() => run()),
    }
  }
  return {
    isFullscreen: async () => document.fullscreenElement !== null,
    setFullscreen: async (on) => {
      if (on && !document.fullscreenElement) await document.documentElement.requestFullscreen()
      else if (!on && document.fullscreenElement) await document.exitFullscreen()
    },
    onChange: async (run) => {
      document.addEventListener('fullscreenchange', run)
      return () => document.removeEventListener('fullscreenchange', run)
    },
  }
}

export function useWindowFullscreen(): void {
  const on = useWorkspaceStore((s) => s.fullscreen)

  useEffect(() => {
    if (!on) return
    let cancelled = false
    let entered = false
    let unlisten: (() => void) | null = null
    const ready = (async () => {
      try {
        const target = await fullscreenTarget()
        const wasFullscreen = await target.isFullscreen()
        if (cancelled) return target
        let seen = wasFullscreen
        unlisten = await target.onChange(() => {
          void target.isFullscreen().then((now) => {
            if (now) seen = true
            else if (seen) useWorkspaceStore.getState().exitFullscreen()
          })
        })
        if (!wasFullscreen && !cancelled) {
          entered = true
          await target.setFullscreen(true)
        }
        return target
      } catch {
        return null
      }
    })()
    return () => {
      cancelled = true
      void ready.then((target) => {
        unlisten?.()
        if (target && entered) void target.setFullscreen(false).catch(ignoreFailure)
      })
    }
  }, [on])
}
