import { useIsMobile } from '../../hooks/useIsMobile'
import { FormError, FormWarning } from '../common/FormControls'
import { MobileFilterFooter } from '../common/MobileFilterFooter'
import { MobileSheet } from '../common/MobileFilterDropdown'
import { Modal, ModalActions } from '../common/Modal'

interface BulkDeleteProps {
  error?: string | null
  partCount?: number
  selectedCount: number
  submitting?: boolean
  onClose: () => void
  onConfirm: () => void
}

function bulkDeleteSummary(selectedCount: number, partCount: number) {
  const deletable = selectedCount - partCount
  if (partCount === 0) return `This will delete ${selectedCount} selected ${selectedCount === 1 ? 'transaction' : 'transactions'}.`
  if (deletable > 0) return `This will delete ${deletable} of the ${selectedCount} selected transactions. ${partCount === 1 ? '1 is a part' : `${partCount} are parts`} of a split and will be skipped.`
  if (selectedCount === 1) return 'Nothing will be deleted. The selected row is a part of a split.'
  return `Nothing will be deleted. All ${selectedCount} selected rows are parts of a split.`
}

function PartsWarning({ className }: { className?: string }) {
  return (
    <FormWarning className={className} variant="amber">
      A part can't be deleted on its own, because the rest would no longer add up. To remove one, edit its split.
    </FormWarning>
  )
}

function BulkDeleteSheet({ error, partCount = 0, selectedCount, submitting = false, onClose, onConfirm }: BulkDeleteProps) {
  const footer = (
    <MobileFilterFooter
      onSecondary={onClose}
      primaryDisabled={selectedCount === partCount || submitting}
      primaryLabel={submitting ? 'Deleting…' : 'Delete'}
      primaryVariant="danger-solid"
      secondaryLabel="Cancel"
      onPrimary={onConfirm}
    />
  )
  return (
    <MobileSheet bodyClassName="pb-2" dismissible={!submitting} footer={footer} hideClose labelledBy="bulk-delete-sheet-title" onClose={onClose} title="Delete transactions">
      <p className="py-3 text-sm text-text-2">{bulkDeleteSummary(selectedCount, partCount)}</p>
      {partCount > 0 ? <PartsWarning className="mb-3" /> : null}
      {error ? <FormError className="mb-3">{error}</FormError> : null}
    </MobileSheet>
  )
}

export function BulkDeleteTransactionsModal(props: BulkDeleteProps) {
  const isMobile = useIsMobile()
  if (isMobile) return <BulkDeleteSheet {...props} />

  const { error, partCount = 0, selectedCount, submitting, onClose, onConfirm } = props
  return (
    <Modal label="Delete selected transactions" onClose={onClose}>
      <div className="space-y-5">
        <div>
          <h2 className="text-lg font-bold text-text-1">Delete selected transactions?</h2>
          <p className="mt-1 text-sm text-text-3">{bulkDeleteSummary(selectedCount, partCount)}</p>
        </div>
        {partCount > 0 ? <PartsWarning /> : null}
        {error ? <p className="text-sm font-medium text-negative">{error}</p> : null}
        <ModalActions busy={submitting} busyLabel="Deleting..." cancelDisabled={submitting} disabled={selectedCount === partCount || submitting} onCancel={onClose} onSubmit={onConfirm} submitLabel="Delete" submitType="button" submitVariant="danger-solid" />
      </div>
    </Modal>
  )
}
