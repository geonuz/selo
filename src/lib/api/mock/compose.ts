import { clamp, type Rng } from './random'

export type SceneKind = 'prep' | 'ceremony' | 'groups' | 'couple' | 'cocktail' | 'dinner' | 'party'
type DetailKind = 'rings' | 'bouquet' | 'glasses' | 'cake' | 'table'
type Role = 'bride' | 'groom' | 'guest' | 'child' | 'officiant'

interface Person {
  x: number
  y: number
  size: number
  role: Role
  veil: boolean
  eyes: [number, number]
  smile: number
}

export interface Shot {
  /** Lightness of the background, shared by the frames of a moment. */
  tone: number
  aspect: number
  people: Person[]
  detail: DetailKind | null
}

export function faceBox(person: Person, aspect: number): { x: number; y: number; w: number; h: number } {
  const h = person.size
  const w = (person.size * 0.76) / aspect
  return { x: person.x - w / 2, y: person.y - h / 2, w, h }
}

function person(rng: Rng, role: Role, x: number, y: number, size: number): Person {
  return { x, y, size, role, veil: role === 'bride' && rng.chance(0.45), eyes: [1, 1], smile: rng.range(0.3, 1) }
}

function spread(count: number, from: number, to: number, rng: Rng, jitter = 0.015): number[] {
  if (count === 1) return [(from + to) / 2]
  return Array.from({ length: count }, (_, i) => from + ((to - from) * i) / (count - 1) + rng.range(-jitter, jitter))
}

export function composeMoment(kind: SceneKind, rng: Rng): Shot {
  const tone = rng.next()
  const portrait = (kind === 'prep' || kind === 'couple') && rng.chance(0.28)
  const aspect = portrait ? 2 / 3 : kind !== 'groups' && rng.chance(0.06) ? 2 / 3 : 3 / 2
  const people: Person[] = []
  let detail: DetailKind | null = null
  const p = portrait ? 1.35 : 1

  switch (kind) {
    case 'prep': {
      if (rng.chance(0.38)) {
        detail = rng.pick<DetailKind>(['rings', 'bouquet', 'rings', 'bouquet', 'table'])
        break
      }
      const size = rng.range(0.15, 0.27) * (portrait ? 0.85 : 1)
      const x = portrait ? rng.range(0.42, 0.58) : rng.range(0.34, 0.62)
      people.push(person(rng, 'bride', x, rng.range(0.3, 0.4), size))
      if (!portrait && rng.chance(0.55)) {
        const side = x > 0.5 ? -1 : 1
        people.push(person(rng, 'guest', x + side * rng.range(0.2, 0.28), rng.range(0.32, 0.44), size * rng.range(0.82, 0.96)))
      }
      break
    }
    case 'ceremony': {
      if (rng.chance(0.62)) {
        const size = rng.range(0.075, 0.12)
        const cx = rng.range(0.44, 0.56)
        people.push(person(rng, 'groom', cx - size * 0.95, rng.range(0.36, 0.41), size))
        people.push(person(rng, 'bride', cx + size * 0.95, rng.range(0.37, 0.42), size * 0.95))
        if (rng.chance(0.5)) people.unshift(person(rng, 'officiant', cx + rng.range(-0.02, 0.02), 0.31, size * 0.82))
      } else {
        const n = rng.int(4, 7)
        spread(n, 0.12, 0.88, rng, 0.03).forEach((x) => people.push(person(rng, 'guest', x, rng.range(0.6, 0.7), rng.range(0.07, 0.1))))
      }
      break
    }
    case 'groups': {
      const back = rng.int(4, 7)
      const front = rng.int(4, 6)
      const size = rng.range(0.05, 0.065)
      spread(back, 0.16, 0.84, rng).forEach((x) => people.push(person(rng, 'guest', x, 0.4 + rng.range(-0.01, 0.01), size * 0.94)))
      spread(front, 0.2, 0.8, rng).forEach((x, i) => {
        const middle = Math.floor(front / 2)
        const role: Role = i === middle - 1 ? 'groom' : i === middle ? 'bride' : rng.chance(0.15) ? 'child' : 'guest'
        const s = role === 'child' ? size * 0.82 : size
        people.push(person(rng, role, x, (role === 'child' ? 0.56 : 0.5) + rng.range(-0.008, 0.008), s))
      })
      break
    }
    case 'couple': {
      const layout = rng.int(0, 2)
      if (layout === 2 || portrait) {
        people.push(person(rng, 'bride', rng.range(0.42, 0.58), rng.range(0.3, 0.38), rng.range(0.18, 0.26) / p))
        if (portrait && rng.chance(0.4)) people.unshift(person(rng, 'groom', 0.62, 0.3, 0.16))
      } else {
        const size = rng.range(0.13, 0.21)
        const cx = rng.range(0.4, 0.6)
        const gap = layout === 0 ? size * 0.85 : size * 0.6
        people.push(person(rng, 'groom', cx - gap, rng.range(0.3, 0.36), size))
        people.push(person(rng, 'bride', cx + gap, rng.range(0.34, 0.4), size * 0.94))
      }
      break
    }
    case 'cocktail': {
      if (rng.chance(0.18)) {
        detail = 'glasses'
        break
      }
      const n = rng.int(2, 4)
      spread(n, 0.22, 0.78, rng, 0.05).forEach((x) =>
        people.push(person(rng, rng.chance(0.08) ? 'child' : 'guest', x, rng.range(0.3, 0.42), rng.range(0.09, 0.15))),
      )
      if (rng.chance(0.3)) {
        const i = rng.int(0, people.length - 1)
        people[i] = { ...people[i], role: rng.chance(0.5) ? 'bride' : 'groom' }
      }
      break
    }
    case 'dinner': {
      const roll = rng.next()
      if (roll < 0.2) {
        detail = rng.pick<DetailKind>(['cake', 'table'])
      } else if (roll < 0.38) {
        people.push(person(rng, 'guest', rng.range(0.35, 0.65), rng.range(0.28, 0.34), rng.range(0.1, 0.14)))
      } else {
        const n = rng.int(3, 5)
        spread(n, 0.15, 0.85, rng, 0.04).forEach((x) => people.push(person(rng, 'guest', x, rng.range(0.42, 0.52), rng.range(0.07, 0.1))))
      }
      break
    }
    case 'party': {
      const n = rng.int(3, 6)
      spread(n, 0.14, 0.86, rng, 0.06).forEach((x) => people.push(person(rng, 'guest', x, rng.range(0.32, 0.5), rng.range(0.07, 0.13))))
      if (rng.chance(0.4)) {
        const i = Math.floor(people.length / 2)
        people[i] = { ...people[i], role: 'bride' }
      }
      break
    }
  }
  people.sort((a, b) => a.size - b.size)
  return { tone, aspect, people, detail }
}

export function frameFromMoment(plan: Shot, rng: Rng, blinks: number): Shot {
  const dx = rng.range(-0.012, 0.012)
  const dy = rng.range(-0.008, 0.008)
  const zoom = 1 + rng.range(-0.025, 0.025)
  const people = plan.people.map((p) => {
    const blink = rng.chance(blinks)
    const open = blink ? rng.range(0.02, 0.18) : rng.range(0.82, 1)
    return {
      ...p,
      x: clamp(0.5 + (p.x - 0.5) * zoom + dx + rng.range(-0.004, 0.004), 0.04, 0.96),
      y: clamp(0.5 + (p.y - 0.5) * zoom + dy + rng.range(-0.003, 0.003), 0.08, 0.9),
      size: p.size * zoom,
      eyes: [open, blink ? open * rng.range(0.8, 1.2) : rng.range(0.82, 1)] as [number, number],
      smile: clamp(p.smile + rng.range(-0.15, 0.15)),
    }
  })
  return { ...plan, people }
}
