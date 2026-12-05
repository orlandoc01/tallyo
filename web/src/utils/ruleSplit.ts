import type { Rule, RuleSplitLine, RuleSplitLineInput } from '../types/graphql'
import { amountToInputValue, parseOptionalAmount } from './amount'
import { amountInputCents, fromCents, hasCategory, toCents } from './splits'

export interface RuleSplitPartOptions {
  categoryId: string
  merchantName: string
  notes: string
  tagIds: string[]
  isHidden: boolean
}

export interface RuleSplitValueLine extends RuleSplitPartOptions {
  key: string
  allocation: 'PERCENT' | 'FIXED'
  value: string
}

export interface RuleSplitDraft {
  splitLines: RuleSplitValueLine[]
  restLine: RuleSplitPartOptions
}

export const EMPTY_PART_OPTIONS: RuleSplitPartOptions = { categoryId: '', merchantName: '', notes: '', tagIds: [], isHidden: false }

const FULL_AMOUNT_BASIS_POINTS = 10000

/** A typed percent in basis points: two decimals are kept and a third is rounded away. */
export function percentBasisPoints(value: string) {
  const percent = parseOptionalAmount(value)
  return percent === undefined ? 0 : Math.round(percent * 100)
}

export function percentLabel(value: string) {
  return `${percentBasisPoints(value) / 100}%`
}

function hasValue(line: RuleSplitValueLine) {
  return line.allocation === 'PERCENT' ? percentBasisPoints(line.value) > 0 : amountInputCents(line.value) !== 0
}

function percentTotal(lines: RuleSplitValueLine[]) {
  return lines.reduce((sum, line) => sum + (line.allocation === 'PERCENT' ? percentBasisPoints(line.value) : 0), 0)
}

export function hasPartOptions(part: RuleSplitPartOptions) {
  return part.merchantName.trim() !== '' || part.notes.trim() !== '' || part.tagIds.length > 0 || part.isHidden
}

export function ruleSplitIssue({ splitLines, restLine }: RuleSplitDraft) {
  if (splitLines.length === 0) return 'A split needs at least two parts. Add one above the rest.'
  if (![...splitLines, restLine].every(hasCategory)) return 'Choose a category for each part.'
  if (!splitLines.every(hasValue)) return 'Every part needs a value other than zero.'
  if (percentTotal(splitLines) >= FULL_AMOUNT_BASIS_POINTS) return 'Percent parts must total less than 100, so the rest gets something.'
  return null
}

// Same arithmetic as the server: half up on the absolute value, then the sample's sign.
function percentShareCents(sampleCents: number, basisPoints: number) {
  const share = Math.floor((Math.abs(sampleCents) * basisPoints + FULL_AMOUNT_BASIS_POINTS / 2) / FULL_AMOUNT_BASIS_POINTS)
  return sampleCents < 0 && share !== 0 ? -share : share
}

/** Each part's amount in cents for a sample transaction, in template order with the rest last. */
export function ruleSplitPreview({ splitLines }: Pick<RuleSplitDraft, 'splitLines'>, sampleCents: number) {
  const lineCents = splitLines.map((line) => line.allocation === 'PERCENT' ? percentShareCents(sampleCents, percentBasisPoints(line.value)) : amountInputCents(line.value))
  const partCents = [...lineCents, sampleCents - lineCents.reduce((sum, cents) => sum + cents, 0)]
  return { partCents, wouldSplit: partCents.filter((cents) => cents !== 0).length >= 2 }
}

/** A pasted or typed sample in cents, ignoring `$`, commas and spaces; null when it is not an amount. */
export function sampleAmountCents(sampleAmount: string) {
  const amount = parseOptionalAmount(sampleAmount.replace(/[$,\s]/g, ''))
  return amount === undefined ? null : toCents(amount)
}

function partOptionsInput(part: RuleSplitPartOptions) {
  const merchantName = part.merchantName.trim()
  const notes = part.notes.trim()
  return {
    categoryId: part.categoryId,
    ...(merchantName ? { merchantName } : {}),
    ...(notes ? { notes } : {}),
    ...(part.tagIds.length ? { tagIds: part.tagIds } : {}),
    ...(part.isHidden ? { isHidden: true } : {}),
  }
}

function valueLineInput(line: RuleSplitValueLine): RuleSplitLineInput {
  return line.allocation === 'PERCENT'
    ? { allocation: 'PERCENT', percent: percentBasisPoints(line.value) / 100, ...partOptionsInput(line) }
    : { allocation: 'FIXED', amount: fromCents(amountInputCents(line.value)), ...partOptionsInput(line) }
}

export function ruleSplitInput({ splitLines, restLine }: RuleSplitDraft): RuleSplitLineInput[] {
  return [...splitLines.map(valueLineInput), { allocation: 'REMAINDER', ...partOptionsInput(restLine) }]
}

function partOptionsFromSaved(line: RuleSplitLine): RuleSplitPartOptions {
  return { categoryId: line.category.id, merchantName: line.merchantName ?? '', notes: line.notes ?? '', tagIds: line.tags.map((tag) => tag.id), isHidden: line.isHidden }
}

export function ruleSplitTemplateFromRule(split: Rule['split']): RuleSplitDraft {
  const saved = split ?? []
  const rest = saved.find((line) => line.allocation === 'REMAINDER')
  return {
    splitLines: saved.filter((line) => line.allocation !== 'REMAINDER').map((line, index) => ({
      ...partOptionsFromSaved(line),
      key: `saved-${index}`,
      allocation: line.allocation === 'PERCENT' ? 'PERCENT' : 'FIXED',
      value: amountToInputValue(line.allocation === 'PERCENT' ? line.percent : line.amount),
    })),
    restLine: rest ? partOptionsFromSaved(rest) : EMPTY_PART_OPTIONS,
  }
}
