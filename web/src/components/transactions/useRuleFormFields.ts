import { useRef, useState, type RefObject } from 'react'
import type { CreateRuleInput, Rule, TransactionUpdates } from '../../types/graphql'
import { parseOptionalAmount } from '../../utils/amount'
import { EMPTY_PART_OPTIONS, ruleSplitInput, ruleSplitIssue, ruleSplitTemplateFromRule, type RuleSplitPartOptions, type RuleSplitDraft, type RuleSplitValueLine } from '../../utils/ruleSplit'

export type RuleMode = 'category' | 'split'

interface RuleFormValues {
  merchantPattern: string
  originalPattern: string
  amountMin: string
  amountMax: string
  accountIds: string[]
  categoryId: string
  merchantName: string
  tagIds: string[]
  shouldHide: boolean
  priority: string
}

type RuleFormInitial = RuleFormValues & { split?: Rule['split'] }

function useRuleSplitTemplate(split: Rule['split']) {
  const [mode, setMode] = useState<RuleMode>(split?.length ? 'split' : 'category')
  const [template, setTemplate] = useState(() => ruleSplitTemplateFromRule(split))
  const [sampleAmount, setSampleAmount] = useState('100.00')
  const addedLines = useRef(0)
  const addPartRef = useRef<HTMLButtonElement>(null)

  function addSplitLine() {
    addedLines.current += 1
    const line: RuleSplitValueLine = { ...EMPTY_PART_OPTIONS, key: `new-${addedLines.current}`, allocation: 'PERCENT', value: '' }
    setTemplate((current) => ({ ...current, splitLines: [...current.splitLines, line] }))
  }

  function patchSplitLine(key: string, changes: Partial<Omit<RuleSplitValueLine, 'key'>>) {
    setTemplate((current) => ({ ...current, splitLines: current.splitLines.map((line) => line.key === key ? { ...line, ...changes } : line) }))
  }

  function removeSplitLine(key: string) {
    setTemplate((current) => ({ ...current, splitLines: current.splitLines.filter((line) => line.key !== key) }))
    addPartRef.current?.focus()
  }

  function patchRestLine(changes: Partial<RuleSplitPartOptions>) {
    setTemplate((current) => ({ ...current, restLine: { ...current.restLine, ...changes } }))
  }

  return {
    ...template,
    mode, setMode,
    sampleAmount, setSampleAmount,
    addPartRef, addSplitLine, patchSplitLine, removeSplitLine, patchRestLine,
    templateIssue: mode === 'split' ? ruleSplitIssue(template) : null,
  }
}

export interface RuleFormFieldsState extends RuleFormValues, RuleSplitDraft {
  mode: RuleMode
  sampleAmount: string
  templateIssue: string | null
  setMode: (value: RuleMode) => void
  setSampleAmount: (value: string) => void
  addPartRef: RefObject<HTMLButtonElement | null>
  addSplitLine: () => void
  patchSplitLine: (key: string, changes: Partial<Omit<RuleSplitValueLine, 'key'>>) => void
  removeSplitLine: (key: string) => void
  patchRestLine: (changes: Partial<RuleSplitPartOptions>) => void
  setMerchantPattern: (value: string) => void
  setOriginalPattern: (value: string) => void
  setAmountMin: (value: string) => void
  setAmountMax: (value: string) => void
  setAccountIds: (value: string[]) => void
  setCategoryId: (value: string) => void
  setMerchantName: (value: string) => void
  setTagIds: (value: string[]) => void
  setShouldHide: (value: boolean) => void
  setPriority: (value: string) => void
}

export function useRuleFormFields(initial: RuleFormInitial): RuleFormFieldsState {
  const [merchantPattern, setMerchantPattern] = useState(initial.merchantPattern)
  const [originalPattern, setOriginalPattern] = useState(initial.originalPattern)
  const [amountMin, setAmountMin] = useState(initial.amountMin)
  const [amountMax, setAmountMax] = useState(initial.amountMax)
  const [accountIds, setAccountIds] = useState<string[]>(initial.accountIds)
  const [categoryId, setCategoryId] = useState(initial.categoryId)
  const [merchantName, setMerchantName] = useState(initial.merchantName)
  const [tagIds, setTagIds] = useState<string[]>(initial.tagIds)
  const [shouldHide, setShouldHide] = useState(initial.shouldHide)
  const [priority, setPriority] = useState(initial.priority)
  const template = useRuleSplitTemplate(initial.split)

  return {
    ...template,
    merchantPattern, setMerchantPattern,
    originalPattern, setOriginalPattern,
    amountMin, setAmountMin,
    amountMax, setAmountMax,
    accountIds, setAccountIds,
    categoryId, setCategoryId,
    merchantName, setMerchantName,
    tagIds, setTagIds,
    shouldHide, setShouldHide,
    priority, setPriority,
  }
}

// The pattern/account/amount/change fields are shared by CreateRuleInput and
// UpdateRuleInput; only set keys that the user actually filled in.
type SharedRuleInput = Pick<CreateRuleInput, 'merchantPattern' | 'originalPattern' | 'accountIds' | 'amountMin' | 'amountMax' | 'split'> & { changes: TransactionUpdates }

export function ruleInputFromFields(fields: RuleFormFieldsState): SharedRuleInput {
  const input: SharedRuleInput = { changes: {} }
  if (fields.mode === 'split') input.split = ruleSplitInput(fields)
  else if (fields.categoryId) input.changes.categoryId = fields.categoryId
  if (fields.tagIds.length) input.changes.tagIds = fields.tagIds
  const trimmedMerchantName = fields.merchantName.trim()
  if (trimmedMerchantName) input.changes.merchantName = trimmedMerchantName
  const trimmedMerchant = fields.merchantPattern.trim()
  const trimmedOriginal = fields.originalPattern.trim()
  if (trimmedMerchant) input.merchantPattern = trimmedMerchant
  if (trimmedOriginal) input.originalPattern = trimmedOriginal
  if (fields.accountIds.length) input.accountIds = fields.accountIds
  const parsedMin = parseOptionalAmount(fields.amountMin)
  const parsedMax = parseOptionalAmount(fields.amountMax)
  if (parsedMin !== undefined) input.amountMin = parsedMin
  if (parsedMax !== undefined) input.amountMax = parsedMax
  return input
}

export function canSubmitRule(fields: RuleFormFieldsState, hasRecurringAction = false) {
  if (!fields.merchantPattern.trim() && !fields.originalPattern.trim()) return false
  if (fields.mode === 'split') return fields.templateIssue === null
  return !!fields.categoryId || !!fields.merchantName.trim() || fields.tagIds.length > 0 || fields.shouldHide || hasRecurringAction
}
