export type SceneKind = 'prep' | 'ceremony' | 'groups' | 'couple' | 'cocktail' | 'dinner' | 'party'
export type DetailKind = 'rings' | 'bouquet' | 'glasses' | 'cake' | 'table'
export type Role = 'bride' | 'groom' | 'guest' | 'child' | 'officiant'
export type HairStyle = 'short' | 'long' | 'bun' | 'bald'

export interface Person {
  x: number
  y: number
  size: number
  role: Role
  skin: string
  hair: string
  hairStyle: HairStyle
  outfit: string
  veil: boolean
  eyes: [number, number]
  turn: number
  smile: number
}

export interface Shot {
  seed: number
  kind: SceneKind
  backdrop: number
  aspect: number
  people: Person[]
  detail: DetailKind | null
  defocus: number
  subjectDefocus: number
  motion: number
  motionAngle: number
  exposure: number
}

export interface NormBox {
  x: number
  y: number
  w: number
  h: number
}

export function faceBox(person: Person, aspect: number): NormBox {
  const h = person.size
  const w = (person.size * 0.76) / aspect
  return { x: person.x - w / 2, y: person.y - h / 2, w, h }
}
