import { createContext } from 'react'

export interface TransactionSelectionContextValue {
  selectedIds: Set<string>
  /** Ids known to be parts of a split, selected or not. */
  partIds: Set<string>
  isBulkMode: boolean
  toggleSelected: (id: string, isPart?: boolean) => void
  clearSelection: () => void
  enterBulkMode: () => void
  exitBulkMode: () => void
  selectAll: (ids: string[], partIds?: string[]) => void
}

export const TransactionSelectionContext = createContext<TransactionSelectionContextValue | null>(null)
