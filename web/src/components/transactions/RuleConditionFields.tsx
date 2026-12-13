import type { Account } from '../../types/graphql'
import { accountDisplayLabel } from '../../utils/accounts'
import { FilterDropdown } from '../common/FilterChip'
import { TextField } from '../common/FormControls'
import { AccountCheckboxList } from './AccountCheckboxList'
import { RuleAddMenu, type RuleRowOption } from './RuleAddMenu'
import { RuleColumn, RuleFieldRow } from './RuleFieldRow'
import { RULE_SPLIT_AMOUNT_RANGE_HINT } from './ruleSplitCopy'
import type { RuleFormFieldsState } from './useRuleFormFields'
import { useRuleRowFocus } from './useRuleRowFocus'

const CONDITION_OPTIONS: readonly RuleRowOption[] = [
  { key: 'merchant', label: 'Merchant', hint: 'Match the cleaned-up merchant name' },
  { key: 'original', label: 'Original name', hint: 'Match the text from the bank statement' },
  { key: 'amount', label: 'Amount', hint: 'Limit to a range of amounts' },
  { key: 'accounts', label: 'Accounts', hint: 'Limit to certain accounts' },
]

const MAX_NAMED_ACCOUNTS = 2

function accountsSummary(accounts: Account[], selectedIds: string[]) {
  if (selectedIds.length === 0) return 'Any account'
  const names = accounts.filter((account) => selectedIds.includes(account.id)).map(accountDisplayLabel)
  if (names.length === selectedIds.length && names.length <= MAX_NAMED_ACCOUNTS) return names.join(', ')
  return selectedIds.length === 1 ? '1 account' : `${selectedIds.length} accounts`
}

export function RuleConditionFields({ accounts, fields }: { accounts: Account[]; fields: RuleFormFieldsState }) {
  const shown = fields.shownRows
  const rows = useRuleRowFocus(fields)
  const bothNames = fields.merchantPattern.trim() !== '' && fields.originalPattern.trim() !== ''

  return (
    <RuleColumn ref={rows.columnRef} title="When a transaction matches">
      {shown.has('merchant') ? (
        <RuleFieldRow label="Merchant" remove={{ label: 'Remove merchant condition', onClick: () => rows.removeRow('merchant') }} row="merchant">
          <TextField hideLabel label="Merchant pattern" onChange={fields.setMerchantPattern} placeholder="Merchant name pattern" value={fields.merchantPattern} />
        </RuleFieldRow>
      ) : null}
      {shown.has('original') ? (
        <RuleFieldRow below={bothNames ? 'Either name matching is enough.' : null} label="Original name" remove={{ label: 'Remove original name condition', onClick: () => rows.removeRow('original') }} row="original">
          <TextField hideLabel label="Original name pattern" onChange={fields.setOriginalPattern} placeholder="Original transaction name pattern" value={fields.originalPattern} />
        </RuleFieldRow>
      ) : null}
      {shown.has('amount') ? (
        <RuleFieldRow
          below={<><p>Spending is positive. Income and refunds are negative.</p>{fields.mode === 'split' ? <p className="mt-1">{RULE_SPLIT_AMOUNT_RANGE_HINT}</p> : null}</>}
          label="Amount"
          remove={{ label: 'Remove amount condition', onClick: () => rows.removeRow('amount') }}
          row="amount"
        >
          <div className="flex items-center gap-2">
            <TextField className="min-w-0 flex-1" hideLabel label="Amount min" onChange={fields.setAmountMin} placeholder="Min" step="0.01" type="number" value={fields.amountMin} />
            <span aria-hidden className="text-xs text-text-muted">to</span>
            <TextField className="min-w-0 flex-1" hideLabel label="Amount max" onChange={fields.setAmountMax} placeholder="Max" step="0.01" type="number" value={fields.amountMax} />
          </div>
        </RuleFieldRow>
      ) : null}
      {shown.has('accounts') ? (
        <RuleFieldRow label="Accounts" remove={{ label: 'Remove accounts condition', onClick: () => rows.removeRow('accounts') }} row="accounts">
          <FilterDropdown active={fields.accountIds.length > 0} ariaLabel="Accounts" fullWidth label={<span className="min-w-0 truncate">{accountsSummary(accounts, fields.accountIds)}</span>} size="field">
            <div className="max-h-72 overflow-y-auto">
              <AccountCheckboxList accounts={accounts} onChange={(ids) => fields.setAccountIds(ids ?? [])} selectedAccountIds={fields.accountIds} showCount />
            </div>
          </FilterDropdown>
        </RuleFieldRow>
      ) : null}
      <RuleAddMenu buttonRef={rows.addButtonRef} label="Add condition" onAdd={rows.addRow} options={CONDITION_OPTIONS} shownRows={shown} />
    </RuleColumn>
  )
}
