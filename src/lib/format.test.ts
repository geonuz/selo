import { describe, expect, it } from 'vitest'
import { shortenPath } from './format'

describe('shortenPath', () => {
  it('keeps the separator of the path', () => {
    expect(shortenPath('D:\\Photos\\2026\\Clients\\June\\Wedding', 30)).toBe('D:\\Photos\\2026\\…\\Wedding')
    expect(shortenPath('\\\\nas\\photos\\2026\\June\\Wedding', 20)).toBe('\\\\nas\\…\\Wedding')
    expect(shortenPath('/Users/camille/Pictures/2026/Wedding', 30)).toBe('/Users/camille/…/Wedding')
  })
  it('leaves short paths alone', () => {
    expect(shortenPath('D:\\Wedding')).toBe('D:\\Wedding')
  })
})
