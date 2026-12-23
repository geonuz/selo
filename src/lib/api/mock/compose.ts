import PHOTOS from './photos/photos.json'
import type { Rng } from './random'

export type SceneKind = 'prep' | 'ceremony' | 'groups' | 'couple' | 'cocktail' | 'dinner' | 'party'

interface Box {
  x: number
  y: number
  w: number
  h: number
}

interface DemoFace extends Box {
  confidence: number
  /** Eyes open, from 0 to 1; `null` when they cannot be read. */
  right: number | null
  left: number | null
}

export interface DemoPhoto {
  name: string
  scene: SceneKind
  width: number
  height: number
  tags: string[]
  faces: DemoFace[]
}

export interface Shot {
  photo: DemoPhoto
  /** The part of the photo in the frame, in its pixels. */
  crop: Box
  /** In the frame, largest first. */
  faces: DemoFace[]
}

const photos = PHOTOS as DemoPhoto[]

export function pickPhoto(kind: SceneKind, rng: Rng): DemoPhoto {
  return rng.pick(photos.filter((p) => p.scene === kind))
}

/** Each frame of a moment is framed a little differently, and someone may blink. */
export function takeFrame(photo: DemoPhoto, rng: Rng, blinks: number): Shot {
  const aspect = photo.width >= photo.height ? 3 / 2 : 2 / 3
  const w = Math.min(photo.width, photo.height * aspect) * rng.range(0.93, 1)
  const h = w / aspect
  const crop = { x: (photo.width - w) * rng.range(0.35, 0.65), y: (photo.height - h) * rng.range(0.35, 0.65), w, h }
  const faces = photo.faces
    .map((f) => {
      const blink = f.right !== null && f.left !== null && rng.chance(blinks)
      return {
        ...f,
        x: (f.x * photo.width - crop.x) / w,
        y: (f.y * photo.height - crop.y) / h,
        w: (f.w * photo.width) / w,
        h: (f.h * photo.height) / h,
        right: blink ? rng.range(0.02, 0.18) : f.right,
        left: blink ? rng.range(0.02, 0.18) : f.left,
      }
    })
    .filter((f) => f.x >= 0 && f.y >= 0 && f.x + f.w <= 1 && f.y + f.h <= 1)
    .sort((a, b) => b.h - a.h)
  return { photo, crop, faces }
}
