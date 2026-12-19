import { useAppStore } from '@/store/app-store'

export function isMac(): boolean {
  const platform = useAppStore.getState().appInfo?.platform
  if (platform && platform !== 'web') return platform === 'macos'
  return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)
}

export function modLabel(): string {
  return isMac() ? '⌘' : 'Ctrl'
}

export function altLabel(): string {
  return isMac() ? '⌥' : 'Alt'
}
