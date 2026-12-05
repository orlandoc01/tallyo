import { act, renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { rules } from '../../mocks/fixtures'
import type { Rule } from '../../types/graphql'
import { canSubmitRule, ruleInputFromFields, useRuleFormFields } from './useRuleFormFields'

const [categoryRule, percentRule, fixedRule] = rules

function renderFields(rule: Rule) {
  return renderHook(() => useRuleFormFields({
    merchantPattern: rule.merchantPattern ?? '',
    originalPattern: rule.originalPattern ?? '',
    amountMin: rule.amountMin == null ? '' : String(rule.amountMin),
    amountMax: rule.amountMax == null ? '' : String(rule.amountMax),
    accountIds: [],
    categoryId: rule.category?.id ?? '',
    merchantName: rule.merchantName ?? '',
    tagIds: [],
    shouldHide: false,
    priority: String(rule.priority),
    split: rule.split,
  }))
}

describe('useRuleFormFields', () => {
  it('opens a category rule in category mode with the rest line only', () => {
    const { result } = renderFields(categoryRule)
    expect(result.current.mode).toBe('category')
    expect(result.current.splitLines).toEqual([])
    expect(result.current.sampleAmount).toBe('100.00')
    expect(result.current.templateIssue).toBeNull()
    expect(canSubmitRule(result.current)).toBe(true)
    expect(ruleInputFromFields(result.current)).toEqual({ merchantPattern: 'Target', originalPattern: 'TARGET', changes: { categoryId: '1' } })
  })

  it('opens a split rule in split mode with its lines and the rest last', () => {
    const { result } = renderFields(fixedRule)
    expect(result.current.mode).toBe('split')
    expect(result.current.splitLines.map((line) => [line.allocation, line.value])).toEqual([['FIXED', '-2400'], ['FIXED', '650']])
    expect(result.current.restLine).toMatchObject({ categoryId: '4', notes: 'Savings', tagIds: ['tag-1'], isHidden: true })
    expect(result.current.templateIssue).toBeNull()
  })

  it('keeps both sides when the mode is switched back and forth', () => {
    const { result } = renderFields(categoryRule)
    act(() => result.current.setMode('split'))
    expect(result.current.templateIssue).toBe('A split needs at least two parts. Add one above the rest.')
    expect(canSubmitRule(result.current)).toBe(false)

    act(() => result.current.addSplitLine())
    const key = result.current.splitLines[0].key
    expect(result.current.splitLines[0]).toMatchObject({ allocation: 'PERCENT', value: '', categoryId: '' })
    act(() => result.current.patchSplitLine(key, { value: '25', categoryId: '2' }))
    act(() => result.current.patchRestLine({ categoryId: '5' }))

    act(() => result.current.setMode('category'))
    expect(result.current.categoryId).toBe('1')
    expect(result.current.templateIssue).toBeNull()
    expect(ruleInputFromFields(result.current)).not.toHaveProperty('split')

    act(() => result.current.setMode('split'))
    expect(result.current.splitLines).toMatchObject([{ key, value: '25', categoryId: '2' }])
    expect(result.current.restLine.categoryId).toBe('5')
    expect(result.current.categoryId).toBe('1')
  })

  it('keeps the typed value when a line switches between percent and fixed', () => {
    const { result } = renderFields(percentRule)
    const key = result.current.splitLines[0].key
    act(() => result.current.patchSplitLine(key, { allocation: 'FIXED' }))
    expect(result.current.splitLines[0]).toMatchObject({ allocation: 'FIXED', value: '60' })
    act(() => result.current.patchSplitLine(key, { allocation: 'PERCENT' }))
    expect(result.current.splitLines[0]).toMatchObject({ allocation: 'PERCENT', value: '60' })
  })

  it('adds parts above the rest with unique keys and removes them', () => {
    const { result } = renderFields(percentRule)
    act(() => result.current.addSplitLine())
    act(() => result.current.addSplitLine())
    const keys = result.current.splitLines.map((line) => line.key)
    expect(new Set(keys).size).toBe(3)
    act(() => result.current.removeSplitLine(keys[1]))
    expect(result.current.splitLines.map((line) => line.key)).toEqual([keys[0], keys[2]])
  })

  it('builds a split input without a category, the rest last and optional keys only when set', () => {
    const { result } = renderFields(fixedRule)
    act(() => result.current.setCategoryId('1'))
    act(() => result.current.setMerchantName(' Employer '))
    act(() => result.current.setTagIds(['tag-2']))
    expect(canSubmitRule(result.current)).toBe(true)
    expect(ruleInputFromFields(result.current)).toEqual({
      merchantPattern: 'Employer Direct Deposit',
      amountMin: -1900,
      amountMax: -1700,
      changes: { merchantName: 'Employer', tagIds: ['tag-2'] },
      split: [
        { allocation: 'FIXED', amount: -2400, categoryId: '3' },
        { allocation: 'FIXED', amount: 650, categoryId: '6' },
        { allocation: 'REMAINDER', categoryId: '4', notes: 'Savings', tagIds: ['tag-1'], isHidden: true },
      ],
    })
  })

  it('accepts a split rule with no other change and rounds its percent', () => {
    const { result } = renderFields(percentRule)
    act(() => result.current.patchSplitLine(result.current.splitLines[0].key, { value: '33.336' }))
    expect(canSubmitRule(result.current)).toBe(true)
    expect(ruleInputFromFields(result.current)).toEqual({
      merchantPattern: 'Whole Foods',
      changes: {},
      split: [{ allocation: 'PERCENT', percent: 33.34, categoryId: '1' }, { allocation: 'REMAINDER', categoryId: '5' }],
    })
  })
})
