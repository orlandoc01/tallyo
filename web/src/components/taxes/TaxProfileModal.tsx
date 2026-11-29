import { useState, type FormEvent } from 'react'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { TaxMutations } from '../../hooks/useTaxMutations'
import type { FilingStatus, TaxProfile } from '../../types/graphql'
import { FormWarning, SelectField, TextField } from '../common/FormControls'
import { Modal, ModalActions } from '../common/Modal'
import { ModalTitleRow } from '../common/ModalHeader'
import { FILING_STATUSES, FILING_STATUS_LABELS, isMarried } from './taxFormat'

const FILING_STATUS_OPTIONS = FILING_STATUSES.map((value) => ({ value, label: FILING_STATUS_LABELS[value] }))

export function TaxProfileModal({ initial, onClose, onSaved, ownerId, setTaxProfile, year }: {
  initial?: Pick<TaxProfile, 'filingStatus' | 'residentState' | 'partner'>
  onClose: () => void
  onSaved: () => void
  ownerId: string
  setTaxProfile: TaxMutations['setTaxProfile']
  year: number
}) {
  const { error, save, saving } = useSaveAction()
  const [filingStatus, setFilingStatus] = useState<FilingStatus>(initial?.filingStatus ?? 'SINGLE')
  const [residentState, setResidentState] = useState(initial?.residentState ?? '')
  const valid = /^[A-Z]{2}$/.test(residentState)

  function submit(event: FormEvent) {
    event.preventDefault()
    if (!valid || saving) return
    // setTaxProfile replaces the partner link, and the server rejects a partner on a non-married status.
    const partnerOwnerId = isMarried(filingStatus) ? initial?.partner?.id ?? null : null
    void save(() => setTaxProfile({ input: { ownerId, year, filingStatus, residentState, partnerOwnerId } }), onSaved)
  }

  return (
    <Modal label="Tax profile" onClose={onClose}>
      <form onSubmit={submit}>
        <ModalTitleRow title={`Tax profile · ${year}`} onClose={onClose} />
        <div className="mt-4 space-y-3">
          <SelectField label="Filing status" onChange={setFilingStatus} options={FILING_STATUS_OPTIONS} value={filingStatus} />
          <TextField autoCapitalize="characters" label="Resident state" maxLength={2} onChange={(value) => setResidentState(value.toUpperCase().replace(/[^A-Z]/g, ''))} placeholder="CA" value={residentState} />
        </div>
        {error ? <FormWarning className="mt-3">{error}</FormWarning> : null}
        <ModalActions busy={saving} className="mt-6" disabled={!valid || saving} onCancel={onClose} submitLabel="Save" />
      </form>
    </Modal>
  )
}
