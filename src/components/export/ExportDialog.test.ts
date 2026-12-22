import { describe, expect, it } from 'vitest'
import { DEFAULT_EXPORT, startingOptions } from './ExportDialog'

describe('export dialog', () => {
  it('remembers the last choices, except moving the rejected photos', () => {
    const last = { ...DEFAULT_EXPORT, contactSheet: true, moveRejected: { enabled: true, folderName: 'out' } }
    expect(startingOptions(last)).toEqual({ ...last, moveRejected: { enabled: false, folderName: 'out' } })
    expect(startingOptions(null)).toEqual(DEFAULT_EXPORT)
  })
})
