import { cn } from '@/lib/cn'

const QUOTA_PRESETS = [30, 50, 60, 80, 100] as const

/** Usual numbers of photos to retouch, as chips filling the target input. */
export function QuotaPresets({ value, onPick }: { value: string; onPick: (value: string) => void }) {
  return QUOTA_PRESETS.map((n) => (
    <button
      key={n}
      type="button"
      onClick={() => onPick(String(n))}
      className={cn(
        'rounded-full px-2.5 py-1 text-[11px] font-medium tabular transition-colors',
        value === String(n) ? 'bg-[#dfa24e] font-semibold text-[#16110b]' : 'bg-white/[0.04] text-default-400 hover:bg-white/[0.08] hover:text-foreground',
      )}
    >
      {n}
    </button>
  ))
}
