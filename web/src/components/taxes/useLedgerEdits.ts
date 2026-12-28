import { useEffect, useRef, useState } from 'react'
import type { MutationPromise } from './taxLedgerRows'

/** Only the fields the user touched; untouched ones keep following the live data. */
export interface EditDraft {
  label?: string
  select?: string
  cells: Array<string | undefined>
}

export interface LedgerEditing {
  /** Identity of the data the rows were built from; an edited row unlocks once it changes after the save. */
  dataVersion: unknown
  /** Distinguishes this ledger's rows from another ledger's in the lifted error state. */
  scope: string
  /** Prefixed to error messages when several ledgers show the same row labels. */
  label?: string
  /** Held above the ledger so a failed save is still reported after the ledger unmounts; null clears that row's entry. */
  onError: (source: string, message: string | null) => void
}

interface Commit {
  /** Set once the mutation succeeded: the data the row was showing at that moment. */
  settledOn?: unknown
}

export function without<T>(record: Record<string, T>, key: string) {
  return Object.fromEntries(Object.entries(record).filter(([candidate]) => candidate !== key))
}

/** Tracks inline-edit commits per row key: the lock while a save is in flight and the draft of a failed one. */
export function useLedgerEdits(editing: LedgerEditing | undefined) {
  const dataVersion = editing?.dataVersion
  const [commits, setCommits] = useState<Record<string, Commit>>({})
  const [failedDrafts, setFailedDrafts] = useState<Record<string, EditDraft>>({})
  const latestVersion = useRef(dataVersion)
  const inFlight = useRef(new Set<string>())
  useEffect(() => { latestVersion.current = dataVersion }, [dataVersion])

  function isLocked(key: string) {
    return key in commits && (!('settledOn' in commits[key]) || commits[key].settledOn === dataVersion)
  }

  function discardDraft(key: string) {
    setFailedDrafts((current) => without(current, key))
  }

  function reportError(key: string, message: string | null) {
    editing?.onError(`${editing.scope}/${key}`, message !== null && editing.label ? `${editing.label} · ${message}` : message)
  }

  function forget(key: string) {
    discardDraft(key)
    reportError(key, null)
  }

  // A save still in flight for a removed row must not bring its draft or alert back when it fails.
  function forgetRemoved(key: string) {
    inFlight.current.delete(key)
    forget(key)
  }

  function commit(row: { key: string; label: string }, mutation: MutationPromise, failed?: { draft: EditDraft; reopen: () => void }) {
    forget(row.key)
    inFlight.current.add(row.key)
    setCommits((current) => ({ ...current, [row.key]: {} }))
    void mutation
      .then((result) => result.error?.message ?? null, (reason: unknown) => reason instanceof Error ? reason.message : 'An error occurred')
      .then((message) => {
        const removed = !inFlight.current.delete(row.key)
        if (message === null) {
          const settledOn = latestVersion.current
          setCommits((current) => ({ ...current, [row.key]: { settledOn } }))
          return
        }
        setCommits((current) => without(current, row.key))
        if (removed) return
        reportError(row.key, `${row.label}: ${message}`)
        if (!failed) return
        setFailedDrafts((current) => ({ ...current, [row.key]: failed.draft }))
        failed.reopen()
      })
  }

  return { clearError: (key: string) => reportError(key, null), isLocked, failedDrafts, discardDraft, forgetRemoved, commit }
}
