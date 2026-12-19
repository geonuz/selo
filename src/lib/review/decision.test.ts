import { describe, expect, it } from 'vitest'
import { reviewerInitials } from './decision'

describe('reviewerInitials', () => {
  it('shows two letters of each name', () => {
    expect(reviewerInitials({ a: '신부', b: '신랑' })).toEqual({ a: '신부', b: '신랑' })
    expect(reviewerInitials({ a: 'Minji', b: 'Jun' })).toEqual({ a: 'Mi', b: 'Ju' })
  })

  it('keeps names that start alike apart', () => {
    expect(reviewerInitials({ a: '선택자 A', b: '선택자 B' })).toEqual({ a: '선A', b: '선B' })
    expect(reviewerInitials({ a: 'Reviewer A', b: 'Reviewer B' })).toEqual({ a: 'RA', b: 'RB' })
  })

  it('copes with one-letter names', () => {
    expect(reviewerInitials({ a: '엄', b: '아빠' })).toEqual({ a: '엄', b: '아빠' })
  })
})
