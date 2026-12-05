import { useState, type FormEvent } from 'react'
import { useMutation } from 'urql'
import { DELETE_RULE_MUTATION, UPDATE_RULE_MUTATION } from '../../graphql/mutations'
import { useAccounts, useCategoryGroups, useTags } from '../../hooks/useEntityQueries'
import { useIsMobile } from '../../hooks/useIsMobile'
import type { Rule, UpdateRuleInput, UpdateRulePayload } from '../../types/graphql'
import { amountToInputValue } from '../../utils/amount'
import { Button } from '../common/Button'
import { FormError } from '../common/FormControls'
import { Modal, ModalActions } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { useSaveAction } from '../../hooks/useSaveAction'
import { SheetDangerAction } from '../common/SheetDangerAction'
import { RuleFormFields, RuleRetroactiveRow, RuleTemplateStatus } from './RuleFormFields'
import { RuleSheet } from './RuleSheet'
import { RULE_SPLIT_SUBTITLE } from './ruleSplitCopy'
import { canSubmitRule, ruleInputFromFields, useRuleFormFields } from './useRuleFormFields'

export function EditRuleModal({
  rule,
  onClose,
  onUpdated,
  onDeleted,
}: {
  rule: Rule
  onClose: () => void
  onUpdated?: () => void
  onDeleted?: () => void
}) {
  const isMobile = useIsMobile()
  const { accounts } = useAccounts()
  const { categoryGroups } = useCategoryGroups()
  const { tags } = useTags()
  const categories = categoryGroups.flatMap((group) => group.categories)

  const fields = useRuleFormFields({
    merchantPattern: rule.merchantPattern ?? '',
    originalPattern: rule.originalPattern ?? '',
    amountMin: amountToInputValue(rule.amountMin),
    amountMax: amountToInputValue(rule.amountMax),
    accountIds: rule.accounts?.map((a) => a.id) ?? [],
    categoryId: rule.category?.id ?? '',
    merchantName: rule.merchantName ?? '',
    tagIds: rule.tags?.map((tag) => tag.id) ?? [],
    shouldHide: rule.shouldHide ?? false,
    priority: String(rule.priority),
    split: rule.split,
  })
  const [applyRetroactively, setApplyRetroactively] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState(false)
  const { error, saving: updating, save, setError } = useSaveAction()

  const [, updateRule] = useMutation<
    { updateRule: UpdateRulePayload },
    { input: UpdateRuleInput }
  >(UPDATE_RULE_MUTATION)

  const [{ fetching: deleting }, deleteRule] = useMutation(DELETE_RULE_MUTATION)

  const hasRecurringAction = rule.shouldBeRecurring !== null && rule.shouldBeRecurring !== undefined
  const split = fields.mode === 'split'
  const canSubmit = canSubmitRule(fields, hasRecurringAction)

  async function handleSubmit(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault()
    setError(null)
    if (fields.templateIssue) return

    if (!canSubmit) {
      setError('Choose a merchant name, category, tag, or hide matching transactions before saving.')
      return
    }

    const input: UpdateRuleInput = {
      id: rule.id,
      ...(split ? {} : { applyRetroactively }),
      ...ruleInputFromFields(fields),
    }
    if (fields.shouldHide) input.changes.isHidden = true
    if (hasRecurringAction) input.changes.isRecurring = rule.shouldBeRecurring === true
    const parsedPriority = Number(fields.priority)
    if (Number.isFinite(parsedPriority)) input.priority = parsedPriority

    await save(() => updateRule({ input }), () => { onUpdated?.(); onClose() })
  }

  async function removeRule() {
    const result = await deleteRule({ id: rule.id })
    if (result.error) {
      setError(result.error.message)
      return
    }
    onDeleted?.()
    onClose()
  }

  async function handleDelete() {
    if (!confirmDelete) {
      setConfirmDelete(true)
      return
    }
    await removeRule()
  }

  const fetching = updating || deleting
  const formErrorId = error ? 'edit-rule-error' : undefined

  if (isMobile) {
    return (
      <RuleSheet
        accounts={accounts}
        applyRetroactively={applyRetroactively}
        canSubmit={canSubmit}
        categories={categories}
        disabled={deleting}
        danger={<SheetDangerAction busy={deleting} busyLabel="Deleting…" disabled={updating} label="Delete rule" onSelect={() => { void removeRule() }} />}
        error={error}
        fields={fields}
        includePriority
        onClose={onClose}
        onSubmit={handleSubmit}
        saving={updating}
        setApplyRetroactively={setApplyRetroactively}
        submitLabel="Save changes"
        tags={tags}
        title="Edit rule"
      />
    )
  }

  return (
    <Modal onClose={onClose} scrollable size="xl">
      <ModalHeader onClose={onClose} subtitle={split ? RULE_SPLIT_SUBTITLE : 'Update the rule fields. Optionally apply the new settings retroactively.'} title="Edit rule" />

      <form aria-describedby={formErrorId} className="mt-6 space-y-4" onSubmit={handleSubmit}>
        {error ? <FormError id={formErrorId}>{error}</FormError> : null}

        <RuleFormFields accounts={accounts} categories={categories} fields={fields} includePriority tags={tags} />

        <RuleRetroactiveRow applyRetroactively={applyRetroactively} fields={fields} onChange={setApplyRetroactively} />

        <RuleTemplateStatus fields={fields} />

        <div className="flex items-center justify-between gap-3 pt-2">
          <Button disabled={fetching} onClick={handleDelete} type="button" variant={confirmDelete ? 'danger-solid' : 'danger'}>
            {confirmDelete ? 'Confirm delete' : 'Delete rule'}
          </Button>
          {confirmDelete ? (
            <Button onClick={() => setConfirmDelete(false)} type="button" variant="secondary">Cancel</Button>
          ) : (
            <ModalActions busy={updating} disabled={fetching || !canSubmit} onCancel={onClose} submitLabel="Save changes" />
          )}
        </div>
      </form>
    </Modal>
  )
}
