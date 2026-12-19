export type BurstOf = (id: string) => readonly string[] | undefined

const NO_BURST: BurstOf = () => undefined

export function slotOf(id: string | null, visible: readonly string[], burstOf: BurstOf = NO_BURST): string | null {
  if (!id) return null
  if (visible.includes(id)) return id
  let slot: string | null = null
  let best = Infinity
  for (const member of burstOf(id) ?? []) {
    const index = visible.indexOf(member)
    if (index !== -1 && index < best) {
      best = index
      slot = member
    }
  }
  return slot
}

export interface SelectionState {
  selection: Readonly<Record<string, true>>
  anchorId: string | null
  focusId: string | null
}

export interface ClickModifiers {
  range: boolean
  toggle: boolean
}

export function clickSelection(state: SelectionState, id: string, mods: ClickModifiers, visible: readonly string[], burstOf: BurstOf = NO_BURST): SelectionState {
  const slot = (photo: string | null) => slotOf(photo, visible, burstOf)
  if (mods.range) {
    const anchor = state.anchorId ?? state.focusId ?? id
    const a = visible.indexOf(slot(anchor) ?? anchor)
    const b = visible.indexOf(slot(id) ?? id)
    if (a === -1 || b === -1) return { selection: { [id]: true }, anchorId: id, focusId: id }
    const [from, to] = a < b ? [a, b] : [b, a]
    const selection: Record<string, true> = mods.toggle ? { ...state.selection } : {}
    for (let i = from; i <= to; i++) selection[visible[i]] = true
    return { selection, anchorId: anchor, focusId: id }
  }
  if (mods.toggle) {
    const selection: Record<string, true> = { ...state.selection }
    const focused = slot(state.focusId)
    if (focused && Object.keys(selection).length === 0) selection[focused] = true
    const target = slot(id) ?? id
    if (selection[target]) delete selection[target]
    else selection[target] = true
    return { selection, anchorId: id, focusId: id }
  }
  return { selection: { [id]: true }, anchorId: id, focusId: id }
}

export function selectAll(visible: readonly string[], focusId: string | null): SelectionState {
  const selection: Record<string, true> = {}
  visible.forEach((id) => (selection[id] = true))
  return { selection, anchorId: visible[0] ?? null, focusId: focusId ?? visible[0] ?? null }
}

export function markTargets(state: SelectionState, visible: readonly string[]): string[] {
  const keys = Object.keys(state.selection)
  if (keys.length > 1) {
    const order = new Map(visible.map((id, i) => [id, i]))
    return keys.sort((a, b) => (order.get(a) ?? Infinity) - (order.get(b) ?? Infinity))
  }
  return state.focusId ? [state.focusId] : []
}

export type Direction = 'left' | 'right' | 'up' | 'down'

export function moveFocus(visible: readonly string[], focusId: string | null, dir: Direction, columns: number, burstOf: BurstOf = NO_BURST): string | null {
  if (!visible.length) return null
  const slot = slotOf(focusId, visible, burstOf)
  const index = slot ? visible.indexOf(slot) : -1
  if (index === -1) return visible[0]
  const step = dir === 'left' ? -1 : dir === 'right' ? 1 : dir === 'up' ? -Math.max(1, columns) : Math.max(1, columns)
  const next = index + step
  if (next < 0) return dir === 'up' ? visible[index] : visible[0]
  if (next >= visible.length) return dir === 'down' ? visible[visible.length - 1] : visible[visible.length - 1]
  return visible[next]
}

export function moveInRows(rows: readonly (readonly string[])[], focusId: string | null, dir: Direction, burstOf: BurstOf = NO_BURST): string | null {
  if (!rows.length) return null
  let r = -1
  let c = -1
  for (let i = 0; i < rows.length && r === -1; i++) {
    const slot = slotOf(focusId, rows[i], burstOf)
    if (slot) {
      r = i
      c = rows[i].indexOf(slot)
    }
  }
  if (r === -1) return rows[0][0] ?? null
  if (dir === 'left' || dir === 'right') {
    c += dir === 'left' ? -1 : 1
    if (c < 0 && r > 0) {
      r -= 1
      c = rows[r].length - 1
    } else if (c >= rows[r].length && r < rows.length - 1) {
      r += 1
      c = 0
    }
    c = Math.max(0, Math.min(rows[r].length - 1, c))
    return rows[r][c]
  }
  r = Math.max(0, Math.min(rows.length - 1, r + (dir === 'up' ? -1 : 1)))
  return rows[r][Math.min(c, rows[r].length - 1)]
}

export function focusAfterMark(
  before: readonly string[],
  after: readonly string[],
  targetId: string,
  advance: boolean,
  burstOf: BurstOf = NO_BURST,
  walk: readonly string[] | null = null,
): string | null {
  if (!after.length) return null
  const shown = (id: string) => slotOf(id, after, burstOf) !== null
  if (advance && walk) {
    const i = walk.indexOf(targetId)
    const next = i === -1 ? undefined : walk[i + 1]
    if (next && shown(next)) return next
  }
  const slot = slotOf(targetId, before, burstOf) ?? targetId
  const index = before.indexOf(slot)
  if (!advance) {
    if (shown(targetId)) return targetId
    return after[Math.min(Math.max(index, 0), after.length - 1)]
  }
  const present = new Set(after)
  for (let i = index + 1; i < before.length; i++) {
    if (present.has(before[i])) return before[i]
  }
  return shown(targetId) ? targetId : after[after.length - 1]
}
