import { HardDrive, ShieldCheck, WifiOff } from 'lucide-react'
import { useT } from '@/lib/i18n'

/** Settings → Privacy: selo runs 100% locally with zero telemetry or cloud upload. */
export function PrivacySettings() {
  const t = useT()
  return (
    <div>
      <h3 className="mb-2 text-lg font-semibold tracking-tight text-foreground">{t('settings.nav.privacy')}</h3>
      <div className="mt-3 flex items-center gap-3 rounded-2xl border border-success/20 bg-success/[0.06] px-4 py-3.5">
        <ShieldCheck className="size-5 shrink-0 text-success" aria-hidden />
        <p className="text-pretty text-[13px] font-medium leading-snug text-foreground">{t('settings.privacy.never')}</p>
      </div>
      <div className="mt-4 space-y-3">
        <div className="flex items-start gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.02] p-4">
          <WifiOff className="mt-0.5 size-4 shrink-0 text-[#a599f5]" aria-hidden />
          <div>
            <p className="text-[13px] font-semibold text-foreground">{t('settings.privacy.noTelemetryTitle')}</p>
            <p className="mt-1 text-pretty text-xs leading-relaxed text-default-500">{t('settings.privacy.noTelemetryBody')}</p>
          </div>
        </div>
        <div className="flex items-start gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.02] p-4">
          <HardDrive className="mt-0.5 size-4 shrink-0 text-[#a599f5]" aria-hidden />
          <div>
            <p className="text-[13px] font-semibold text-foreground">{t('settings.privacy.localOnlyTitle')}</p>
            <p className="mt-1 text-pretty text-xs leading-relaxed text-default-500">{t('settings.privacy.localOnlyBody')}</p>
          </div>
        </div>
      </div>
    </div>
  )
}
