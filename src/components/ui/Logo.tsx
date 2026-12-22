import { useId } from 'react'
import { cn } from '@/lib/cn'

export function SeloMark({ className, size = 24 }: { className?: string; size?: number }) {
  const u = useId().replace(/:/g, '')
  return (
    <svg viewBox="0 0 64 64" width={size} height={size} aria-hidden className={cn('shrink-0', className)}>
      <defs>
        <linearGradient id={`${u}-gold`} x1="23.5" y1="20.5" x2="58" y2="58" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#f6c977" />
          <stop offset="48%" stopColor="#dfa24e" />
          <stop offset="100%" stopColor="#b56e20" />
        </linearGradient>
        <linearGradient id={`${u}-overlap`} x1="23.5" y1="20.5" x2="40.5" y2="43.5" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#ffffff" />
          <stop offset="100%" stopColor="#fde4b8" />
        </linearGradient>
        <clipPath id={`${u}-back`}>
          <rect x="6" y="6" width="34.5" height="37.5" rx="9.5" />
        </clipPath>
      </defs>
      <rect
        x="6"
        y="6"
        width="34.5"
        height="37.5"
        rx="9.5"
        fill="currentColor"
        fillOpacity="0.28"
        stroke="currentColor"
        strokeOpacity="0.14"
        strokeWidth="1"
      />
      <rect x="23.5" y="20.5" width="34.5" height="37.5" rx="9.5" fill={`url(#${u}-gold)`} />
      <rect x="23.5" y="20.5" width="34.5" height="37.5" rx="9.5" fill={`url(#${u}-overlap)`} clipPath={`url(#${u}-back)`} />
    </svg>
  )
}

export function SeloLogo({ className, size = 'md' }: { className?: string; size?: 'sm' | 'md' | 'lg' }) {
  const text = size === 'sm' ? 'text-[17px]' : size === 'lg' ? 'text-[34px]' : 'text-[22px]'
  const mark = size === 'sm' ? 20 : size === 'lg' ? 40 : 26
  const dot = size === 'sm' ? 'size-1' : size === 'lg' ? 'size-2' : 'size-1.5'
  return (
    <span className={cn('inline-flex items-center gap-2 text-foreground', className)} role="img" aria-label="selo">
      <SeloMark size={mark} />
      <span className={cn('inline-flex items-baseline font-semibold leading-none tracking-[-0.03em] text-foreground', text)}>
        <span>selo</span>
        <span className={cn('ml-0.5 inline-block rounded-full bg-[var(--brand)]', dot)} aria-hidden />
      </span>
    </span>
  )
}

export const InstantMark = SeloMark
export const InstantLogo = SeloLogo
