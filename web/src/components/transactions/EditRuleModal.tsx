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
import { ModalTitleRow } from '../common/ModalHeader'
import { useSaveAction } from '../../hooks/useSaveAction'
import { SheetDangerAction } from '../common/SheetDangerAction'
import { RuleFormFields, RuleFormFooter } from './RuleFormFields'
import { RuleSheet } from './RuleSheet'
import { canSubmitRule, ruleFormIssue, ruleInputFromFields, useRuleFormFields } from './useRuleFormFields'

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
    shouldBeRecurring: rule.shouldBeRecurring,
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

  const split = fields.mode === 'split'
  const issue = ruleFormIssue(fields)
  const canSubmit = canSubmitRule(fields)

  async function handleSubmit(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault()
    setError(null)
    if (!canSubmit) return

    const input: UpdateRuleInput = {
      id: rule.id,
      ...(split ? {} : { applyRetroactively }),
      ...ruleInputFromFields(fields),
    }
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
    <Modal onClose={onClose} scrollable size="2xl">
      <ModalTitleRow onClose={onClose} title="Edit rule" />

      <form aria-describedby={formErrorId} className="mt-5 space-y-4" onSubmit={handleSubmit}>
        {error ? <FormError id={formErrorId}>{error}</FormError> : null}

        <RuleFormFields accounts={accounts} applyRetroactively={applyRetroactively} categories={categories} fields={fields} includePriority onApplyRetroactivelyChange={setApplyRetroactively} tags={tags} />

        <RuleFormFooter
          danger={(
            <Button disabled={fetching} onClick={handleDelete} type="button" variant={confirmDelete ? 'danger-solid' : 'danger'}>
              {confirmDelete ? 'Confirm delete' : 'Delete rule'}
            </Button>
          )}
          issue={issue}
        >
          {confirmDelete ? (
            <Button onClick={() => setConfirmDelete(false)} type="button" variant="secondary">Cancel</Button>
          ) : (
            <ModalActions busy={updating} disabled={fetching || !canSubmit} onCancel={onClose} submitLabel="Save changes" />
          )}
        </RuleFormFooter>
      </form>
    </Modal>
  )
}
