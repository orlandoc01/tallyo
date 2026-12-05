import { describe, expect, it } from 'vitest'
import { rules } from '../mocks/fixtures'
import { UNCATEGORIZED_CATEGORY_ID } from './categoryTint'
import { EMPTY_PART_OPTIONS, hasPartOptions, percentBasisPoints, percentLabel, ruleSplitInput, ruleSplitIssue, ruleSplitPreview, ruleSplitTemplateFromRule, sampleAmountCents, type RuleSplitValueLine } from './ruleSplit'
import { amountInputCents } from './splits'

function line(allocation: RuleSplitValueLine['allocation'], value: string, overrides: Partial<RuleSplitValueLine> = {}): RuleSplitValueLine {
  return { ...EMPTY_PART_OPTIONS, key: `${allocation}-${value}`, allocation, value, categoryId: '1', ...overrides }
}

const rest = { ...EMPTY_PART_OPTIONS, categoryId: '5' }

function preview(splitLines: RuleSplitValueLine[], sample: string) {
  return ruleSplitPreview({ splitLines }, amountInputCents(sample))
}

describe('ruleSplitIssue', () => {
  it('reports the first message that applies, in order', () => {
    expect(ruleSplitIssue({ splitLines: [], restLine: EMPTY_PART_OPTIONS })).toBe('A split needs at least two parts. Add one above the rest.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '', { categoryId: '' })], restLine: rest })).toBe('Choose a category for each part.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '35')], restLine: EMPTY_PART_OPTIONS })).toBe('Choose a category for each part.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '35')], restLine: { ...rest, categoryId: UNCATEGORIZED_CATEGORY_ID } })).toBe('Choose a category for each part.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '100'), line('FIXED', '')], restLine: rest })).toBe('Every part needs a value other than zero.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '60'), line('PERCENT', '40')], restLine: rest })).toBe('Percent parts must total less than 100, so the rest gets something.')
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '60'), line('PERCENT', '39.99'), line('FIXED', '-5')], restLine: rest })).toBeNull()
  })

  it('treats a percent at or below zero and a zero fixed amount as missing values', () => {
    const issue = 'Every part needs a value other than zero.'
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '0')], restLine: rest })).toBe(issue)
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '-5')], restLine: rest })).toBe(issue)
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '0.004')], restLine: rest })).toBe(issue)
    expect(ruleSplitIssue({ splitLines: [line('FIXED', '0.00')], restLine: rest })).toBe(issue)
    expect(ruleSplitIssue({ splitLines: [line('PERCENT', '99.996')], restLine: rest })).toBe('Percent parts must total less than 100, so the rest gets something.')
  })
})

describe('ruleSplitPreview', () => {
  it('rounds a percent half up and gives the half cent to the rest', () => {
    expect(preview([line('PERCENT', '45')], '12.30')).toEqual({ partCents: [554, 676], wouldSplit: true })
  })

  it('keeps fixed amounts as typed, with mixed signs', () => {
    expect(preview([line('FIXED', '-2400.00'), line('FIXED', '650.00')], '-1800.00')).toEqual({ partCents: [-240000, 65000, -5000], wouldSplit: true })
  })

  it('gives a percent the sign of a negative sample, rounding on the absolute value', () => {
    expect(preview([line('PERCENT', '45')], '-12.30')).toEqual({ partCents: [-554, -676], wouldSplit: true })
  })

  it('leaves a one-cent sample unsplit when a part computes to zero', () => {
    expect(preview([line('PERCENT', '50')], '0.01')).toEqual({ partCents: [1, 0], wouldSplit: false })
    expect(preview([line('PERCENT', '49')], '0.01')).toEqual({ partCents: [0, 1], wouldSplit: false })
    expect(preview([line('PERCENT', '49')], '-0.01')).toEqual({ partCents: [0, -1], wouldSplit: false })
  })

  it('reads a percent to two decimals and rounds a third away', () => {
    expect(percentBasisPoints('33.33')).toBe(3333)
    expect(percentBasisPoints('12.345')).toBe(1235)
    expect(percentBasisPoints('')).toBe(0)
    expect(percentBasisPoints('1.005')).toBe(100)
    expect(percentBasisPoints('0.285')).toBe(28)
    expect(percentLabel('1.005')).toBe('1%')
    expect(preview([line('PERCENT', '1.005')], '200.00').partCents).toEqual([200, 19800])
    expect(ruleSplitInput({ splitLines: [line('PERCENT', '0.285')], restLine: rest })[0]).toMatchObject({ percent: 0.28 })
    expect(percentLabel('12.345')).toBe('12.35%')
    expect(percentLabel('35')).toBe('35%')
    expect(preview([line('PERCENT', '33.33')], '100.00').partCents).toEqual([3333, 6667])
    expect(preview([line('PERCENT', '12.345')], '200.00').partCents).toEqual([2470, 17530])
  })

  it('needs two non-zero parts to split', () => {
    expect(preview([], '100.00')).toEqual({ partCents: [10000], wouldSplit: false })
    expect(preview([line('FIXED', '100')], '100.00')).toEqual({ partCents: [10000, 0], wouldSplit: false })
    expect(preview([line('FIXED', '40'), line('PERCENT', '50')], '0')).toEqual({ partCents: [4000, 0, -4000], wouldSplit: true })
    expect(amountInputCents('')).toBe(0)
    expect(amountInputCents('-')).toBe(0)
  })

  it('reads a pasted sample with a dollar sign, commas and spaces, and nothing from text that is not an amount', () => {
    expect(sampleAmountCents('1,250.00')).toBe(125000)
    expect(sampleAmountCents(' -$1,800 ')).toBe(-180000)
    expect(sampleAmountCents('0')).toBe(0)
    expect(sampleAmountCents('')).toBeNull()
    expect(sampleAmountCents('-')).toBeNull()
    expect(sampleAmountCents('about 40')).toBeNull()
  })
})

describe('ruleSplitInput', () => {
  it('sends the rest last, the rounded percent, and optional keys only when set', () => {
    const template = {
      splitLines: [
        line('PERCENT', '12.345', { merchantName: '  Whole Foods ', notes: ' weekly ', tagIds: ['tag-1'], isHidden: true }),
        line('FIXED', '-5.5', { categoryId: '3' }),
      ],
      restLine: rest,
    }
    expect(ruleSplitInput(template)).toEqual([
      { allocation: 'PERCENT', percent: 12.35, categoryId: '1', merchantName: 'Whole Foods', notes: 'weekly', tagIds: ['tag-1'], isHidden: true },
      { allocation: 'FIXED', amount: -5.5, categoryId: '3' },
      { allocation: 'REMAINDER', categoryId: '5' },
    ])
  })
})

describe('ruleSplitTemplateFromRule', () => {
  it('starts with the rest line only when the rule has no template', () => {
    expect(ruleSplitTemplateFromRule(null)).toEqual({ splitLines: [], restLine: EMPTY_PART_OPTIONS })
    expect(hasPartOptions(EMPTY_PART_OPTIONS)).toBe(false)
  })

  it('sorts the remainder last and keeps each line\'s own options', () => {
    const saved = rules.find((rule) => rule.id === '6')?.split ?? []
    const template = ruleSplitTemplateFromRule([saved[2], saved[0], saved[1]])
    expect(template.splitLines.map(({ allocation, value, categoryId }) => ({ allocation, value, categoryId }))).toEqual([
      { allocation: 'FIXED', value: '-2400', categoryId: '3' },
      { allocation: 'FIXED', value: '650', categoryId: '6' },
    ])
    expect(template.restLine).toEqual({ categoryId: '4', merchantName: '', notes: 'Savings', tagIds: ['tag-1'], isHidden: true })
    expect(hasPartOptions(template.restLine)).toBe(true)
    expect(ruleSplitInput(template).map((item) => item.allocation)).toEqual(['FIXED', 'FIXED', 'REMAINDER'])
  })
})
