import { MoreHorizontal, Plus } from 'lucide-react'
import { useState } from 'react'
import type { Category, Tag } from '../../types/graphql'
import { hasPartOptions, type RuleSplitPartOptions } from '../../utils/ruleSplit'
import { Button, IconButton } from '../common/Button'
import { TextField } from '../common/FormControls'
import { RemoveButton } from '../common/RemoveButton'
import { ToggleSwitch } from '../common/ToggleSwitch'
import { CategorySelect } from './CategorySelect'
import { OptionsIndicator, RuleSplitValueField } from './RuleSplitControls'
import { ONLY_RULE_TAGS, partName, REST_OF_AMOUNT, RULE_SPLIT_TEMPLATE_HINT } from './ruleSplitCopy'
import { RuleSplitPreview } from './RuleSplitPreview'
import { TagCheckboxList } from './TagCheckboxList'
import type { RuleFormFieldsState } from './useRuleFormFields'

const LINE_GRID = 'grid items-end gap-2 [grid-template-columns:minmax(0,1fr)_184px_28px_28px]'
const REST_KEY = 'rest'

function PartOptionsPanel({ name, onChange, part, tags }: {
  name: string
  onChange: (changes: Partial<RuleSplitPartOptions>) => void
  part: RuleSplitPartOptions
  tags: Tag[]
}) {
  return (
    <div aria-label={`Options for ${name}`} className="grid gap-3 rounded-md border border-border bg-surface-2 p-3 sm:grid-cols-2" role="group">
      <TextField ariaLabel={`Merchant name for ${name}`} label="Merchant name" onChange={(merchantName) => onChange({ merchantName })} placeholder="Same as the rule" value={part.merchantName} />
      <TextField ariaLabel={`Note for ${name}`} label="Note" onChange={(notes) => onChange({ notes })} placeholder="Optional" value={part.notes} />
      <div>
        <div className="flex items-baseline justify-between gap-2 text-xs text-text-muted">
          <span>Tags</span>
          {part.tagIds.length === 0 ? <span className="text-text-faint">{ONLY_RULE_TAGS}</span> : null}
        </div>
        <TagCheckboxList onChange={(tagIds) => onChange({ tagIds })} selectedIds={part.tagIds} tags={tags} />
      </div>
      <div className="flex items-center justify-between gap-3 self-start pt-5 text-[13px] text-text-1">
        <span>Hide this part</span>
        <ToggleSwitch checked={part.isHidden} label={`Hide ${name}`} onChange={(isHidden) => onChange({ isHidden })} />
      </div>
    </div>
  )
}

function OptionsButton({ expanded, name, onClick, part }: { expanded: boolean; name: string; onClick: () => void; part: RuleSplitPartOptions }) {
  return (
    <OptionsIndicator active={hasPartOptions(part)} className="mb-0.5">
      <IconButton ariaLabel={`More options for ${name}`} expanded={expanded} onClick={onClick} pressed={expanded} size="xs" title="Merchant name, note, tags, hide">
        <MoreHorizontal aria-hidden className="h-3.5 w-3.5" />
      </IconButton>
    </OptionsIndicator>
  )
}

export function RuleSplitTemplate({ categories, fields, tags }: { categories: Category[]; fields: RuleFormFieldsState; tags: Tag[] }) {
  const [openOptions, setOpenOptions] = useState<string | null>(null)
  const toggleOptions = (key: string) => () => setOpenOptions((current) => current === key ? null : key)

  return (
    <div className="space-y-3">
      <div className="space-y-2">
        <div aria-hidden className={`${LINE_GRID} text-xs text-text-muted`}>
          <span>Part</span>
          <span>Amount</span>
        </div>
        {fields.splitLines.map((line, index) => {
          const name = partName(index + 1)
          return (
            <div className="space-y-2" key={line.key}>
              <div className={LINE_GRID}>
                <CategorySelect categories={categories} hideLabel label={`Category for ${name}`} onChange={(categoryId) => fields.patchSplitLine(line.key, { categoryId })} placeholder="Choose category" value={line.categoryId} />
                <RuleSplitValueField line={line} name={name} onChange={(changes) => fields.patchSplitLine(line.key, changes)} />
                <OptionsButton expanded={openOptions === line.key} name={name} onClick={toggleOptions(line.key)} part={line} />
                <RemoveButton className="mb-[5px] justify-self-center" label={`Remove ${name}`} onClick={() => fields.removeSplitLine(line.key)} />
              </div>
              {openOptions === line.key ? <PartOptionsPanel name={name} onChange={(changes) => fields.patchSplitLine(line.key, changes)} part={line} tags={tags} /> : null}
            </div>
          )
        })}
        <div className={LINE_GRID}>
          <CategorySelect categories={categories} hideLabel label={`Category for ${partName(null)}`} onChange={(categoryId) => fields.patchRestLine({ categoryId })} placeholder="Choose category" value={fields.restLine.categoryId} />
          <div className="flex h-9 items-center rounded-md border border-dashed border-border-strong px-3 text-[13px] text-text-muted lg:h-8">{REST_OF_AMOUNT}</div>
          <OptionsButton expanded={openOptions === REST_KEY} name={partName(null)} onClick={toggleOptions(REST_KEY)} part={fields.restLine} />
        </div>
        {openOptions === REST_KEY ? <PartOptionsPanel name={partName(null)} onChange={fields.patchRestLine} part={fields.restLine} tags={tags} /> : null}
        <Button onClick={fields.addSplitLine} ref={fields.addPartRef} size="sm" variant="ghost-accent"><Plus aria-hidden className="h-3.5 w-3.5" />Add part</Button>
      </div>
      <p className="text-xs text-text-3">{RULE_SPLIT_TEMPLATE_HINT}</p>
      <RuleSplitPreview categories={categories} fields={fields} />
    </div>
  )
}
