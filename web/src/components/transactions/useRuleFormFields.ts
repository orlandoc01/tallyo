import { useRef, useState, type RefObject } from 'react'
import type { CreateRuleInput, Rule, RuleMatchInput, TransactionUpdates } from '../../types/graphql'
import { parseOptionalAmount } from '../../utils/amount'
import { EMPTY_PART_OPTIONS, ruleSplitInput, ruleSplitIssue, ruleSplitTemplateFromRule, type RuleSplitPartOptions, type RuleSplitDraft, type RuleSplitValueLine } from '../../utils/ruleSplit'

export type RuleMode = 'category' | 'split'
export type RuleRecurring = 'unchanged' | 'yes' | 'no'
export type RuleRowKey = 'merchant' | 'original' | 'amount' | 'accounts' | 'rename' | 'tags' | 'recurring' | 'hide'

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
  recurring: RuleRecurring
  priority: string
}

type RuleFormInitial = Omit<RuleFormValues, 'recurring'> & { shouldBeRecurring?: Rule['shouldBeRecurring']; split?: Rule['split'] }

const ROW_HAS_VALUE: Record<RuleRowKey, (values: RuleFormValues) => boolean> = {
  merchant: (values) => values.merchantPattern.trim() !== '',
  original: (values) => values.originalPattern.trim() !== '',
  amount: (values) => values.amountMin.trim() !== '' || values.amountMax.trim() !== '',
  accounts: (values) => values.accountIds.length > 0,
  rename: (values) => values.merchantName.trim() !== '',
  tags: (values) => values.tagIds.length > 0,
  recurring: (values) => values.recurring !== 'unchanged',
  hide: (values) => values.shouldHide,
}

const ROW_KEYS = Object.keys(ROW_HAS_VALUE) as RuleRowKey[]

function rowsWithValue(values: RuleFormValues) {
  return ROW_KEYS.filter((key) => ROW_HAS_VALUE[key](values))
}

function initialShownRows(values: RuleFormValues): ReadonlySet<RuleRowKey> {
  const keys = rowsWithValue(values)
  return new Set<RuleRowKey>(keys.length ? keys : ['merchant'])
}

function initialRecurring(shouldBeRecurring: Rule['shouldBeRecurring']): RuleRecurring {
  if (shouldBeRecurring == null) return 'unchanged'
  return shouldBeRecurring ? 'yes' : 'no'
}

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
  setRecurring: (value: RuleRecurring) => void
  shownRows: ReadonlySet<RuleRowKey>
  addRow: (key: RuleRowKey) => void
  removeRow: (key: RuleRowKey) => void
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
  const [recurring, setRecurring] = useState(() => initialRecurring(initial.shouldBeRecurring))
  const [priority, setPriority] = useState(initial.priority)
  const [addedRows, setAddedRows] = useState(() => initialShownRows({ ...initial, recurring }))
  const template = useRuleSplitTemplate(initial.split)

  const shownRows = new Set([...addedRows, ...rowsWithValue({ merchantPattern, originalPattern, amountMin, amountMax, accountIds, categoryId, merchantName, tagIds, shouldHide, recurring, priority })])

  const clearRow: Record<RuleRowKey, () => void> = {
    merchant: () => setMerchantPattern(''),
    original: () => setOriginalPattern(''),
    amount: () => { setAmountMin(''); setAmountMax('') },
    accounts: () => setAccountIds([]),
    rename: () => setMerchantName(''),
    tags: () => setTagIds([]),
    recurring: () => setRecurring('unchanged'),
    hide: () => setShouldHide(false),
  }

  function addRow(key: RuleRowKey) {
    setAddedRows((current) => new Set(current).add(key))
    if (key === 'hide') setShouldHide(true)
  }

  function removeRow(key: RuleRowKey) {
    setAddedRows((current) => new Set([...current].filter((shown) => shown !== key)))
    clearRow[key]()
  }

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
    recurring, setRecurring,
    shownRows, addRow, removeRow,
    priority, setPriority,
  }
}

export type RuleConditionValues = Pick<RuleFormValues, 'merchantPattern' | 'originalPattern' | 'amountMin' | 'amountMax' | 'accountIds'>

export function ruleConditionsFromFields(fields: RuleConditionValues): RuleMatchInput {
  const conditions: RuleMatchInput = {}
  const trimmedMerchant = fields.merchantPattern.trim()
  const trimmedOriginal = fields.originalPattern.trim()
  if (trimmedMerchant) conditions.merchantPattern = trimmedMerchant
  if (trimmedOriginal) conditions.originalPattern = trimmedOriginal
  if (fields.accountIds.length) conditions.accountIds = fields.accountIds
  const parsedMin = parseOptionalAmount(fields.amountMin)
  const parsedMax = parseOptionalAmount(fields.amountMax)
  if (parsedMin !== undefined) conditions.amountMin = parsedMin
  if (parsedMax !== undefined) conditions.amountMax = parsedMax
  return conditions
}

type SharedRuleInput = RuleMatchInput & Pick<CreateRuleInput, 'split'> & { changes: TransactionUpdates }

export function ruleInputFromFields(fields: RuleFormFieldsState): SharedRuleInput {
  const input: SharedRuleInput = { ...ruleConditionsFromFields(fields), changes: {} }
  if (fields.mode === 'split') input.split = ruleSplitInput(fields)
  else if (fields.categoryId) input.changes.categoryId = fields.categoryId
  if (fields.tagIds.length) input.changes.tagIds = fields.tagIds
  const trimmedMerchantName = fields.merchantName.trim()
  if (trimmedMerchantName) input.changes.merchantName = trimmedMerchantName
  if (fields.shouldHide) input.changes.isHidden = true
  if (fields.recurring !== 'unchanged') input.changes.isRecurring = fields.recurring === 'yes'
  return input
}

type RuleIssueFields = Pick<RuleFormFieldsState, 'merchantPattern' | 'originalPattern' | 'mode' | 'templateIssue' | 'categoryId' | 'merchantName' | 'tagIds' | 'shouldHide' | 'recurring'>

export function ruleFormIssue(fields: RuleIssueFields): string | null {
  if (!fields.merchantPattern.trim() && !fields.originalPattern.trim()) return 'Add a merchant or original name pattern.'
  if (fields.mode === 'split') return fields.templateIssue
  const hasChange = !!fields.categoryId || !!fields.merchantName.trim() || fields.tagIds.length > 0 || fields.shouldHide || fields.recurring !== 'unchanged'
  return hasChange ? null : 'Choose at least one change.'
}

export function canSubmitRule(fields: RuleIssueFields) {
  return ruleFormIssue(fields) === null
}
