import { useIsMobile } from '../../hooks/useIsMobile'
import type { TransactionLookup } from '../../hooks/useSelectedTransaction'
import { MobileSheet } from '../common/MobileFilterDropdown'
import { Modal } from '../common/Modal'
import { ModalTitleRow } from '../common/ModalHeader'
import { QueryGate } from '../common/QueryGate'

export function TransactionLookupDialog({ lookup, onClose, title }: { lookup: TransactionLookup; onClose: () => void; title: string }) {
  const isMobile = useIsMobile()
  const state = (
    <QueryGate
      empty={false}
      emptyTitle={title}
      error={lookup.error}
      errorPrefix="Failed to load transaction"
      fetching={lookup.fetching}
      loadingLabel="Loading transaction"
      onRetry={lookup.retry}
    />
  )
  if (isMobile) return <MobileSheet labelledBy="transaction-lookup-title" onClose={onClose} title={title}>{state}</MobileSheet>
  return (
    <Modal label={title} onClose={onClose}>
      <ModalTitleRow onClose={onClose} title={title} />
      {state}
    </Modal>
  )
}
