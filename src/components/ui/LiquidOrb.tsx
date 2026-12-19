import type { ReactNode } from 'react'
import { cn } from '@/lib/cn'

interface LiquidOrbProps {
  /** Diameter of the orb in CSS pixels. */
  size: number
  /** A folder is dragged over the window: the orb swells and glows. */
  swell?: boolean
  /** Work in progress: gentle breathing pulse. */
  busy?: boolean
  /** The pointer is over the control the orb belongs to: it brightens slightly. */
  hovered?: boolean
  /** Kept for API compatibility. */
  magnetic?: boolean
  className?: string
  /** Content drawn over the orb (e.g. icon). */
  children?: ReactNode
}

/**
 * Lightweight CSS champagne-gold luminous orb.
 * Runs purely on the browser compositor (zero WebGL2 context / zero GPU
 * contention with local ONNX / DirectML inference during analysis).
 */
export function LiquidOrb({ size, swell = false, busy = false, hovered = false, className, children }: LiquidOrbProps) {
  return (
    <div
      className={cn(
        'relative flex shrink-0 items-center justify-center rounded-full transition-transform duration-300 ease-out',
        swell ? 'scale-[1.09]' : hovered ? 'scale-[1.03]' : 'scale-100',
        className,
      )}
      style={{ width: size, height: size }}
    >
      {/* Ambient outer halo */}
      <span
        aria-hidden
        className={cn(
          'pointer-events-none absolute -inset-7 rounded-full transition-opacity duration-500',
          busy ? 'animate-pulse-soft opacity-95' : swell ? 'opacity-100' : hovered ? 'opacity-80' : 'opacity-55',
        )}
        style={{
          background:
            'radial-gradient(closest-side, rgba(223, 162, 78, 0.36), rgba(223, 162, 78, 0.12) 55%, transparent 100%)',
        }}
      />

      {/* Core satin champagne-gold sphere */}
      <span
        aria-hidden
        className="pointer-events-none absolute inset-0 rounded-full border border-[#f5d7a3]/35 shadow-[inset_0_2px_18px_rgba(255,245,224,0.34),inset_0_-18px_28px_rgba(20,12,4,0.68),0_18px_46px_-12px_rgba(223,162,78,0.45)]"
        style={{
          background:
            'radial-gradient(circle at 32% 28%, rgba(255, 244, 222, 0.92) 0%, rgba(240, 202, 142, 0.88) 22%, rgba(223, 162, 78, 0.85) 54%, rgba(92, 58, 22, 0.92) 86%, rgba(28, 18, 10, 0.96) 100%)',
        }}
      />

      {/* Subtle top-left specular crescent */}
      <span
        aria-hidden
        className="pointer-events-none absolute left-[14%] top-[12%] h-[28%] w-[44%] -rotate-[22deg] rounded-full opacity-55"
        style={{
          background: 'radial-gradient(ellipse at center, rgba(255, 252, 245, 0.85) 0%, transparent 72%)',
        }}
      />

      {children && <div className="pointer-events-none relative z-10 flex items-center justify-center">{children}</div>}
    </div>
  )
}
