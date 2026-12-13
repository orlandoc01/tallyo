import type { ReactNode } from 'react'
import type { Account, Category, Tag } from '../../types/graphql'
import { TextField } from '../common/FormControls'
import { ToggleSwitch } from '../common/ToggleSwitch'
import { RuleChangeFields } from './RuleChangeFields'
import { RuleConditionFields } from './RuleConditionFields'
import { ruleHintClass } from './RuleFieldRow'
import { RuleMatchesLine } from './RuleMatchesLine'
import { RULE_SPLIT_NOT_RETROACTIVE } from './ruleSplitCopy'
import type { RuleFormFieldsState } from './useRuleFormFields'

function RuleOptionsRow({ applyRetroactively, fields, includePriority, onApplyRetroactivelyChange }: {
  applyRetroactively: boolean
  fields: RuleFormFieldsState
  includePriority: boolean
  onApplyRetroactivelyChange: (value: boolean) => void
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2.5 border-t border-border pt-3">
      {fields.mode === 'split' ? <p className={`min-w-0 flex-1 basis-80 ${ruleHintClass}`}>{RULE_SPLIT_NOT_RETROACTIVE}</p> : (
        <div className="flex items-center gap-2.5 text-[13px] text-text-1">
          <ToggleSwitch checked={applyRetroactively} label="Apply retroactively" onChange={onApplyRetroactivelyChange} />
          <span aria-hidden>Apply retroactively</span>
        </div>
      )}
      {includePriority ? (
        <div className="ml-auto flex items-center gap-2 text-[13px] text-text-2">
          <span aria-hidden>Priority</span>
          <TextField className="w-14" controlClassName="text-right" hideLabel label="Priority" min="0" onChange={fields.setPriority} type="number" value={fields.priority} />
        </div>
      ) : null}
    </div>
  )
}

export function RuleFormFields({
  fields,
  accounts,
  applyRetroactively,
  categories,
  tags,
  includePriority = false,
  onApplyRetroactivelyChange,
}: {
  fields: RuleFormFieldsState
  accounts: Account[]
  applyRetroactively: boolean
  categories: Category[]
  tags: Tag[]
  includePriority?: boolean
  onApplyRetroactivelyChange: (value: boolean) => void
}) {
  return (
    <>
      <div className="grid grid-cols-2 gap-x-6">
        <RuleConditionFields accounts={accounts} fields={fields} />
        <RuleChangeFields categories={categories} fields={fields} tags={tags} />
      </div>
      <RuleOptionsRow applyRetroactively={applyRetroactively} fields={fields} includePriority={includePriority} onApplyRetroactivelyChange={onApplyRetroactivelyChange} />
      <RuleMatchesLine categories={categories} fields={fields} tags={tags} />
    </>
  )
}

export function RuleFormFooter({ children, danger, issue }: { children: ReactNode; danger?: ReactNode; issue: string | null }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
      {danger}
      <div className="ml-auto flex flex-wrap items-center justify-end gap-3">
        <p className={ruleHintClass} role="status">{issue}</p>
        {children}
      </div>
    </div>
  )
}
