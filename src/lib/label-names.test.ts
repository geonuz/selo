import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { LANGUAGES } from '@/lib/i18n'
import { LABEL_NAMES, labelName, labelNamesSample, resolveLabelLanguage } from './label-names'

const COLORS = ['red', 'yellow', 'green', 'blue', 'purple'] as const

describe('label names', () => {
  it('has the five names of every app language, as the engine writes them', () => {
    const rust = readFileSync(new URL('../../crates/cull-types/src/lib.rs', import.meta.url), 'utf8')
    const engine = Object.fromEntries(
      [...rust.matchAll(/LabelLanguage::(\w\w) => \[([^\]]+)\]/g)].map(([, code, list]) => [code.toLowerCase(), [...list.matchAll(/"([^"]+)"/g)].map((m) => m[1])]),
    )
    for (const language of LANGUAGES) {
      expect(COLORS.map((c) => LABEL_NAMES[language][c]), language).toEqual(engine[language])
      expect(new Set(Object.values(LABEL_NAMES[language])).size, language).toBe(5)
    }
  })

  it('shows a short sample of each set and the name a label gets', () => {
    expect(labelNamesSample('ko')).toBe('빨강, 노랑, 초록…')
    expect(labelNamesSample('en')).toBe('Red, Yellow, Green…')
    expect(labelName('purple', 'en')).toBe('Purple')
    expect(labelName('none', 'en')).toBeNull()
  })

  it('follows the app language until the photographer picks one', () => {
    expect(resolveLabelLanguage(null, 'ko')).toBe('ko')
    expect(resolveLabelLanguage(undefined, 'en')).toBe('en')
    expect(resolveLabelLanguage('en', 'ko')).toBe('en')
  })
})
