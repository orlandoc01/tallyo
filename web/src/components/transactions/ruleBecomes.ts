import type { Category, Tag } from '../../types/graphql'
import { formatTransactionAmount } from '../../utils/currency'
import { ruleSplitPreview } from '../../utils/ruleSplit'
import { fromCents, toCents } from '../../utils/splits'
import { RULE_SPLIT_UNSPLIT_NOTE } from './ruleSplitCopy'
import type { RuleFormFieldsState } from './useRuleFormFields'

const RECURRING_BECOMES = { unchanged: null, yes: 'Recurring', no: 'Not recurring' } as const

type RuleBecomesFields = Pick<RuleFormFieldsState, 'mode' | 'splitLines' | 'restLine' | 'categoryId' | 'merchantName' | 'tagIds' | 'recurring' | 'shouldHide'>

export function selectedTagNames(tags: Tag[], selectedIds: string[]) {
  return tags.filter((tag) => selectedIds.includes(tag.id)).map((tag) => tag.name)
}

export function ruleBecomesText(fields: RuleBecomesFields, categories: Category[], tags: Tag[], amount: number) {
  const categoryOf = (id: string) => categories.find((category) => category.id === id)
  if (fields.mode === 'split') {
    const { partCents, wouldSplit } = ruleSplitPreview(fields, toCents(amount))
    if (!wouldSplit) return RULE_SPLIT_UNSPLIT_NOTE
    return [...fields.splitLines, fields.restLine].map((part, index) => {
      const category = categoryOf(part.categoryId)
      return `${category?.emoji ?? '•'} ${part.merchantName.trim() || category?.name || 'No category'} ${formatTransactionAmount(fromCents(partCents[index]))}`
    }).join(' · ')
  }

  const category = categoryOf(fields.categoryId)
  const tagNames = selectedTagNames(tags, fields.tagIds)
  return [
    category ? `${category.emoji} ${category.name}` : null,
    fields.merchantName.trim() ? `Renamed ${fields.merchantName.trim()}` : null,
    tagNames.length ? `Tags: ${tagNames.join(', ')}` : null,
    RECURRING_BECOMES[fields.recurring],
    fields.shouldHide ? 'Hidden' : null,
  ].filter(Boolean).join(' · ')
}
