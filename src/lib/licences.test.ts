import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { LICENCES } from './licences'

interface ManifestModel {
  id: string
  license: string
}

describe('licences', () => {
  it('credits every model of the manifest once, under its own licence', () => {
    const manifest = JSON.parse(readFileSync(new URL('../../models/manifest.json', import.meta.url), 'utf8')) as { models: ManifestModel[] }
    const credited = LICENCES.flatMap((entry) => (entry.models ?? []).map((id) => [id, entry.licence])).sort()
    expect(credited).toEqual(manifest.models.map((m) => [m.id, m.license]).sort())
  })
})
