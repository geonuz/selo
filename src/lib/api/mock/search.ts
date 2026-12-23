import type { SearchHit } from '@/lib/contract'
import type { MockRecord } from './shoot'

const SYNONYMS: Record<string, string[]> = {
  mariee: ['bride', 'novia', 'braut', 'sposa', 'mariees', '신부'],
  marie: ['groom', 'novio', 'brautigam', 'sposo', '신랑'],
  maries: ['couple', 'newlyweds', 'novios', 'brautpaar', 'sposi', 'pareja', 'coppia', 'paar', '커플', '부부'],
  bouquet: ['ramo', 'brautstrauss', 'strauss', 'mazzo', '부케', '꽃다발'],
  fleurs: ['flowers', 'flores', 'blumen', 'fiori', 'fleur', 'flower', '꽃'],
  alliances: ['rings', 'ring', 'anillos', 'ringe', 'anelli', 'bagues', 'alliance', '반지'],
  gateau: ['cake', 'tarta', 'pastel', 'torte', 'kuchen', 'torta', '케이크'],
  danse: ['dance', 'dancing', 'baile', 'tanz', 'ballo', 'danser', '춤'],
  soiree: ['party', 'fiesta', 'feier', 'festa', 'fete', '파티'],
  ceremonie: ['ceremony', 'ceremonia', 'zeremonie', 'trauung', 'cerimonia', '예식', '결혼식'],
  'coucher de soleil': ['sunset', 'atardecer', 'sonnenuntergang', 'tramonto', 'golden hour', '노을', '석양'],
  champagne: ['champan', 'sekt', 'prosecco', 'toast', 'brindis', '샴페인'],
  enfant: ['child', 'kid', 'kids', 'children', 'nino', 'kind', 'bambino', 'enfants'],
  groupe: ['group', 'grupo', 'gruppe', 'gruppo', 'famille', 'family', 'familia', 'familie', 'famiglia', '단체사진', '가족'],
  diner: ['dinner', 'cena', 'abendessen', 'repas', 'meal', '저녁 식사'],
  robe: ['dress', 'gown', 'vestido', 'kleid', 'abito', '드레스'],
  costume: ['suit', 'traje', 'anzug', 'abito', '정장'],
  sourire: ['smile', 'smiling', 'sonrisa', 'lacheln', 'sorriso', 'rires', 'laugh', 'laughing', '웃는', '미소'],
  portrait: ['retrato', 'portrat', 'ritratto', '인물'],
  preparatifs: ['getting ready', 'preparativos', 'vorbereitung', 'preparativi', 'preparation'],
  cocktail: ['vin d honneur', 'aperitif', 'aperitivo', 'empfang', 'reception'],
  voile: ['veil', 'velo', 'schleier', '면사포', '베일'],
  chateau: ['castle', 'castillo', 'schloss', 'castello', 'domaine'],
  arche: ['arch', 'arco', 'bogen'],
  table: ['mesa', 'tisch', 'tavola', 'decoration', 'deco', '테이블'],
}

export function normalise(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[^\p{L}\p{N} ]+/gu, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

const CANONICAL = new Map<string, string>()
for (const [canonical, words] of Object.entries(SYNONYMS)) {
  CANONICAL.set(canonical, canonical)
  words.forEach((w) => CANONICAL.set(normalise(w), canonical))
}

export function concepts(query: string): string[] {
  let q = ` ${normalise(query)} `
  const found: string[] = []
  const phrases = [...CANONICAL.keys()].filter((k) => k.includes(' ')).sort((a, b) => b.length - a.length)
  for (const phrase of phrases) {
    if (q.includes(` ${phrase} `)) {
      found.push(CANONICAL.get(phrase) as string)
      q = q.replace(` ${phrase} `, ' ')
    }
  }
  for (const word of q.split(' ').filter((w) => w.length >= 3)) {
    found.push(CANONICAL.get(word) ?? word)
  }
  return [...new Set(found)]
}

export function searchRecords(records: MockRecord[], query: string): SearchHit[] {
  const wanted = concepts(query)
  if (!wanted.length) return []
  const hits: SearchHit[] = []
  for (const r of records) {
    const tags = r.tags.map(normalise)
    let matched = 0
    for (const c of wanted) {
      const hit = c.includes(' ')
        ? tags.some((t) => t === c || t.includes(c))
        : tags.some((t) => t === c || t.split(' ').includes(c))
      if (hit) matched += 1
    }
    if (!matched) continue
    const coverage = matched / wanted.length
    const jitter = ((r.index * 2654435761) % 1000) / 1000
    const score = 0.12 + coverage * 0.17 + r.m.aesthetic * 0.04 + jitter * 0.015
    hits.push({ photoId: r.id, score: Math.round(score * 1000) / 1000 })
  }
  const best = Math.max(0, ...hits.map((h) => h.score))
  return hits.filter((h) => h.score >= best - 0.065).sort((a, b) => b.score - a.score)
}
