import { useDeferredValue, useState } from 'react'
import { useQuery } from 'urql'
import { RULE_MATCH_PREVIEW_QUERY } from '../../graphql/queries'
import { usePermissions } from '../../hooks/usePermissions'
import type { RuleMatchInput, Transaction } from '../../types/graphql'
import { ruleConditionsFromFields, type RuleConditionValues } from './useRuleFormFields'

type RuleMatchTransaction = Pick<Transaction, 'id' | 'datetime' | 'merchantName' | 'originalName' | 'amount' | 'category'>

export type RuleMatches =
  | { kind: 'paused' }
  | { kind: 'loaded'; totalCount: number; transactions: RuleMatchTransaction[] }

type RuleMatchPreviewData = { ruleMatchPreview: { totalCount: number; transactions: RuleMatchTransaction[] } }

const PAUSED: RuleMatches = { kind: 'paused' }

/** The matches of the form's conditions, or null when there is nothing to show: no scope, an error, or no response yet with nothing on screen. */
export function useRuleMatchPreview(fields: RuleConditionValues): RuleMatches | null {
  const { canRead } = usePermissions()
  const canPreview = canRead('transactions')
  const input = ruleConditionsFromFields({
    merchantPattern: useDeferredValue(fields.merchantPattern),
    originalPattern: useDeferredValue(fields.originalPattern),
    amountMin: useDeferredValue(fields.amountMin),
    amountMax: useDeferredValue(fields.amountMax),
    accountIds: useDeferredValue(fields.accountIds),
  })
  const paused = !input.merchantPattern && !input.originalPattern
  const [{ data, error, fetching }] = useQuery<RuleMatchPreviewData, { input: RuleMatchInput }>({
    query: RULE_MATCH_PREVIEW_QUERY,
    variables: { input },
    pause: paused || !canPreview,
    requestPolicy: 'cache-and-network',
  })

  // urql keeps the result from before a pause, so the paused copy stays until the resumed query has answered.
  const [wasPausedShown, setPausedShown] = useState(false)
  const pausedShown = paused || (wasPausedShown && fetching)
  if (pausedShown !== wasPausedShown) setPausedShown(pausedShown)

  if (!canPreview) return null
  if (pausedShown) return PAUSED
  if (error || !data) return null
  return { kind: 'loaded', totalCount: data.ruleMatchPreview.totalCount, transactions: data.ruleMatchPreview.transactions }
}
