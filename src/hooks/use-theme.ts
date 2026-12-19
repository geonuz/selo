import { useEffect } from 'react'

/** Keeps the app on its darkroom surround so skin tones and exposure are judged accurately. */
export function useApplyTheme(): void {
  useEffect(() => {
    const root = document.documentElement
    root.classList.add('dark')
    root.classList.remove('light')
    root.dataset.theme = 'dark'
    root.style.colorScheme = 'dark'
  }, [])
}
