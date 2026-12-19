import { useId } from 'react'
import { cn } from '@/lib/cn'

/**
 * The selo symbol: a refined viewfinder crop frame cradling a burnished
 * champagne-gold aperture ring — framing and sealing the best moments.
 * SVG gradient IDs are unique per instance via useId().
 */
export function SeloMark({ className, size = 24 }: { className?: string; size?: number }) {
  const u = useId().replace(/:/g, '')
  return (
    <svg viewBox="0 0 64 64" width={size} height={size} aria-hidden className={cn('shrink-0', className)}>
      <defs>
        <linearGradient id={`${u}-gold`} x1="8" y1="6" x2="56" y2="58" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#f5d7a3" />
          <stop offset="48%" stopColor="#dfa24e" />
          <stop offset="100%" stopColor="#b57224" />
        </linearGradient>
        <linearGradient id={`${u}-ring`} x1="18" y1="16" x2="46" y2="48" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#fae4bc" />
          <stop offset="55%" stopColor="#e6ac5c" />
          <stop offset="100%" stopColor="#c4812e" />
        </linearGradient>
        <radialGradient id={`${u}-core`} cx="32" cy="30" r="14" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#fff3dc" stopOpacity="0.95" />
          <stop offset="55%" stopColor="#e8b263" stopOpacity="0.88" />
          <stop offset="100%" stopColor="#c27d29" stopOpacity="0.7" />
        </radialGradient>
      </defs>
      {/* Viewfinder corner brackets */}
      <g fill="none" stroke={`url(#${u}-gold)`} strokeWidth="4.6" strokeLinecap="round" strokeLinejoin="round">
        <path d="M9 21V14a5 5 0 0 1 5-5h7" />
        <path d="M43 9h7a5 5 0 0 1 5 5v7" />
        <path d="M55 43v7a5 5 0 0 1-5 5h-7" />
        <path d="M21 55h-7a5 5 0 0 1-5-5v-7" />
      </g>
      {/* Inner aperture seal ring */}
      <circle cx="32" cy="32" r="14.5" fill="none" stroke={`url(#${u}-ring)`} strokeWidth="3.6" />
      {/* Center golden-hour seal spark */}
      <path
        d="M32 23.8 C32.7 28.4 35.6 31.3 40.2 32 C35.6 32.7 32.7 35.6 32 40.2 C31.3 35.6 28.4 32.7 23.8 32 C28.4 31.3 31.3 28.4 32 23.8Z"
        fill={`url(#${u}-core)`}
      />
    </svg>
  )
}

/** selo wordmark + viewfinder aperture mark. */
export function SeloLogo({ className, size = 'md' }: { className?: string; size?: 'sm' | 'md' | 'lg' }) {
  const text = size === 'sm' ? 'text-[17px]' : size === 'lg' ? 'text-[34px]' : 'text-[22px]'
  const mark = size === 'sm' ? 20 : size === 'lg' ? 40 : 26
  const dot = size === 'sm' ? 'size-1' : size === 'lg' ? 'size-2' : 'size-1.5'
  return (
    <span className={cn('inline-flex items-center gap-2 text-foreground', className)} aria-label="selo">
      <SeloMark size={mark} />
      <span className={cn('inline-flex items-baseline font-semibold leading-none tracking-[-0.03em] text-foreground', text)}>
        <span>selo</span>
        <span className={cn('ml-0.5 inline-block rounded-full bg-[var(--brand)]', dot)} aria-hidden />
      </span>
    </span>
  )
}

/** Aliases kept for internal component imports. */
export const InstantMark = SeloMark
export const InstantLogo = SeloLogo
export function PelliLogo({ className, title = 'selo' }: { className?: string; title?: string }) {
  return (
    <span className={cn('inline-flex items-center font-semibold tracking-[-0.03em] text-current', className)} aria-label={title}>
      selo
    </span>
  )
}
