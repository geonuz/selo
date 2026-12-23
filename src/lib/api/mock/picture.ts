import type { DemoPhoto } from './compose'
import { clamp } from './random'
import type { MockRecord } from './shoot'

const FILES = import.meta.glob<string>('./photos/*.webp', { eager: true, import: 'default', query: '?inline' })
const LONG_EDGE = 1500

const sheets = new Map<string, string>()

/** The photo with the defects one can see, shared by the frames that have the same ones. */
function sheet({ name, width, height }: DemoPhoto, blur: number, veil: number): string {
  const key = `${name} ${blur} ${veil}`
  let url = sheets.get(key)
  if (!url) {
    const [w, h] = width >= height ? [LONG_EDGE, LONG_EDGE / 1.5] : [LONG_EDGE / 1.5, LONG_EDGE]
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${width} ${height}"><filter id="b"><feGaussianBlur stdDeviation="${blur}"/></filter><image width="${width}" height="${height}" href="${FILES[`./photos/${name}.webp`]}"${blur ? ' filter="url(#b)"' : ''}/><rect width="100%" height="100%" fill="${veil > 0 ? '#fff' : '#000'}" opacity="${Math.abs(veil)}"/></svg>`
    url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }))
    sheets.set(key, url)
  }
  return url
}

export function pictureOf({ shot: { photo, crop }, m }: MockRecord): string {
  const blur = Math.round(Math.max(clamp(0.45 - m.focus), m.motion > 0.45 ? m.motion / 4 : 0) * 10) * 4
  const veil = Math.abs(m.exposureBias) > 0.3 ? Math.round(m.exposureBias * 7) / 10 : 0
  const view = [crop.x, crop.y, crop.w, crop.h].map((v) => v.toFixed(1)).join(',')
  return `${sheet(photo, blur, veil)}#svgView(viewBox(${view}))`
}
