import type { ColorLabel, Flag } from '@/lib/contract'
import type { Direction } from './selection'

export type KeyContext = 'grid' | 'loupe' | 'compare'

export type ShortcutAction =
  | { type: 'move'; dir: Direction }
  /** previous (-1) / next (1) frame of the focused photo's burst, the stack staying closed */
  | { type: 'groupMove'; delta: -1 | 1 }
  | { type: 'flag'; flag: Flag }
  | { type: 'vote'; vote: 'pick' | 'veto' }
  | { type: 'switchReviewer' }
  /** keep this photo, reject the other selected photos of its burst */
  | { type: 'choose' }
  /** photo only, the window in full screen (F) */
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

export interface KeyInput {
  key: string
  code: string
  metaKey: boolean
  ctrlKey: boolean
  shiftKey: boolean
  altKey: boolean
}

const LABEL_KEYS: Record<number, ColorLabel> = { 6: 'red', 7: 'yellow', 8: 'green', 9: 'blue' }
const ARROWS: Record<string, Direction> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }

/** Digit of the physical number row / keypad (ignores Shift+symbol like !@#$ on QWERTY). */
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

/**
 * Unified, consistent workspace keyboard scheme (Option A):
 * - Arrows: strictly navigation (`← →`, plus `↑ ↓` in Grid; `Alt+←/→` walks a burst).
 * - Left-hand home row (`Q / W / E / R`): 4-tier classification everywhere
 *   (`Q` 제외 · `W` 보류 · `E` 후보 · `R` 선택, `U` 직접 지정 해제).
 * - Zoom: `Z` (100% ↔ 맞춤 토글), `+` / `-` (단계별 확대/축소, Loupe & Compare).
 * - Joint mode: `Tab` (검토자 전환), `Y` (유지), `N` (제외).
 * - Compare mode: `1`–`4` handled by CompareView's tap-to-rotate / hold-for-cross-menu controller.
 */
export function resolveShortcut(e: KeyInput, context: KeyContext): ShortcutAction | null {
  const mod = e.metaKey || e.ctrlKey
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key

  if (context === 'compare') {
    if (e.altKey || mod) return null
    if (key === 'Escape' || key === 'c') return { type: 'escape' }
    if (key === '?') return { type: 'help' }
    if (key === 'ArrowLeft' || key === 'ArrowRight') return { type: 'page', delta: key === 'ArrowLeft' ? -1 : 1 }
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
  // ⌥← / ⌥→ (Alt on Windows): through the burst, whatever each frame's verdict.
  if (e.altKey && !mod && (key === 'ArrowLeft' || key === 'ArrowRight')) {
    return { type: 'groupMove', delta: key === 'ArrowLeft' ? -1 : 1 }
  }
  if (e.altKey) return null

  if (key === 'Escape') return { type: 'escape' }
  if (key === '?') return { type: 'help' }

  const dir = ARROWS[key]
  if (dir) {
    // Arrows are purely navigation: in Loupe only left/right move between photos.
    if (context === 'loupe' && (dir === 'up' || dir === 'down')) return null
    return { type: 'move', dir }
  }

  if (key === ' ' || key === 'Enter') return { type: 'loupe' }
  if (key === 'Tab' && !e.shiftKey) return { type: 'switchReviewer' }

  // Unified 4-tier classification (Q 제외 · W 보류 · E 후보 · R 선택 · U 해제).
  if (key === 'q') return { type: 'flag', flag: 'reject' }
  if (key === 'w') return { type: 'flag', flag: 'review' }
  if (key === 'e') return { type: 'flag', flag: 'alternative' }
  if (key === 'r') return { type: 'flag', flag: 'pick' }
  if (key === 'u') return { type: 'flag', flag: 'none' }

  // Collaborative review votes (active only when Joint Mode is enabled).
  if (key === 'y') return { type: 'vote', vote: 'pick' }
  if (key === 'n') return { type: 'vote', vote: 'veto' }

  // Views & zoom.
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

/** Controls that handle Enter / Space themselves. */
const ACTIVATES = 'button, a[href], select, [role="radio"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [role="switch"], [role="checkbox"], [role="dialog"]'
/** Widgets that move with the arrows (a plain button doesn't: arrows still change photo). */
const MOVES_WITH_ARROWS = '[role="radio"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [role="dialog"]'

/** What `leftToControl` needs from the event target (an element). */
export interface KeyTarget {
  closest: (selector: string) => unknown
}

/**
 * True when the focused control handles this key itself: Enter and Space on
 * any control, the arrows only in the widgets that use them (radio groups,
 * sliders, menus, lists, tabs, dialogs). A clicked button (a thumbnail of the
 * filmstrip, Keep, the chevrons…) keeps the focus but never the arrows. The
 * grid handles its own keys.
 */
export function leftToControl(key: string, target: KeyTarget | null): boolean {
  if (!target || typeof target.closest !== 'function') return false
  if (target.closest('[data-grid-root]')) return false
  if (key === 'Enter' || key === ' ') return Boolean(target.closest(ACTIVATES))
  if (key.startsWith('Arrow') || key === 'Home' || key === 'End') return Boolean(target.closest(MOVES_WITH_ARROWS))
  return false
}

/**
 * The result screen of a sort: Enter opens the review only from the screen
 * itself. A focused control (a button, a link) keeps
 * its own Enter, and so does a text field.
 */
export function resultEnterReviews(key: string, target: KeyTarget | null): boolean {
  return key === 'Enter' && !leftToControl(key, target) && !isTypingTarget(target as EventTarget | null)
}

/** True when the event comes from a text field (shortcuts must not fire). */
export function isTypingTarget(target: EventTarget | null): boolean {
  if (!target || typeof (target as HTMLElement).tagName !== 'string') return false
  const el = target as HTMLElement
  const tag = el.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable
}
