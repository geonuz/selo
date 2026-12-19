import type { ColorLabel, Language } from '@/lib/contract'

type Color = Exclude<ColorLabel, 'none'>

/**
 * Colour names of Lightroom Classic's default Color Label Set for each
 * supported app language. Matches `LabelLanguage::names` in `crates/cull-types`.
 */
export const LABEL_NAMES: Record<Language, Record<Color, string>> = {
  ko: { red: '빨강', yellow: '노랑', green: '초록', blue: '파랑', purple: '보라' },
  en: { red: 'Red', yellow: 'Yellow', green: 'Green', blue: 'Blue', purple: 'Purple' },
}

export function labelNamesSample(language: Language): string {
  const names = LABEL_NAMES[language]
  return `${names.red}, ${names.yellow}, ${names.green}…`
}

export function labelName(label: ColorLabel, language: Language): string | null {
  return label === 'none' ? null : LABEL_NAMES[language][label]
}

export function resolveLabelLanguage(chosen: Language | null | undefined, appLanguage: Language): Language {
  return chosen ?? appLanguage
}
