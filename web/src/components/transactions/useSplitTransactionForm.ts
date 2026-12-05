import { useRef, useState } from 'react'
import { useMutation } from 'urql'
import { SPLIT_TRANSACTION_MUTATION } from '../../graphql/mutations'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { SplitTransactionInput, SplitTransactionPayload, Transaction } from '../../types/graphql'
import { amountToInputValue } from '../../utils/amount'
import { UNCATEGORIZED_CATEGORY_ID } from '../../utils/categoryTint'
import { formatCurrency, formatSignedCurrency } from '../../utils/currency'
import { amountBeforeChange, amountInputCents, fromCents, hasCategory, isRemainderLine, toCents } from '../../utils/splits'

export const SPLIT_EDITOR_SUBTITLE = 'Divide the transaction into parts. Each part gets its own category and shows as its own row.'

export interface SplitLine {
  key: string
  id?: string
  categoryId: string
  amount: string
  notes: string
  isRemainder: boolean
}

function categoryInputValue(transaction: Transaction) {
  return transaction.category.id === UNCATEGORIZED_CATEGORY_ID ? '' : transaction.category.id
}

function openingLines(original: Transaction, parts: Transaction[]): SplitLine[] {
  if (parts.length === 0) {
    return [{ key: 'line-0', categoryId: categoryInputValue(original), amount: amountToInputValue(original.amount), notes: '', isRemainder: false }]
  }
  return parts.map((part) => ({ key: part.id, id: part.id, categoryId: categoryInputValue(part), amount: amountToInputValue(part.amount), notes: part.notes ?? '', isRemainder: isRemainderLine(part) }))
}

function splitIssue(lines: SplitLine[], remainingCents: number, originalAmount: number) {
  if (lines.length < 2) return 'A split needs at least two parts.'
  if (lines.some((line) => amountInputCents(line.amount) === 0)) return 'Every part needs an amount other than zero.'
  if (!lines.every(hasCategory)) return 'Choose a category for each part.'
  if (remainingCents !== 0) return `The parts must add up to ${formatSignedCurrency(originalAmount)}.`
  return null
}

function bankChangeNote(original: Transaction, parts: Transaction[], lines: SplitLine[]) {
  const before = amountBeforeChange(original, parts)
  if (before === null || !lines.some((line) => line.isRemainder && !hasCategory(line))) return null
  return `The bank changed this charge from ${formatSignedCurrency(before)} to ${formatSignedCurrency(original.amount)} after it was split. The ${formatCurrency(original.amount - before)} difference is in the remainder part. Give it a category, or remove it and add the amount to another part.`
}

// `parts` comes from the by-id lookup (list rows never carry parts); empty for a new split.
export function useSplitTransactionForm({ original, parts, onSaved }: { original: Transaction; parts: Transaction[]; onSaved: () => void }) {
  const [, splitTransaction] = useMutation<{ splitTransaction: SplitTransactionPayload }, { input: SplitTransactionInput }>(SPLIT_TRANSACTION_MUTATION)
  const { error, saving, save: run } = useSaveAction()
  const [lines, setLines] = useState(() => openingLines(original, parts))
  const addedLines = useRef(0)
  const addPartRef = useRef<HTMLButtonElement>(null)

  const remainingCents = toCents(original.amount) - lines.reduce((sum, line) => sum + amountInputCents(line.amount), 0)
  const issue = splitIssue(lines, remainingCents, original.amount)

  function patchLine(key: string, changes: Partial<Pick<SplitLine, 'amount' | 'categoryId' | 'notes'>>) {
    setLines((current) => current.map((line) => line.key === key ? { ...line, ...changes } : line))
  }

  function addLine() {
    addedLines.current += 1
    const line: SplitLine = { key: `new-${addedLines.current}`, categoryId: '', amount: remainingCents === 0 ? '' : amountToInputValue(fromCents(remainingCents)), notes: '', isRemainder: false }
    setLines((current) => [...current, line])
  }

  function removeLine(key: string) {
    setLines((current) => current.length > 1 ? current.filter((line) => line.key !== key) : current)
    addPartRef.current?.focus()
  }

  async function save() {
    if (issue || saving) return
    const input: SplitTransactionInput = {
      id: original.id,
      parts: lines.map((line) => ({ ...(line.id ? { id: line.id } : {}), amount: fromCents(amountInputCents(line.amount)), categoryId: line.categoryId, notes: line.notes.trim() })),
    }
    await run(() => splitTransaction({ input }), onSaved)
  }

  return {
    addLine,
    addPartRef,
    bankChangeNote: bankChangeNote(original, parts, lines),
    canRemove: lines.length > 1,
    error,
    issue,
    lines,
    patchLine,
    remaining: fromCents(remainingCents),
    removeLine,
    save,
    saving,
    title: parts.length > 0 ? 'Edit split' : 'Split transaction',
  }
}

export type SplitTransactionForm = ReturnType<typeof useSplitTransactionForm>
