import clsx from 'clsx'
import { useState } from 'react'
import type { Category, Tag } from '../../types/graphql'
import { formatTransactionAmount, transactionAmountClassName } from '../../utils/currency'
import { formatDatetimeAsLocalDate } from '../../utils/dates'
import { transactionMerchant } from '../../utils/splits'
import { ruleBecomesText } from './ruleBecomes'
import type { RuleFormFieldsState } from './useRuleFormFields'
import { useRuleMatchPreview, type RuleMatches } from './useRuleMatchPreview'

function matchSummary(matches: RuleMatches) {
  if (matches.kind === 'paused') return 'Add a condition to see what matches'
  if (matches.totalCount === 0) return 'No recent transactions match'
  return matches.totalCount === 1 ? '1 recent transaction matches' : `${matches.totalCount} recent transactions match`
}

function matchDotClass(matches: RuleMatches) {
  if (matches.kind === 'paused') return 'bg-border-strong'
  return matches.totalCount > 0 ? 'bg-accent' : 'bg-[var(--tint-amber-text)]'
}

const SUMMARY_CLASS = 'flex w-full items-center gap-2.5 py-3 text-left text-[13px] text-text-1'

export function RuleMatchesLine({ categories, fields, tags }: { categories: Category[]; fields: RuleFormFieldsState; tags: Tag[] }) {
  const matches = useRuleMatchPreview(fields)
  const [open, setOpen] = useState(false)
  if (!matches) return null
  const transactions = matches.kind === 'loaded' ? matches.transactions : []
  const moreCount = matches.kind === 'loaded' ? matches.totalCount - transactions.length : 0
  const expanded = open && transactions.length > 0
  const summary = (
    <>
      <span aria-hidden className={clsx('h-2 w-2 shrink-0 rounded-full', matchDotClass(matches))} />
      <span className="min-w-0 flex-1">{matchSummary(matches)}</span>
    </>
  )

  return (
    <div className="border-t border-border">
      {transactions.length > 0 ? (
        <button aria-expanded={expanded} className={SUMMARY_CLASS} onClick={() => setOpen(!open)} type="button">
          {summary}
          <span className="shrink-0 text-xs font-medium text-accent">{expanded ? 'Hide' : 'Show'}</span>
        </button>
      ) : <p className={SUMMARY_CLASS}>{summary}</p>}
      {expanded ? (
        <ul className="pb-3 pl-[18px]">
          {transactions.map((transaction) => {
            const becomes = ruleBecomesText(fields, categories, tags, transaction.amount)
            return (
              <li className="grid items-baseline gap-x-2.5 py-1 text-[13px] [grid-template-columns:88px_minmax(0,1fr)_auto]" key={transaction.id}>
                <span className="text-xs text-text-3">{formatDatetimeAsLocalDate(transaction.datetime)}</span>
                <span className="truncate text-text-1">{transactionMerchant(transaction)}</span>
                <span className={clsx('tabular-nums', transactionAmountClassName(transaction.amount))}>{formatTransactionAmount(transaction.amount)}</span>
                {becomes ? <span className="col-span-2 col-start-2 text-xs text-text-2">{becomes}</span> : null}
              </li>
            )
          })}
          {moreCount > 0 ? <li className="pt-1 text-xs text-text-3">and {moreCount} more</li> : null}
        </ul>
      ) : null}
    </div>
  )
}
