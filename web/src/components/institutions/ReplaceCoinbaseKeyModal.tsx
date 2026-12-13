import type { FormEvent } from 'react'
import { useMutation } from 'urql'
import { UPDATE_COINBASE_KEY_MUTATION } from '../../graphql/mutations'
import { useIsMobile } from '../../hooks/useIsMobile'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { UpdateCoinbaseKeyInput, UpdateCoinbaseKeyPayload } from '../../types/graphql'
import { FormError } from '../common/FormControls'
import { CenteredSpinner } from '../common/LoadingSpinner'
import { MobileSheet } from '../common/MobileFilterDropdown'
import { Modal, ModalActions } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { CoinbaseKeyFields } from './CoinbaseKeyFields'
import { useCoinbaseKeyFields } from './useCoinbaseKeyFields'

const TITLE = 'Replace API key'
const SUBTITLE = 'The new key replaces the stored one. Accounts and balance history are kept.'

export function ReplaceCoinbaseKeyModal({ connectionId, onClose, onReplaced }: { connectionId: string; onClose: () => void; onReplaced: () => void }) {
  const isMobile = useIsMobile()
  const fields = useCoinbaseKeyFields()
  const [, updateKey] = useMutation<{ updateCoinbaseKey: UpdateCoinbaseKeyPayload }, { input: UpdateCoinbaseKeyInput }>(UPDATE_COINBASE_KEY_MUTATION)
  const { error: submitError, saving: submitting, save } = useSaveAction()
  const key = fields.key

  function submit(event: FormEvent) {
    event.preventDefault()
    if (!key || submitting) return
    void save(() => updateKey({ input: { connectionId, ...key } }), onReplaced)
  }

  const form = (
    <form className="space-y-5" onSubmit={submit}>
      {submitting ? (
        <CenteredSpinner />
      ) : (
        <>
          <CoinbaseKeyFields fields={fields} />
          {submitError ? <FormError role="alert">{submitError}</FormError> : null}
        </>
      )}
      <ModalActions busy={submitting} busyLabel="Replacing…" disabled={!key || submitting} onCancel={onClose} submitLabel="Replace key" />
    </form>
  )

  if (isMobile) {
    return (
      <MobileSheet bodyClassName="pb-2" dismissible={false} hideClose labelledBy="replace-coinbase-key-sheet-title" maxHeight="84%" onClose={onClose} title={TITLE}>
        <p className="py-2 text-[13px] text-text-3">{SUBTITLE}</p>
        {form}
      </MobileSheet>
    )
  }

  return (
    <Modal dismissOnBackdrop={false} label={TITLE} onClose={onClose} size="lg">
      <ModalHeader onClose={onClose} subtitle={SUBTITLE} title={TITLE} />
      <div className="mt-6">{form}</div>
    </Modal>
  )
}
