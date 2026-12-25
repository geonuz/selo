import { Button, Skeleton } from '@heroui/react'
import { Component, lazy, Suspense, type ReactNode } from 'react'
import { usePreparePreviews } from '@/hooks/use-large-preview'
import { useWindowFullscreen } from '@/hooks/use-window-fullscreen'
import { useWorkspaceKeyboard } from '@/hooks/use-workspace-keyboard'
import { t } from '@/lib/i18n'
import { useAnalysisStore } from '@/store/analysis-store'
import { useAppStore } from '@/store/app-store'
import { useReviewStore } from '@/store/review-store'
import { useWorkspaceStore } from '@/store/workspace-store'
import { EmptyGrid } from './EmptyGrid'
import { MarkFlash } from './MarkFlash'
import { PhotoGrid } from './PhotoGrid'
import { ReasonChips } from './ReasonChips'
import { SelectionBar } from './SelectionBar'
import { TitleBar } from './TitleBar'
import { WorkspaceSidebar } from './WorkspaceSidebar'

const Loupe = lazy(() => import('@/components/loupe/Loupe').then((m) => ({ default: m.Loupe })))
const CompareView = lazy(() => import('@/components/compare/CompareView').then((m) => ({ default: m.CompareView })))

class OverlayErrorBoundary extends Component<
  { resetKey: string; onRecover: () => void; children: ReactNode },
  { hasError: boolean; message: string }
> {
  override state = { hasError: false, message: '' }

  static getDerivedStateFromError(error: unknown) {
    return { hasError: true, message: error instanceof Error ? error.message : String(error) }
  }

  override componentDidUpdate(prev: { resetKey: string }) {
    if (prev.resetKey !== this.props.resetKey && this.state.hasError) {
      this.setState({ hasError: false, message: '' })
    }
  }

  override render() {
    if (!this.state.hasError) return this.props.children
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-3 bg-[#121212] p-8 text-center">
        <p className="text-sm font-medium text-foreground">{t('errors.generic')}</p>
        {this.state.message && <p className="max-w-md font-mono text-xs text-default-400">{this.state.message}</p>}
        <Button
          size="sm"
          radius="full"
          className="btn-brand mt-1 font-semibold"
          onPress={() => {
            this.setState({ hasError: false, message: '' })
            this.props.onRecover()
          }}
        >
          {t('loupe.backToGrid')}
        </Button>
      </div>
    )
  }
}

function GridSkeleton() {
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-3 p-5">
      {Array.from({ length: 18 }, (_, i) => (
        <Skeleton key={i} className="aspect-[4/3] rounded-xl" />
      ))}
    </div>
  )
}

function GridArea() {
  const loading = useAppStore((s) => s.loadingProject)
  const empty = useReviewStore((s) => s.visibleIds.length === 0)
  if (loading) return <GridSkeleton />
  if (empty) return <EmptyGrid />
  return <PhotoGrid />
}

const PREPARED = 40
const NONE: string[] = []

/** A shoot often sits on a NAS: the photos after the current one are fetched before they are opened. */
function PreparePreviews() {
  const projectId = useReviewStore((s) => s.projectId)
  const ids = useReviewStore((s) => s.visibleIds)
  const slot = useReviewStore((s) => s.focusSlot)
  const busy = useAnalysisStore((s) => s.running)
  const comparing = useWorkspaceStore((s) => s.mode === 'compare')
  const start = slot ? ids.indexOf(slot) : 0
  usePreparePreviews(projectId, busy || comparing || start < 0 ? NONE : ids.slice(start, start + PREPARED))
  return null
}

export function Workspace() {
  useWorkspaceKeyboard()
  useWindowFullscreen()
  const mode = useWorkspaceStore((s) => s.mode)
  const fullscreen = useWorkspaceStore((s) => s.fullscreen)
  const closeOverlay = useWorkspaceStore((s) => s.closeOverlay)

  return (
    <div className="flex h-full flex-col bg-[#121212] animate-fade-in">
      <PreparePreviews />
      {!fullscreen && <TitleBar />}
      <div className="flex min-h-0 flex-1">
        {!fullscreen && <WorkspaceSidebar />}
        <main className="flex min-h-0 min-w-0 flex-1 flex-col">
          {mode === 'grid' ? (
            <>
              <SelectionBar />
              <ReasonChips />
              <div className="relative min-h-0 flex-1">
                <GridArea />
                <MarkFlash />
              </div>
            </>
          ) : (
            <OverlayErrorBoundary resetKey={mode} onRecover={closeOverlay}>
              <Suspense fallback={<div className="flex-1 bg-[var(--loupe-bg)]" />}>
                {mode === 'loupe' ? <Loupe /> : <CompareView />}
              </Suspense>
            </OverlayErrorBoundary>
          )}
        </main>
      </div>
    </div>
  )
}
