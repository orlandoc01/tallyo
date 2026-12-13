import { useRef } from 'react'
import { flushSync } from 'react-dom'
import type { Category, Tag } from '../../types/graphql'
import { toggleSelectedIds } from '../../utils/selection'
import { Button } from '../common/Button'
import { FilterDropdown, FilterOptionRow } from '../common/FilterChip'
import { TextField } from '../common/FormControls'
import { SegmentedControl } from '../common/SegmentedControl'
import { ToggleSwitch } from '../common/ToggleSwitch'
import { CategorySelect } from './CategorySelect'
import { RuleAddMenu, type RuleRowOption } from './RuleAddMenu'
import { selectedTagNames } from './ruleBecomes'
import { RuleColumn, RuleFieldRow, ruleHintClass } from './RuleFieldRow'
import { RULE_SPLIT_RULE_LEVEL_HINT } from './ruleSplitCopy'
import { RuleSplitTemplate } from './RuleSplitTemplate'
import type { RuleFormFieldsState, RuleMode, RuleRecurring } from './useRuleFormFields'
import { useRuleRowFocus } from './useRuleRowFocus'

const CHANGE_OPTIONS: readonly RuleRowOption[] = [
  { key: 'rename', label: 'Rename merchant', hint: 'Replace the merchant name' },
  { key: 'tags', label: 'Add tags', hint: 'Tag every matching transaction' },
  { key: 'recurring', label: 'Recurring', hint: 'Mark matches as recurring or not' },
  { key: 'hide', label: 'Hide', hint: 'Keep matches out of reports and lists' },
]

const RECURRING_OPTIONS: ReadonlyArray<{ label: string; value: RuleRecurring }> = [
  { label: 'No change', value: 'unchanged' },
  { label: 'Yes', value: 'yes' },
  { label: 'No', value: 'no' },
]

function CategoryOrSplit({ categories, fields, tags }: { categories: Category[]; fields: RuleFormFieldsState; tags: Tag[] }) {
  const modeButtonRef = useRef<HTMLButtonElement>(null)

  // Each mode renders its own button; the one for the new mode takes the focus.
  function switchMode(mode: RuleMode) {
    flushSync(() => fields.setMode(mode))
    modeButtonRef.current?.focus()
  }

  if (fields.mode === 'split') {
    return (
      <div>
        <div className="flex items-center justify-between gap-3">
          <span className="text-[13px] text-text-2">Split across categories</span>
          <Button className="-mr-2.5" onClick={() => switchMode('category')} ref={modeButtonRef} size="sm" variant="ghost-accent">Use one category</Button>
        </div>
        <div className="mt-2"><RuleSplitTemplate categories={categories} fields={fields} tags={tags} /></div>
      </div>
    )
  }

  return (
    <RuleFieldRow below={<Button className="-ml-2.5" onClick={() => switchMode('split')} ref={modeButtonRef} size="sm" variant="ghost-accent">Split across categories</Button>} label="Category">
      <CategorySelect categories={categories} hideLabel label="Category" onChange={fields.setCategoryId} placeholder="Choose category" value={fields.categoryId} />
    </RuleFieldRow>
  )
}

export function RuleChangeFields({ categories, fields, tags }: { categories: Category[]; fields: RuleFormFieldsState; tags: Tag[] }) {
  const shown = fields.shownRows
  const rows = useRuleRowFocus(fields)
  const tagNames = selectedTagNames(tags, fields.tagIds)

  return (
    <RuleColumn className="border-l border-border pl-6" ref={rows.columnRef} title="Then make these changes">
      <CategoryOrSplit categories={categories} fields={fields} tags={tags} />
      {shown.has('rename') ? (
        <RuleFieldRow label="Rename to" remove={{ label: 'Remove rename', onClick: () => rows.removeRow('rename') }} row="rename">
          <TextField hideLabel label="Merchant name" onChange={fields.setMerchantName} placeholder="New merchant name" value={fields.merchantName} />
        </RuleFieldRow>
      ) : null}
      {shown.has('tags') ? (
        <RuleFieldRow label="Tags" remove={{ label: 'Remove tags', onClick: () => rows.removeRow('tags') }} row="tags">
          <FilterDropdown active={tagNames.length > 0} ariaLabel="Tags" fullWidth label={<span className="min-w-0 truncate">{tagNames.length ? tagNames.join(', ') : 'Choose tags'}</span>} size="field">
            <div className="max-h-72 overflow-y-auto">
              {tags.map((tag) => (
                <FilterOptionRow
                  key={tag.id}
                  label={tag.name}
                  leading={<span aria-hidden className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ backgroundColor: tag.color }} />}
                  onToggle={() => fields.setTagIds(toggleSelectedIds(fields.tagIds, [tag.id]))}
                  selected={fields.tagIds.includes(tag.id)}
                />
              ))}
              {tags.length === 0 ? <p className="px-2 py-1 text-[13px] text-text-muted">No tags yet.</p> : null}
            </div>
          </FilterDropdown>
        </RuleFieldRow>
      ) : null}
      {shown.has('tags') && fields.mode === 'split' ? <p className={ruleHintClass}>{RULE_SPLIT_RULE_LEVEL_HINT}</p> : null}
      {shown.has('recurring') ? (
        <RuleFieldRow label="Recurring" remove={{ label: 'Remove recurring', onClick: () => rows.removeRow('recurring') }} row="recurring">
          <SegmentedControl ariaLabel="Recurring" onChange={fields.setRecurring} options={RECURRING_OPTIONS} value={fields.recurring} />
        </RuleFieldRow>
      ) : null}
      {shown.has('hide') ? (
        <RuleFieldRow label="Hide" remove={{ label: 'Remove hide', onClick: () => rows.removeRow('hide') }} row="hide">
          <div className="flex items-center gap-2.5">
            <ToggleSwitch checked={fields.shouldHide} label="Hide matching transactions" onChange={fields.setShouldHide} />
            <span className={ruleHintClass}>From reports and transaction lists</span>
          </div>
        </RuleFieldRow>
      ) : null}
      <RuleAddMenu buttonRef={rows.addButtonRef} label="Add change" onAdd={rows.addRow} options={CHANGE_OPTIONS} shownRows={shown} />
    </RuleColumn>
  )
}
