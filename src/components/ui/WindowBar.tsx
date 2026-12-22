import type { ReactNode } from 'react'
import { cn } from '@/lib/cn'

export function WindowBar({ children, className }: { children?: ReactNode; className?: string }) {
  return (
    <header
      data-tauri-drag-region
      className={cn('relative z-20 flex h-[52px] shrink-0 items-center gap-2 px-3', className)}
    >
      {children}
    </header>
  )
}
