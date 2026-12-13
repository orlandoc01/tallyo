import { useState, type FormEvent } from 'react'
import { useMutation } from 'urql'
import { LINK_COINBASE_MUTATION } from '../../graphql/mutations'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { LinkCoinbaseInput, LinkCoinbasePayload } from '../../types/graphql'
import { ErrorState } from '../common/ErrorState'
import { FormError, TextField } from '../common/FormControls'
import { CenteredSpinner } from '../common/LoadingSpinner'
import { ModalActions } from '../common/Modal'
import { CoinbaseKeyFields } from './CoinbaseKeyFields'
import { OwnerLoadStatus, OwnerSelectField } from './OwnerSelectField'
import { useCoinbaseKeyFields } from './useCoinbaseKeyFields'
import { useLinkOwners } from './useLinkOwners'

export function CoinbaseConnectionForm({ onClose, onLinked }: { onClose: () => void; onLinked: (payload: LinkCoinbasePayload) => void }) {
  const { owners, ownersFetching, ownersError, canCreateOwner, selectedOwner, setSelectedOwner, handleOwnerCreated } = useLinkOwners()
  const fields = useCoinbaseKeyFields()
  const [label, setLabel] = useState('')
  const [, linkCoinbase] = useMutation<{ linkCoinbase: LinkCoinbasePayload }, { input: LinkCoinbaseInput }>(LINK_COINBASE_MUTATION)
  const { error: submitError, saving: submitting, save } = useSaveAction()
  const key = fields.key
  const noOwnersReadOnly = !ownersFetching && !ownersError && owners.length === 0 && !canCreateOwner
  const canSubmit = !!key && !!selectedOwner && !submitting

  function submit(event: FormEvent) {
    event.preventDefault()
    if (!key || !canSubmit) return
    void save(
      () => linkCoinbase({ input: { ...key, ownerId: selectedOwner, label: label.trim() || null } }),
      (result) => { if (result.data?.linkCoinbase) onLinked(result.data.linkCoinbase) },
    )
  }

  return (
    <form className="mt-6 space-y-5" onSubmit={submit}>
      {submitting ? (
        <CenteredSpinner />
      ) : (
        <>
          <OwnerLoadStatus error={ownersError} fetching={ownersFetching} />
          {noOwnersReadOnly ? <ErrorState message="No owners exist. An admin must create an owner before linking Coinbase." /> : null}
          <CoinbaseKeyFields fields={fields} />
          <TextField ariaLabel="Coinbase label" label="Label" labelSuffix={<span className="text-xs font-normal text-text-muted"> (optional)</span>} onChange={setLabel} placeholder="Coinbase" type="text" value={label} />
          <OwnerSelectField
            canCreateOwner={canCreateOwner}
            owners={owners}
            ownersError={ownersError}
            ownersFetching={ownersFetching}
            selectedOwner={selectedOwner}
            setSelectedOwner={setSelectedOwner}
            onOwnerCreated={handleOwnerCreated}
          />
          {submitError ? <FormError role="alert">{submitError}</FormError> : null}
        </>
      )}

      <ModalActions busy={submitting} busyLabel="Linking…" disabled={!canSubmit} onCancel={onClose} submitLabel="Link Coinbase" />
    </form>
  )
}
