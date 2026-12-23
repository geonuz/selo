import { Cpu, Microscope, Zap, type LucideIcon } from 'lucide-react'
import { cn } from '@/lib/cn'
import type { Precision } from '@/lib/contract'
import { assessHardware } from '@/lib/hardware'
import { useT } from '@/lib/i18n'
import { useAppStore } from '@/store/app-store'
import { PackStatus } from './PackStatus'

export const PRECISIONS: { value: Precision; icon: LucideIcon }[] = [
  { value: 'standard', icon: Zap },
  { value: 'maximum', icon: Microscope },
]

export function HardwareAdvice({ className }: { className?: string }) {
  const t = useT()
  const appInfo = useAppStore((s) => s.appInfo)
  const { gpu } = assessHardware(appInfo)
  return (
    <p className={cn('flex items-center gap-1.5 text-[11.5px] leading-snug text-default-500', className)}>
      <Cpu className="size-3.5 shrink-0 text-[#f0ca8e]" aria-hidden />
      {t(`settings.analysis.precision.hardware.${gpu ? 'gpu' : 'cpu'}`, { accelerator: appInfo?.accelerator ?? '' })}
    </p>
  )
}

export function PrecisionChoice() {
  const t = useT()
  const current = useAppStore((s) => s.settings?.precision)
  const update = useAppStore((s) => s.updateSettings)
  const { recommended } = assessHardware(useAppStore((s) => s.appInfo))
  return (
    <div>
      <div role="radiogroup" aria-label={t('settings.analysis.precision.title')} className="grid grid-cols-2 gap-2.5">
        {PRECISIONS.map(({ value, icon: Icon }) => {
          const active = current === value
          return (
            <button
              key={value}
              type="button"
              role="radio"
              aria-checked={active}
              onClick={() => void update({ precision: value })}
              className={cn('focus-ring glass glass-hover relative flex flex-col rounded-2xl p-3.5 text-left transition-[scale] duration-150 active:scale-[0.98]', active && 'glass-selected')}
            >
              <span className="flex items-center gap-2">
                <span className={cn('flex size-7 items-center justify-center rounded-lg transition-[background-color,color] duration-300', active ? 'brand-fill' : 'bg-white/[0.06] text-default-500')}>
                  <Icon className="size-3.5" />
                </span>
                <span className="text-[13px] font-semibold text-foreground">{t(`settings.analysis.precision.${value}.title`)}</span>
                {recommended === value && (
                  <span className="rounded-full bg-[#dfa24e]/20 px-2 py-0.5 text-[10px] font-semibold text-[#f0ca8e]">{t('settings.analysis.precision.recommended')}</span>
                )}
                <span className="ml-auto rounded-full bg-white/[0.06] px-2 py-0.5 text-[10px] font-semibold text-default-500">{t(`settings.analysis.precision.${value}.speed`)}</span>
              </span>
              <span className="mt-2 block text-pretty text-xs leading-snug text-default-500">{t(`settings.analysis.precision.${value}.body`)}</span>
            </button>
          )
        })}
      </div>
      <HardwareAdvice className="mt-2.5" />
      <PackStatus />
    </div>
  )
}
