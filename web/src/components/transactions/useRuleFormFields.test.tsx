import { act, renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { rules } from '../../mocks/fixtures'
import type { Rule } from '../../types/graphql'
import { canSubmitRule, ruleFormIssue, ruleInputFromFields, useRuleFormFields } from './useRuleFormFields'

const [categoryRule, percentRule, fixedRule] = rules

const BLANK_RULE: Rule = { ...categoryRule, merchantPattern: null, originalPattern: null, category: null }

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
    shouldHide: rule.shouldHide ?? false,
    shouldBeRecurring: rule.shouldBeRecurring,
    priority: String(rule.priority),
    split: rule.split,
  }))
}

function shownRows(fields: { shownRows: ReadonlySet<string> }) {
  return [...fields.shownRows].sort()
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

  it('reports the first reason a rule cannot be saved, and canSubmitRule agrees', () => {
    const { result } = renderFields(BLANK_RULE)
    expect(ruleFormIssue(result.current)).toBe('Add a merchant or original name pattern.')
    expect(canSubmitRule(result.current)).toBe(false)

    act(() => result.current.setMode('split'))
    expect(ruleFormIssue(result.current)).toBe('Add a merchant or original name pattern.')
    act(() => result.current.setOriginalPattern(' TARGET '))
    expect(ruleFormIssue(result.current)).toBe('A split needs at least two parts. Add one above the rest.')
    expect(canSubmitRule(result.current)).toBe(false)

    act(() => result.current.setMode('category'))
    expect(ruleFormIssue(result.current)).toBe('Choose at least one change.')
    expect(canSubmitRule(result.current)).toBe(false)

    act(() => result.current.setCategoryId('1'))
    expect(ruleFormIssue(result.current)).toBeNull()
    expect(canSubmitRule(result.current)).toBe(true)
  })

  it('opens a blank rule with the Merchant row only', () => {
    const { result } = renderFields(BLANK_RULE)
    expect(shownRows(result.current)).toEqual(['merchant'])
  })

  it('opens a rule with the rows it has values for and no others', () => {
    expect(shownRows(renderFields(categoryRule).result.current)).toEqual(['merchant', 'original'])
    expect(shownRows(renderFields(fixedRule).result.current)).toEqual(['amount', 'merchant'])
    expect(shownRows(renderFields({ ...BLANK_RULE, originalPattern: 'TARGET', merchantName: 'Target', shouldHide: true, shouldBeRecurring: false }).result.current))
      .toEqual(['hide', 'original', 'recurring', 'rename'])
  })

  it('shows the row of a value set after open, for as long as it has the value', () => {
    const { result } = renderFields(categoryRule)
    act(() => result.current.setAmountMin('5'))
    act(() => result.current.setTagIds(['tag-1']))
    expect(shownRows(result.current)).toEqual(['amount', 'merchant', 'original', 'tags'])

    act(() => result.current.removeRow('amount'))
    expect(shownRows(result.current)).toEqual(['merchant', 'original', 'tags'])
    expect(result.current.amountMin).toBe('')
  })

  it('keeps a row whose field is emptied, and clears the field when the row is removed', () => {
    const { result } = renderFields(fixedRule)
    act(() => result.current.setMerchantPattern(''))
    act(() => result.current.setAmountMin(''))
    act(() => result.current.setAmountMax(''))
    expect(shownRows(result.current)).toEqual(['amount', 'merchant'])

    act(() => result.current.setAmountMax('-1700'))
    act(() => result.current.removeRow('amount'))
    expect(shownRows(result.current)).toEqual(['merchant'])
    expect([result.current.amountMin, result.current.amountMax]).toEqual(['', ''])

    act(() => result.current.removeRow('merchant'))
    expect(shownRows(result.current)).toEqual([])
    expect(ruleFormIssue(result.current)).toBe('Add a merchant or original name pattern.')
  })

  it('shows an added row, turns Hide on when it is added and off when it is removed', () => {
    const { result } = renderFields(categoryRule)
    act(() => result.current.addRow('tags'))
    act(() => result.current.addRow('hide'))
    expect(shownRows(result.current)).toEqual(['hide', 'merchant', 'original', 'tags'])
    expect(result.current.shouldHide).toBe(true)
    expect(ruleInputFromFields(result.current).changes).toEqual({ categoryId: '1', isHidden: true })

    act(() => result.current.setTagIds(['tag-1']))
    act(() => result.current.removeRow('tags'))
    act(() => result.current.removeRow('hide'))
    expect(result.current.tagIds).toEqual([])
    expect(result.current.shouldHide).toBe(false)
    expect(ruleInputFromFields(result.current).changes).toEqual({ categoryId: '1' })
  })

  it('maps Recurring to changes.isRecurring and counts it as a change', () => {
    const { result } = renderFields({ ...categoryRule, category: null })
    expect(result.current.recurring).toBe('unchanged')
    expect(canSubmitRule(result.current)).toBe(false)
    expect(ruleInputFromFields(result.current).changes).toEqual({})

    act(() => result.current.setRecurring('no'))
    expect(canSubmitRule(result.current)).toBe(true)
    expect(ruleInputFromFields(result.current).changes).toEqual({ isRecurring: false })
    act(() => result.current.setRecurring('yes'))
    expect(ruleInputFromFields(result.current).changes).toEqual({ isRecurring: true })

    act(() => result.current.removeRow('recurring'))
    expect(ruleInputFromFields(result.current).changes).toEqual({})
    expect(renderFields({ ...categoryRule, shouldBeRecurring: true }).result.current.recurring).toBe('yes')
  })
})
