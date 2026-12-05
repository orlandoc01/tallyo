import type { Account, Category, Tag } from '../../types/graphql'
import { SectionLabel, TextField } from '../common/FormControls'
import { ScrollFadeBox } from '../common/ScrollFadeBox'
import { ToggleSettingRow } from '../common/ToggleSwitch'
import { AccountCheckboxList } from './AccountCheckboxList'
import { CategorySelect } from './CategorySelect'
import { RuleModeControl } from './RuleSplitControls'
import { RULE_SPLIT_AMOUNT_RANGE_HINT, RULE_SPLIT_NOT_RETROACTIVE, RULE_SPLIT_RULE_LEVEL_HINT } from './ruleSplitCopy'
import { RuleSplitTemplate } from './RuleSplitTemplate'
import { TagCheckboxList } from './TagCheckboxList'
import type { RuleFormFieldsState } from './useRuleFormFields'

const sectionClass = 'rounded-md border border-border p-4'
const groupLabelClass = 'text-xs text-text-muted'
const hintClass = 'text-xs text-text-3'

export function RuleRetroactiveRow({ applyRetroactively, fields, onChange }: { applyRetroactively: boolean; fields: Pick<RuleFormFieldsState, 'mode'>; onChange: (value: boolean) => void }) {
  if (fields.mode === 'split') return <p className={hintClass}>{RULE_SPLIT_NOT_RETROACTIVE}</p>
  return <ToggleSettingRow checked={applyRetroactively} onChange={onChange} title="Apply retroactively" />
}

export function RuleTemplateStatus({ fields }: { fields: Pick<RuleFormFieldsState, 'mode' | 'templateIssue'> }) {
  return <p className={fields.mode === 'split' ? 'min-h-4 text-right text-xs text-text-3' : 'sr-only'} role="status">{fields.templateIssue}</p>
}

export function RuleFormFields({
  fields,
  accounts,
  categories,
  tags,
  includePriority,
}: {
  fields: RuleFormFieldsState
  accounts: Account[]
  categories: Category[]
  tags: Tag[]
  includePriority?: boolean
}) {
  const split = fields.mode === 'split'

  return (
    <>
      <section className={sectionClass}>
        <SectionLabel as="h3">Filters</SectionLabel>
        <div className="mt-3 space-y-3">
          <TextField label="Merchant pattern" onChange={fields.setMerchantPattern} placeholder="Merchant name pattern" value={fields.merchantPattern} />
          <TextField label="Original name pattern" onChange={fields.setOriginalPattern} placeholder="Original transaction name pattern" value={fields.originalPattern} />
          <div className="grid gap-3 sm:grid-cols-2">
            <TextField label="Amount min" onChange={fields.setAmountMin} step="0.01" type="number" value={fields.amountMin} />
            <TextField label="Amount max" onChange={fields.setAmountMax} step="0.01" type="number" value={fields.amountMax} />
          </div>
          {split ? <p className={hintClass}>{RULE_SPLIT_AMOUNT_RANGE_HINT}</p> : null}
          {includePriority ? (
            <TextField label="Priority" min="0" onChange={fields.setPriority} type="number" value={fields.priority} />
          ) : null}
          <div>
            <div className={groupLabelClass}>Accounts</div>
            <ScrollFadeBox className="mt-1 max-h-56 rounded-md border border-border p-2">
              <AccountCheckboxList accounts={accounts} onChange={(ids) => fields.setAccountIds(ids ?? [])} selectedAccountIds={fields.accountIds} showCount />
            </ScrollFadeBox>
          </div>
        </div>
      </section>

      <section className={sectionClass}>
        <SectionLabel as="h3">Changes</SectionLabel>
        <div className="mt-3 space-y-3">
          <TextField label="Merchant name" onChange={fields.setMerchantName} placeholder="Replace merchant name" value={fields.merchantName} />

          <div>
            <div className={groupLabelClass}>Category</div>
            <div className="mt-1"><RuleModeControl fields={fields} /></div>
          </div>
          {split
            ? <RuleSplitTemplate categories={categories} fields={fields} tags={tags} />
            : <CategorySelect categories={categories} hideLabel label="Category" onChange={fields.setCategoryId} placeholder="Choose category" value={fields.categoryId} />}

          <div>
            <div className={groupLabelClass}>Tags</div>
            <TagCheckboxList onChange={fields.setTagIds} selectedIds={fields.tagIds} tags={tags} />
            {split ? <p className={`mt-2 ${hintClass}`}>{RULE_SPLIT_RULE_LEVEL_HINT}</p> : null}
          </div>

          <ToggleSettingRow
            checked={fields.shouldHide}
            description="Matching transactions will be hidden from reports and transaction lists."
            onChange={fields.setShouldHide}
            title="Hide matching transactions"
          />
        </div>
      </section>
    </>
  )
}
