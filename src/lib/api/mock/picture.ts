import type { SceneKind } from './compose'
import { clamp } from './random'
import type { MockRecord } from './shoot'

const HUE: Record<SceneKind, number> = { prep: 25, ceremony: 130, groups: 95, couple: 40, cocktail: 175, dinner: 15, party: 265 }
const LONG_EDGE = 1500

/** Stands for a photo in the browser version: scene colour, a head per person, and the defects one can see. */
export function pictureOf({ sceneKind, shot, m, fileName }: MockRecord): string {
  const [w, h] = shot.aspect >= 1 ? [LONG_EDGE, Math.round(LONG_EDGE / shot.aspect)] : [Math.round(LONG_EDGE * shot.aspect), LONG_EDGE]
  const blur = Math.round(Math.max(clamp(0.45 - m.focus), m.motion > 0.45 ? m.motion / 4 : 0) * 60)
  const veil = Math.abs(m.exposureBias) > 0.3 ? Math.abs(m.exposureBias) * 0.75 : 0
  const heads = shot.people
    .map(({ x, y, size, eyes }) => {
      const [cx, cy, r] = [x * w, y * h, (size * h) / 2]
      const eye = (side: number, open: number) => `<ellipse cx="${(cx + side * r * 0.35).toFixed()}" cy="${cy.toFixed()}" rx="${(r * 0.14).toFixed()}" ry="${(r * 0.14 * open + 1).toFixed()}" fill="#222"/>`
      return `<ellipse cx="${cx.toFixed()}" cy="${(cy + r * 3).toFixed()}" rx="${(r * 1.5).toFixed()}" ry="${(r * 2).toFixed()}" fill="#fff8"/><ellipse cx="${cx.toFixed()}" cy="${cy.toFixed()}" rx="${(r * 0.76).toFixed()}" ry="${r.toFixed()}" fill="#e3b494"/>${eye(-1, eyes[0])}${eye(1, eyes[1])}`
    })
    .join('')
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><filter id="b"><feGaussianBlur stdDeviation="${blur}"/></filter><rect width="100%" height="100%" fill="hsl(${HUE[sceneKind]} 30% ${Math.round(32 + shot.tone * 22)}%)"/><g${blur ? ' filter="url(#b)"' : ''}>${heads}<text x="50%" y="96%" text-anchor="middle" font-family="sans-serif" font-size="44" fill="#fffa">${fileName}</text></g><rect width="100%" height="100%" fill="${m.exposureBias > 0 ? '#fff' : '#000'}" opacity="${veil.toFixed(2)}"/></svg>`
  return `data:image/svg+xml,${encodeURIComponent(svg)}`
}
