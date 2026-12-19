export type ToastTone = 'default' | 'success' | 'warning' | 'danger'

export interface ToastAction {
  label: string
  run: () => void
}

export interface ToastInput {
  title: string
  description?: string
  tone?: ToastTone
  action?: ToastAction
  timeout?: number
}

type Notifier = (toast: ToastInput) => void

let notifier: Notifier | null = null

export function setNotifier(next: Notifier): void {
  notifier = next
}

export function notify(toast: ToastInput): void {
  notifier?.(toast)
}
