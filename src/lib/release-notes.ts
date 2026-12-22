import type { Language } from '@/lib/contract'

function plain(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/(\*\*|__)(.+?)\1/g, '$2')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/<[^>]+>/g, '')
    .trim()
}

/**
 * The bullet points of a release's notes in the app language: English comes
 * first, Korean sits in `<details><summary>한국어</summary>`. Without Korean
 * notes the announcement keeps its own words.
 */
export function releaseHighlights(notes: string | null | undefined, language: Language, max = 5): string[] {
  if (!notes) return []
  const block = language === 'ko' ? /<summary>\s*한국어\s*<\/summary>([\s\S]*?)(?:<\/details>|$)/.exec(notes)?.[1] : notes.split(/<details>/i)[0]
  if (!block) return []
  return block
    .split('\n')
    .map((line) => /^[-*]\s+(.+)$/.exec(line)?.[1])
    .filter((line): line is string => Boolean(line))
    .map(plain)
    .filter(Boolean)
    .slice(0, max)
}
