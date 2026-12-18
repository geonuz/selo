import type { Language } from '@/lib/contract'

/** Voice narration is disabled in selo (keeps the app silent and lightweight). */
export function useNarration(_step: string, _language: Language, _enabled: boolean): boolean {
  return false
}

export function preloadNarration(_language: Language) {
  // no-op
}
