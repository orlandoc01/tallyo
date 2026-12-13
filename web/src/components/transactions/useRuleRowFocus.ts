import { useRef } from 'react'
import { flushSync } from 'react-dom'
import type { RuleFormFieldsState, RuleRowKey } from './useRuleFormFields'

// The target of each move mounts in the same update, hence flushSync before focusing it.
export function useRuleRowFocus(fields: Pick<RuleFormFieldsState, 'addRow' | 'removeRow'>) {
  const columnRef = useRef<HTMLDivElement>(null)
  const addButtonRef = useRef<HTMLButtonElement>(null)

  function addRow(key: RuleRowKey) {
    flushSync(() => fields.addRow(key))
    columnRef.current?.querySelector<HTMLElement>(`[data-rule-row="${key}"] :is(input, button)`)?.focus()
  }

  function removeRow(key: RuleRowKey) {
    flushSync(() => fields.removeRow(key))
    addButtonRef.current?.focus()
  }

  return { columnRef, addButtonRef, addRow, removeRow }
}
