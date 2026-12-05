import { describe, expect, it } from 'vitest'
import type { CreateRuleInput, RuleSplitLineInput } from '../types/graphql'
import { UNCATEGORIZED_CATEGORY_ID } from '../utils/categoryTint'
import { rules } from './fixtures'
import { createStubRule, deleteStubRule, updateStubRule } from './ruleStub'

const percent: RuleSplitLineInput = { allocation: 'PERCENT', percent: 60, categoryId: '1' }
const fixed: RuleSplitLineInput = { allocation: 'FIXED', amount: -25, categoryId: '3' }
const remainder: RuleSplitLineInput = { allocation: 'REMAINDER', categoryId: '5' }

function create(split: CreateRuleInput['split'], overrides: Partial<CreateRuleInput> = {}) {
  return createStubRule({ merchantPattern: 'Whole Foods', changes: {}, split, ...overrides })
}

function createdSplit(split: RuleSplitLineInput[]) {
  const result = create(split)
  if ('error' in result) throw new Error(result.error)
  return result.rule.split
}

describe('rule stub', () => {
  it('saves a template in the order sent, with each line\'s own values and the percent rounded to two decimals', () => {
    const split = createdSplit([
      { ...percent, percent: 12.345, merchantName: 'Whole Foods', notes: 'weekly', tagIds: ['tag-2'], isHidden: true },
      fixed,
      remainder,
    ])
    expect(split?.map((line) => line.allocation)).toEqual(['PERCENT', 'FIXED', 'REMAINDER'])
    expect(split?.[0]).toMatchObject({ percent: 12.35, amount: null, merchantName: 'Whole Foods', notes: 'weekly', isHidden: true, category: { id: '1' }, tags: [{ id: 'tag-2' }] })
    expect(split?.[1]).toMatchObject({ amount: -25, percent: null, merchantName: null, notes: null, isHidden: false, tags: [] })
    expect(rules.at(-1)?.split).toEqual(split)
  })

  it('treats an omitted, null or empty split as no template', () => {
    for (const split of [undefined, null, []]) {
      const result = create(split, { changes: { categoryId: '1' }, applyRetroactively: true })
      expect(result).toMatchObject({ rule: { split: null, category: { id: '1' } } })
    }
  })

  it('accepts a split rule with no other change, with applyRetroactively omitted or false', () => {
    expect(create([percent, remainder], { applyRetroactively: false })).toHaveProperty('rule')
    expect(create([percent, remainder])).toMatchObject({ rule: { category: null, split: [{ allocation: 'PERCENT' }, { allocation: 'REMAINDER' }] } })
  })

  it.each([
    ['a category together with a split', [percent, remainder], { changes: { categoryId: '1' } }, 'a rule cannot have both a category and a split'],
    ['applyRetroactively with a split', [percent, remainder], { applyRetroactively: true }, 'a split rule cannot be applied retroactively'],
    ['a single line', [remainder], {}, 'a split needs at least two lines'],
    ['a rule with neither pattern', [percent, remainder], { merchantPattern: undefined }, 'merchantPattern or originalPattern is required'],
    ['no remainder line', [percent, fixed], {}, 'a split needs exactly one remainder line'],
    ['two remainder lines', [percent, remainder, remainder], {}, 'a split needs exactly one remainder line'],
    ['a remainder line that is not last', [remainder, percent], {}, 'the remainder line must be last'],
    ['a fixed line without an amount', [{ allocation: 'FIXED', categoryId: '1' }, remainder], {}, 'a fixed line needs an amount and no percent'],
    ['a fixed line with a percent', [{ ...fixed, percent: 10 }, remainder], {}, 'a fixed line needs an amount and no percent'],
    ['a zero fixed amount', [{ ...fixed, amount: 0 }, remainder], {}, 'a fixed amount cannot be zero'],
    ['a percent line without a percent', [{ allocation: 'PERCENT', categoryId: '1' }, remainder], {}, 'a percent line needs a percent and no amount'],
    ['a percent line with an amount', [{ ...percent, amount: 5 }, remainder], {}, 'a percent line needs a percent and no amount'],
    ['a percent that rounds below 0.01', [{ ...percent, percent: 0.004 }, remainder], {}, 'a percent must be at least 0.01'],
    ['a remainder line with a value', [percent, { ...remainder, percent: 10 }], {}, 'the remainder line takes no amount or percent'],
    ['percents that total 100 after rounding', [percent, { ...percent, percent: 39.996 }, remainder], {}, 'percent lines must total at most 99.99'],
    ['an Uncategorized line', [percent, { ...remainder, categoryId: UNCATEGORIZED_CATEGORY_ID }], {}, 'a split line cannot be Uncategorized'],
    ['an unknown category', [{ ...percent, categoryId: 'missing' }, remainder], {}, 'category not found'],
  ] satisfies Array<[string, RuleSplitLineInput[], Partial<CreateRuleInput>, string]>)('rejects %s', (_name, split, overrides, error) => {
    const before = rules.length
    expect(create(split, overrides)).toEqual({ error })
    expect(rules).toHaveLength(before)
  })

  it('accepts percents that total 99.99', () => {
    expect(create([percent, { ...percent, percent: 39.99 }, remainder])).toHaveProperty('rule')
  })

  it('replaces the template wholesale on update and drops it when split is omitted', () => {
    const updated = updateStubRule({ id: '6', originalPattern: 'EMPLOYER', changes: {}, split: [percent, remainder] })
    expect(updated).toMatchObject({ rule: { id: '6', split: [{ allocation: 'PERCENT', percent: 60 }, { allocation: 'REMAINDER' }] } })
    expect(rules.find((rule) => rule.id === '6')?.split).toHaveLength(2)

    expect(updateStubRule({ id: '6', changes: { categoryId: '1' } })).toEqual({ error: 'merchantPattern or originalPattern is required' })
    expect(updateStubRule({ id: '6', originalPattern: 'EMPLOYER', changes: { categoryId: '1' } })).toMatchObject({ rule: { split: null, category: { id: '1' } } })
    expect(rules.find((rule) => rule.id === '6')?.split).toBeNull()
    expect(updateStubRule({ id: '6', originalPattern: 'EMPLOYER', changes: {}, split: [remainder] })).toEqual({ error: 'a split needs at least two lines' })
    expect(rules.find((rule) => rule.id === '6')?.category?.id).toBe('1')
  })

  it('removes a deleted rule from the list', () => {
    deleteStubRule('5')
    expect(rules.map((rule) => rule.id)).toEqual(['7', '6'])
  })
})
