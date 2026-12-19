import type { ModelPackState } from '@/lib/contract'

export function redactHome(text: string): string {
  return text.replace(/(?:\/Users\/|\/home\/)[^/\\\n]+/g, '~').replace(/[A-Za-z]:[\\/]Users[\\/][^\\/\n]+/gi, '~')
}

export function packFailureDetails(state: Extract<ModelPackState, { status: 'failed' }>, app?: { version: string; platform: string; arch: string } | null): string {
  const lines = [`${state.code} — ${redactHome(state.message)}`]
  if (app) lines.push(`selo ${app.version} · ${app.platform} ${app.arch}`)
  return lines.join('\n')
}
