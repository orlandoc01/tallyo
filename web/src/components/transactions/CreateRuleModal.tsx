import { useState, type FormEvent } from 'react'
import { useMutation } from 'urql'
import { CREATE_RULE_MUTATION } from '../../graphql/mutations'
import type { Account, CategoryGroup, CreateRuleInput, CreateRulePayload, TransactionsFilter } from '../../types/graphql'
import { amountToInputValue } from '../../utils/amount'
import { FormError } from '../common/FormControls'
import { Modal, ModalActions } from '../common/Modal'
import { ModalTitleRow } from '../common/ModalHeader'
import { useSaveAction } from '../../hooks/useSaveAction'
import { useTags } from '../../hooks/useEntityQueries'
import { useIsMobile } from '../../hooks/useIsMobile'
import { RuleFormFields, RuleFormFooter } from './RuleFormFields'
import { RuleSheet } from './RuleSheet'
import { canSubmitRule, ruleFormIssue, ruleInputFromFields, useRuleFormFields } from './useRuleFormFields'

function initialAmountRange(filter: TransactionsFilter) {
  if (filter.exactAmount !== undefined) {
    return { amountMin: amountToInputValue(filter.exactAmount), amountMax: amountToInputValue(filter.exactAmount) }
  }

  return { amountMin: amountToInputValue(filter.amountMin), amountMax: amountToInputValue(filter.amountMax) }
}

export function CreateRuleModal({
  accounts,
  categoryGroups,
  filter,
  onClose,
  onCreated,
}: {
  accounts: Account[]
  categoryGroups: CategoryGroup[]
  filter: TransactionsFilter
  onClose: () => void
  onCreated?: () => void
}) {
  const isMobile = useIsMobile()
  const amountRange = initialAmountRange(filter)
  const categories = categoryGroups.flatMap((group) => group.categories)
  const fields = useRuleFormFields({
    merchantPattern: filter.merchantPrefix ?? '',
    originalPattern: filter.originalPrefix ?? '',
    amountMin: amountRange.amountMin,
    amountMax: amountRange.amountMax,
    accountIds: filter.accountIds ?? [],
    categoryId: '',
    merchantName: '',
    tagIds: [],
    shouldHide: false,
    priority: '',
  })
  const [applyRetroactively, setApplyRetroactively] = useState(false)
  const { error, saving, save, setError } = useSaveAction()
  const [, createRule] = useMutation<
    { createRule: CreateRulePayload },
    { input: CreateRuleInput }
  >(CREATE_RULE_MUTATION)
  const { tags } = useTags()

  const split = fields.mode === 'split'
  const issue = ruleFormIssue(fields)
  const canSubmit = canSubmitRule(fields)

  async function handleSubmit(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault()
    setError(null)
    if (!canSubmit) return

    const input: CreateRuleInput = { ...(split ? {} : { applyRetroactively }), ...ruleInputFromFields(fields) }

    await save(() => createRule({ input }), () => { onCreated?.(); onClose() })
  }

  if (isMobile) {
    return <RuleSheet accounts={accounts} applyRetroactively={applyRetroactively} canSubmit={canSubmit} categories={categories} error={error} fields={fields} onClose={onClose} onSubmit={handleSubmit} saving={saving} setApplyRetroactively={setApplyRetroactively} submitLabel="Submit rule" tags={tags} title="Create rule" />
  }

  return (
    <Modal onClose={onClose} scrollable size="2xl">
      <ModalTitleRow onClose={onClose} title="Create rule" />

      <form className="mt-5 space-y-4" onSubmit={handleSubmit}>
        {error ? <FormError>{error}</FormError> : null}

        <RuleFormFields accounts={accounts} applyRetroactively={applyRetroactively} categories={categories} fields={fields} onApplyRetroactivelyChange={setApplyRetroactively} tags={tags} />

        <RuleFormFooter issue={issue}>
          <ModalActions busy={saving} busyLabel="Creating..." disabled={saving || !canSubmit} onCancel={onClose} submitLabel="Submit rule" />
        </RuleFormFooter>
      </form>
    </Modal>
  )
}
