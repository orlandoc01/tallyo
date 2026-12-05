import { useState } from 'react'
import { useQuery, type RequestPolicy } from 'urql'
import { TRANSACTION_SPLIT_QUERY } from '../graphql/queries'
import type { Transaction } from '../types/graphql'

export interface TransactionLookup {
  error?: { message: string }
  fetching: boolean
  retry: () => void
}

export function useTransactionSplit(id: string | null | undefined, pause = false, requestPolicy?: RequestPolicy) {
  const paused = pause || !id
  const [{ data, error, fetching, operation, stale }, reexecute] = useQuery<{ transaction: Transaction | null }, { id: string }>({
    query: TRANSACTION_SPLIT_QUERY,
    variables: { id: id ?? '' },
    pause: paused,
    requestPolicy,
  })
  // While a request is in flight urql hands out the previous variables' result or a stale one.
  const current = !paused && !stale && !fetching && operation?.variables.id === id
  const lookup: TransactionLookup = {
    error: current ? error : undefined,
    fetching: !paused && !current,
    retry: () => reexecute({ requestPolicy: 'network-only' }),
  }
  return { lookup, transaction: current ? data?.transaction ?? undefined : undefined }
}

// `remember` hands the hook a row it cannot see yet (the one just opened or just saved).
export function useSelectedTransaction(id: string | null | undefined, loadedTransactions: Transaction[], listFetching = false) {
  const loaded = id ? loadedTransactions.find((transaction) => transaction.id === id) : undefined
  // cache-and-network: the sibling list shares this operation, and urql replays its last result (old parts included) unmarked under cache-first.
  const { lookup, transaction: fetched } = useTransactionSplit(id, Boolean(loaded) || listFetching, 'cache-and-network')
  const [remembered, remember] = useState<Transaction>()
  const [trackedId, setTrackedId] = useState(id)
  // A split original is in no list. Reached by link it leads to its first part; one that was open when it was split just closes.
  const splitOriginal = !loaded && fetched && fetched.splitParts.length > 0 ? fetched : undefined
  const latest = splitOriginal ? undefined : loaded ?? fetched
  // A row remembered for another id is either left over (dropped when the id changes) or handed in ahead of the id change (kept).
  if (trackedId !== id) {
    setTrackedId(id)
    if (remembered && remembered.id !== id) remember(undefined)
  } else if (latest && latest !== remembered && (!remembered || remembered.id === id)) {
    remember(latest)
  } else if (splitOriginal && remembered?.id === id && remembered !== splitOriginal) {
    remember(splitOriginal)
  }

  // Only a by-id answer carries parts, so a remembered row with parts is an original this hook saw get split.
  const knownSplit = remembered?.splitParts?.length ? remembered : undefined
  const unanswered = listFetching || lookup.fetching || lookup.error !== undefined
  // A row handed in for another id is being opened: the id follows once the navigation commits.
  const standIn = remembered && remembered !== knownSplit && (unanswered || remembered.id !== id) ? remembered : undefined
  const firstPart = splitOriginal && remembered?.id !== id ? splitOriginal.splitParts[0] : undefined
  const transaction = splitOriginal ? undefined : latest ?? standIn
  return { firstPart, pending: !transaction && !firstPart && !listFetching && unanswered ? lookup : undefined, remember, transaction }
}
