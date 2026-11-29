import { useState, type FormEvent } from 'react'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { TaxMutations } from '../../hooks/useTaxMutations'
import type { FilingStatus, Owner, TaxProfile } from '../../types/graphql'
import { Button } from '../common/Button'
import { FilterDropdown, FilterPresetRow } from '../common/FilterChip'
import { FormWarning } from '../common/FormControls'
import { Modal, ModalActions } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { OwnerDot } from '../common/OwnerDot'
import { FILING_STATUSES, FILING_STATUS_LABELS, isMarried } from './taxFormat'

const PARTNER_HINTS: Partial<Record<FilingStatus, string>> = {
  MARRIED_FILING_JOINTLY: 'Their pay stubs, dividends and gains are combined on one return.',
  MARRIED_FILING_SEPARATELY: 'Thresholds are halved; their income stays on their own return.',
}

export function FilingStatusModal({ onClose, owners, profile, setTaxProfile }: {
  onClose: () => void
  owners: Owner[]
  profile: Pick<TaxProfile, 'owner' | 'year' | 'filingStatus' | 'residentState' | 'partner'>
  setTaxProfile: TaxMutations['setTaxProfile']
}) {
  const { error, save, saving } = useSaveAction()
  const [filingStatus, setFilingStatus] = useState(profile.filingStatus)
  const [partnerId, setPartnerId] = useState(profile.partner?.id ?? null)
  const [opener] = useState(() => document.activeElement)
  const otherOwners = owners.filter((owner) => owner.id !== profile.owner.id)
  const partnerOwnerId = isMarried(filingStatus) ? partnerId : null
  const partnerMissing = isMarried(filingStatus) && !partnerOwnerId && otherOwners.length > 0
  const hint = PARTNER_HINTS[filingStatus]

  function close() {
    onClose()
    if (opener instanceof HTMLElement) opener.focus()
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    if (partnerMissing || saving) return
    void save(() => setTaxProfile({ input: { ownerId: profile.owner.id, year: profile.year, filingStatus, residentState: profile.residentState, partnerOwnerId } }), close)
  }

  return (
    <Modal label="Filing status" onClose={close} size="sm">
      <form className="grid gap-4" onSubmit={submit}>
        <ModalHeader onClose={close} subtitle={`${profile.year} · ${profile.owner.name} · brackets, deductions and thresholds update on save`} title="Filing status" />
        <div className="grid gap-1.5">
          <span className="text-xs text-text-muted">Status</span>
          <FilterDropdown active={false} ariaLabel={`Status: ${FILING_STATUS_LABELS[filingStatus]}`} autoFocus fullWidth label={FILING_STATUS_LABELS[filingStatus]}>
            {(closeList) => FILING_STATUSES.map((option) => (
              <FilterPresetRow key={option} label={FILING_STATUS_LABELS[option]} selected={option === filingStatus} onSelect={() => { setFilingStatus(option); closeList() }} />
            ))}
          </FilterDropdown>
        </div>
        {hint && otherOwners.length > 0 ? (
          <div className="grid gap-1.5 rounded-lg border border-border bg-surface-alt p-3">
            <span className="text-xs text-text-muted">Filing with</span>
            <div className="flex flex-wrap gap-2">
              {otherOwners.map((owner) => (
                <Button aria-pressed={owner.id === partnerId} key={owner.id} onClick={() => setPartnerId(owner.id)} pressed={owner.id === partnerId} size="xs" variant="secondary">
                  <OwnerDot name={owner.name} size={16} />{owner.name}
                </Button>
              ))}
            </div>
            <span className="text-xs text-text-muted">{hint}</span>
          </div>
        ) : null}
        {error ? <FormWarning>{error}</FormWarning> : null}
        <ModalActions busy={saving} disabled={partnerMissing || saving} onCancel={close} submitLabel="Save" />
      </form>
    </Modal>
  )
}
