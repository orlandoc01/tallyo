import { useIsMobile } from '../../hooks/useIsMobile'
import type { LinkCoinbasePayload } from '../../types/graphql'
import { MobileSheet } from '../common/MobileFilterDropdown'
import { Modal } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { CoinbaseConnectionForm } from './CoinbaseConnectionForm'

const TITLE = 'Link Coinbase'
const SUBTITLE = 'Sync Coinbase balances with a view-only API key.'

export function LinkCoinbaseModal({ onClose, onLinked }: { onClose: () => void; onLinked: (payload: LinkCoinbasePayload) => void }) {
  const isMobile = useIsMobile()
  const form = <CoinbaseConnectionForm onClose={onClose} onLinked={onLinked} />

  if (isMobile) {
    return (
      <MobileSheet bodyClassName="pb-2" dismissible={false} hideClose labelledBy="link-coinbase-sheet-title" maxHeight="84%" onClose={onClose} title={TITLE}>
        <p className="py-2 text-[13px] text-text-3">{SUBTITLE}</p>
        {form}
      </MobileSheet>
    )
  }

  return (
    <Modal dismissOnBackdrop={false} label={TITLE} onClose={onClose} size="lg">
      <ModalHeader onClose={onClose} subtitle={SUBTITLE} title={TITLE} />
      {form}
    </Modal>
  )
}
