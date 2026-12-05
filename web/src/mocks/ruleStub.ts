import type { CreateRuleInput, Rule, RuleSplitLine, RuleSplitLineInput, UpdateRuleInput } from '../types/graphql'
import { UNCATEGORIZED_CATEGORY_ID } from '../utils/categoryTint'
import { toCents } from '../utils/splits'
import { accounts, categories, rules, tags } from './fixtures'

type RuleInput = CreateRuleInput | UpdateRuleInput
type RuleResult = { rule: Rule } | { error: string }

const MAX_PERCENT_TOTAL_BASIS_POINTS = 9999
const initialRules = [...rules]
let createdRules = 0

export function resetRuleStub() {
  rules.splice(0, rules.length, ...initialRules)
  createdRules = 0
}

function basisPoints(percent: number) {
  return Math.round(percent * 100)
}

function lineValueError(line: RuleSplitLineInput) {
  const hasAmount = line.amount != null
  const hasPercent = line.percent != null
  switch (line.allocation) {
    case 'FIXED':
      if (!hasAmount || hasPercent) return 'a fixed line needs an amount and no percent'
      return toCents(line.amount ?? 0) === 0 ? 'a fixed amount cannot be zero' : null
    case 'PERCENT':
      if (!hasPercent || hasAmount) return 'a percent line needs a percent and no amount'
      return basisPoints(line.percent ?? 0) < 1 ? 'a percent must be at least 0.01' : null
    case 'REMAINDER':
      return hasAmount || hasPercent ? 'the remainder line takes no amount or percent' : null
  }
}

function lineCategoryError(line: RuleSplitLineInput) {
  if (line.categoryId === UNCATEGORIZED_CATEGORY_ID) return 'a split line cannot be Uncategorized'
  return categories.some((category) => category.id === line.categoryId) ? null : 'category not found'
}

function firstError<T>(items: T[], check: (item: T) => string | null) {
  return items.reduce<string | null>((error, item) => error ?? check(item), null)
}

function templateError(input: RuleInput, lines: RuleSplitLineInput[]) {
  if (input.changes.categoryId != null) return 'a rule cannot have both a category and a split'
  if (input.applyRetroactively === true) return 'a split rule cannot be applied retroactively'
  if (lines.length < 2) return 'a split needs at least two lines'
  if (lines.filter((line) => line.allocation === 'REMAINDER').length !== 1) return 'a split needs exactly one remainder line'
  if (lines.at(-1)?.allocation !== 'REMAINDER') return 'the remainder line must be last'
  const lineError = firstError(lines, lineValueError) ?? firstError(lines, lineCategoryError)
  if (lineError) return lineError
  const percentTotal = lines.reduce((sum, line) => sum + (line.percent == null ? 0 : basisPoints(line.percent)), 0)
  return percentTotal > MAX_PERCENT_TOTAL_BASIS_POINTS ? 'percent lines must total at most 99.99' : null
}

function savedLine(line: RuleSplitLineInput): RuleSplitLine {
  return {
    __typename: 'RuleSplitLine',
    allocation: line.allocation,
    amount: line.allocation === 'FIXED' ? line.amount ?? null : null,
    percent: line.percent == null ? null : basisPoints(line.percent) / 100,
    category: categories.find((category) => category.id === line.categoryId) ?? categories[0],
    merchantName: line.merchantName ?? null,
    notes: line.notes ?? null,
    tags: tags.filter((tag) => line.tagIds?.includes(tag.id)),
    isHidden: line.isHidden ?? false,
  }
}

function ruleFromInput(input: RuleInput, rule: Pick<Rule, 'id' | 'priority' | 'createdAt'>): RuleResult {
  const lines = input.split ?? []
  const error = input.merchantPattern || input.originalPattern
    ? lines.length > 0 ? templateError(input, lines) : null
    : 'merchantPattern or originalPattern is required'
  if (error) return { error }
  return {
    rule: {
      __typename: 'Rule',
      id: rule.id,
      merchantPattern: input.merchantPattern ?? null,
      originalPattern: input.originalPattern ?? null,
      merchantName: input.changes.merchantName ?? null,
      category: input.changes.categoryId ? categories.find((item) => item.id === input.changes.categoryId) ?? null : null,
      tags: input.changes.tagIds ? tags.filter((tag) => input.changes.tagIds?.includes(tag.id)) : [],
      shouldHide: input.changes.isHidden ?? null,
      shouldBeRecurring: input.changes.isRecurring ?? null,
      accounts: accounts.filter((account) => input.accountIds?.includes(account.id)),
      amountMin: input.amountMin ?? null,
      amountMax: input.amountMax ?? null,
      priority: rule.priority,
      createdAt: rule.createdAt,
      split: lines.length > 0 ? lines.map(savedLine) : null,
    },
  }
}

export function createStubRule(input: CreateRuleInput): RuleResult {
  const result = ruleFromInput(input, { id: String(8 + createdRules), priority: 10, createdAt: '2026-05-21T00:00:00Z' })
  if ('error' in result) return result
  createdRules += 1
  rules.push(result.rule)
  return result
}

export function updateStubRule(input: UpdateRuleInput): RuleResult {
  const index = rules.findIndex((rule) => rule.id === input.id)
  const result = ruleFromInput(input, { id: input.id, priority: input.priority ?? 0, createdAt: rules[index]?.createdAt ?? '2026-05-01T00:00:00Z' })
  if ('error' in result) return result
  if (index >= 0) rules.splice(index, 1, result.rule)
  return result
}

export function deleteStubRule(id: string) {
  const index = rules.findIndex((rule) => rule.id === id)
  if (index >= 0) rules.splice(index, 1)
}
