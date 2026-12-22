import { describe, expect, it } from 'vitest'
import { releaseHighlights } from './release-notes'

const NOTES = `### Added

- **Faster** grid, see [the guide](https://example.com)
  - a detail
- Fixes \`RAF\` previews

<details><summary>한국어</summary>

- 목록이 **더 빨라졌습니다**

</details>`

describe('release notes', () => {
  it('reads the bullet points of the app language as plain text', () => {
    expect(releaseHighlights(NOTES, 'en')).toEqual(['Faster grid, see the guide', 'Fixes RAF previews'])
    expect(releaseHighlights(NOTES, 'ko')).toEqual(['목록이 더 빨라졌습니다'])
  })

  it('leaves the announcement to its own words without notes', () => {
    expect(releaseHighlights(null, 'en')).toEqual([])
    expect(releaseHighlights('- English only', 'ko')).toEqual([])
  })
})
