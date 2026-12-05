import { Plus } from 'lucide-react'
import { useState } from 'react'
import type { Category, Tag } from '../../types/graphql'
import { hasPartOptions, type RuleSplitPartOptions, type RuleSplitValueLine } from '../../utils/ruleSplit'
import { Button } from '../common/Button'
import { TextField } from '../common/FormControls'
import { RemoveButton } from '../common/RemoveButton'
import { SheetAccordionRow, SheetStaticRow } from '../common/SheetRows'
import { ToggleSwitch } from '../common/ToggleSwitch'
import { useSheetSections } from '../common/useSheetSections'
import { CategoryPickList } from './CategoryPickList'
import { OptionsIndicator, RuleSplitValueField } from './RuleSplitControls'
import { ONLY_RULE_TAGS, partName, REST_OF_AMOUNT, RULE_SPLIT_SUBTITLE, RULE_SPLIT_TEMPLATE_HINT } from './ruleSplitCopy'
import { RuleSplitPreview } from './RuleSplitPreview'
import { SheetCategoryTrigger } from './SheetCategoryTrigger'
import { TagPickList } from './TagPickList'
import type { RuleFormFieldsState } from './useRuleFormFields'

const REST_KEY = 'rest'

interface SheetPart {
  key: string
  line: RuleSplitValueLine | null
  number: number | null
  part: RuleSplitPartOptions
  patch: (changes: Partial<RuleSplitPartOptions>) => void
}

function PartOptions({ name, onChange, part, tags }: { name: string; onChange: (changes: Partial<RuleSplitPartOptions>) => void; part: RuleSplitPartOptions; tags: Tag[] }) {
  const [tagsOpen, setTagsOpen] = useState(false)
  const tagNames = tags.filter((tag) => part.tagIds.includes(tag.id)).map((tag) => tag.name)
  return (
    <div aria-label={`Options for ${name}`} className="mt-2 rounded-md border border-border px-3 pt-3" role="group">
      <TextField hideLabel label={`Merchant name for ${name}`} onChange={(merchantName) => onChange({ merchantName })} placeholder="Merchant name (same as the rule)" value={part.merchantName} variant="sheet" />
      <TextField className="my-2" hideLabel label={`Note for ${name}`} onChange={(notes) => onChange({ notes })} placeholder="Note (optional)" value={part.notes} variant="sheet" />
      <SheetAccordionRow expanded={tagsOpen} label="Tags" onToggle={() => setTagsOpen((open) => !open)} summary={tagNames.length ? tagNames.join(', ') : ONLY_RULE_TAGS}>
        <TagPickList onChange={(tagIds) => onChange({ tagIds })} selectedIds={part.tagIds} tags={tags} />
      </SheetAccordionRow>
      <SheetStaticRow label="Hide this part" value={<ToggleSwitch checked={part.isHidden} label={`Hide ${name}`} onChange={(isHidden) => onChange({ isHidden })} size="lg" />} />
    </div>
  )
}

export function RuleSheetSplit({ categories, fields, tags }: { categories: Category[]; fields: RuleFormFieldsState; tags: Tag[] }) {
  const { open: openCategory, pickOne, toggle } = useSheetSections<string>()
  const [openOptions, setOpenOptions] = useState<string | null>(null)
  const parts: SheetPart[] = [
    ...fields.splitLines.map((line, index) => ({ key: line.key, line, number: index + 1, part: line, patch: (changes: Partial<RuleSplitPartOptions>) => fields.patchSplitLine(line.key, changes) })),
    { key: REST_KEY, line: null, number: null, part: fields.restLine, patch: fields.patchRestLine },
  ]

  return (
    <>
      <p className="pb-3 text-xs text-text-muted">{RULE_SPLIT_SUBTITLE}</p>
      {parts.map(({ key, line, number, part, patch }) => {
        const name = partName(number)
        const optionsOpen = openOptions === key
        return (
          <div className="space-y-2 border-t border-border py-3" key={key}>
            <div className="flex items-center gap-2 text-xs text-text-muted">
              <span>{number === null ? REST_OF_AMOUNT : `Part ${number}`}</span>
              <OptionsIndicator active={hasPartOptions(part)} className="ml-auto">
                <Button aria-expanded={optionsOpen} aria-label={`More options for ${name}`} className="touch-manipulation" onClick={() => setOpenOptions(optionsOpen ? null : key)} size="sm" variant="secondary">Options</Button>
              </OptionsIndicator>
              {line ? <RemoveButton label={`Remove ${name}`} onClick={() => fields.removeSplitLine(key)} /> : null}
            </div>
            <SheetCategoryTrigger category={categories.find((item) => item.id === part.categoryId)} className="w-full" expanded={openCategory === key} label={`Category for ${name}`} onToggle={toggle(key)} />
            {openCategory === key ? <CategoryPickList categories={categories} onChange={pickOne((categoryId) => patch({ categoryId }))} selectedId={part.categoryId} /> : null}
            {line ? <RuleSplitValueField line={line} name={name} onChange={(changes) => fields.patchSplitLine(key, changes)} variant="sheet" /> : null}
            {optionsOpen ? <PartOptions name={name} onChange={patch} part={part} tags={tags} /> : null}
          </div>
        )
      })}
      <div className="border-t border-border py-2">
        <Button className="touch-manipulation" onClick={fields.addSplitLine} ref={fields.addPartRef} size="sm" variant="ghost-accent"><Plus aria-hidden className="h-3.5 w-3.5" />Add part</Button>
      </div>
      <p className="pb-3 text-xs text-text-3">{RULE_SPLIT_TEMPLATE_HINT}</p>
      <div className="pb-3"><RuleSplitPreview categories={categories} fields={fields} variant="sheet" /></div>
    </>
  )
}
