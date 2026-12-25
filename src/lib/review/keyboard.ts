import type { ColorLabel, Flag } from '@/lib/contract'
import type { Direction } from './selection'

export type KeyContext = 'grid' | 'loupe' | 'compare'

export type ShortcutAction =
  | { type: 'move'; dir: Direction }
  | { type: 'groupMove'; delta: -1 | 1 }
  | { type: 'flag'; flag: Flag }
  | { type: 'flagPage'; flag: Flag }
  | { type: 'vote'; vote: 'pick' | 'veto' }
  | { type: 'switchReviewer' }
  | { type: 'choose' }
  | { type: 'fullscreen' }
  | { type: 'rating'; rating: number }
  | { type: 'label'; label: ColorLabel }
  | { type: 'loupe' }
  | { type: 'escape' }
  | { type: 'compare' }
  | { type: 'group' }
  | { type: 'selectAll' }
  | { type: 'search' }
  | { type: 'export' }
  | { type: 'zoom' }
  | { type: 'zoomStep'; dir: 1 | -1 }
  | { type: 'undo' }
  | { type: 'help' }
  | { type: 'page'; delta: number }
  | { type: 'pane'; index: number }

export interface KeyInput {
  key: string
  code: string
  metaKey: boolean
  ctrlKey: boolean
  shiftKey: boolean
  altKey: boolean
}

const LABEL_KEYS: Record<number, ColorLabel> = { 6: 'red', 7: 'yellow', 8: 'green', 9: 'blue' }
const FLAG_KEYS: Record<string, Flag> = { q: 'reject', w: 'review', e: 'alternative', r: 'pick' }
const ARROWS: Record<string, Direction> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }

function digitOf(e: KeyInput): number | null {
  if (/^\d$/.test(e.key)) return Number(e.key)
  if (!e.shiftKey) {
    const m = /^(?:Digit|Numpad)(\d)$/.exec(e.code)
    if (m) return Number(m[1])
  }
  return null
}

function zoomStepDir(e: KeyInput): 1 | -1 | null {
  if (e.key === '+' || e.key === '=' || e.code === 'Equal' || e.code === 'NumpadAdd') return 1
  if (e.key === '-' || e.key === '_' || e.code === 'Minus' || e.code === 'NumpadSubtract') return -1
  return null
}

export function resolveShortcut(e: KeyInput, context: KeyContext): ShortcutAction | null {
  const mod = e.metaKey || e.ctrlKey
  // With a Korean keyboard on, Q types ㅂ: the place of the key counts.
  const letter = /^[ㄱ-ㅎㅏ-ㅣ]$/.test(e.key) ? /^Key([A-Z])$/.exec(e.code)?.[1] : undefined
  const typed = letter ?? e.key
  const key = typed.length === 1 ? typed.toLowerCase() : typed

  if (context === 'compare') {
    if (mod && !e.altKey && !e.shiftKey && key === 'z') return { type: 'undo' }
    if (e.altKey || mod) return null
    if (ARROWS[key]) return { type: 'move', dir: ARROWS[key] }
    if (FLAG_KEYS[key]) return { type: e.shiftKey ? 'flagPage' : 'flag', flag: FLAG_KEYS[key] }
    if (key === 'a' || key === 'd') return { type: 'page', delta: key === 'a' ? -1 : 1 }
    if (key === ' ' || key === 'Enter') return { type: 'loupe' }
    const pane = digitOf(e)
    if (pane !== null) return pane >= 1 && pane <= 4 ? { type: 'pane', index: pane - 1 } : null
    if (key === 'Escape' || key === 'c') return { type: 'escape' }
    if (key === '?') return { type: 'help' }
    if (key === 'z') return { type: 'zoom' }
    const step = zoomStepDir(e)
    if (step !== null) return { type: 'zoomStep', dir: step }
    return null
  }

  if (mod && !e.altKey) {
    if (key === 'a') return { type: 'selectAll' }
    if (key === 'f') return { type: 'search' }
    if (key === 'e') return { type: 'export' }
    if (key === 'z' && !e.shiftKey) return { type: 'undo' }
    return null
  }
  if (e.altKey && !mod && (key === 'ArrowLeft' || key === 'ArrowRight')) {
    return { type: 'groupMove', delta: key === 'ArrowLeft' ? -1 : 1 }
  }
  if (e.altKey) return null

  if (key === 'Escape') return { type: 'escape' }
  if (key === '?') return { type: 'help' }

  const dir = ARROWS[key]
  if (dir) {
    if (context === 'loupe' && (dir === 'up' || dir === 'down')) return null
    return { type: 'move', dir }
  }

  if (key === ' ' || key === 'Enter') return { type: 'loupe' }
  if (key === 'Tab' && !e.shiftKey) return { type: 'switchReviewer' }

  if (FLAG_KEYS[key]) return { type: 'flag', flag: FLAG_KEYS[key] }
  if (key === 'u') return { type: 'flag', flag: 'none' }

  if (key === 'y') return { type: 'vote', vote: 'pick' }
  if (key === 'n') return { type: 'vote', vote: 'veto' }

  if (key === 's') return { type: 'choose' }
  if (key === 'f') return { type: 'fullscreen' }
  if (key === 'c') return { type: 'compare' }
  if (key === 'g') return { type: 'group' }
  if (key === 'z') return { type: 'zoom' }
  if (context === 'loupe') {
    const step = zoomStepDir(e)
    if (step !== null) return { type: 'zoomStep', dir: step }
  }

  const digit = digitOf(e)
  if (digit !== null) {
    if (digit <= 5) return { type: 'rating', rating: digit }
    return { type: 'label', label: LABEL_KEYS[digit] }
  }
  return null
}

const ACTIVATES = 'button, a[href], select, [role="radio"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [role="switch"], [role="checkbox"], [role="dialog"]'
const MOVES_WITH_ARROWS = '[role="radio"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [role="dialog"]'

export interface KeyTarget {
  closest: (selector: string) => unknown
}

export function leftToControl(key: string, target: KeyTarget | null): boolean {
  if (!target || typeof target.closest !== 'function') return false
  if (target.closest('[data-grid-root]')) return false
  if (key === 'Enter' || key === ' ') return Boolean(target.closest(ACTIVATES))
  if (key.startsWith('Arrow') || key === 'Home' || key === 'End') return Boolean(target.closest(MOVES_WITH_ARROWS))
  return false
}

export function isTypingTarget(target: EventTarget | null): boolean {
  if (!target || typeof (target as HTMLElement).tagName !== 'string') return false
  const el = target as HTMLElement
  const tag = el.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable
}
