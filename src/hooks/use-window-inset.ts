import { currentTransport } from '@/lib/api'
import { isMac } from '@/lib/platform'

export function windowButtonsInset(): number {
  return currentTransport() === 'tauri' && isMac() ? 76 : 0
}
