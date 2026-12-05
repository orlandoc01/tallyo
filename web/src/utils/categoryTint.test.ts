import { describe, expect, it } from 'vitest'
import { UNCATEGORIZED_CATEGORY_ID, categoryTint } from './categoryTint'

describe('categoryTint', () => {
  it('is deterministic per category id', () => {
    expect(categoryTint({ id: '17' })).toBe(categoryTint({ id: '17' }))
    expect(categoryTint({ id: '17' })).not.toBe('gray')
  })

  it('uses the id the server sends for category 0', () => {
    expect(UNCATEGORIZED_CATEGORY_ID).toBe(btoa('v1:Category:0').replace(/=+$/, ''))
  })

  it('maps the uncategorized id to gray', () => {
    expect(categoryTint({ id: UNCATEGORIZED_CATEGORY_ID })).toBe('gray')
  })
})
