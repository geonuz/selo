import { useEffect } from 'react'

export function useApplyTheme(): void {
  useEffect(() => {
    const root = document.documentElement
    root.classList.add('dark')
    root.classList.remove('light')
    root.dataset.theme = 'dark'
    root.style.colorScheme = 'dark'
  }, [])
}
