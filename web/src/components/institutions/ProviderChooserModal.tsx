import clsx from 'clsx'
import { Coins, Landmark, Wallet } from 'lucide-react'
import { Modal } from '../common/Modal'
import { ModalHeader } from '../common/ModalHeader'
import { ChooserTile } from './ChooserTile'

export function ProviderChooserModal({
  onSelectEVM,
  onSelectBank,
  onSelectCoinbase,
  onClose,
}: {
  onSelectEVM: () => void
  onSelectBank: () => void
  onSelectCoinbase?: () => void
  onClose: () => void
}) {
  return (
    <Modal onClose={onClose} size={onSelectCoinbase ? 'xl' : 'md'}>
      <ModalHeader onClose={onClose} subtitle="Choose the connection you want to link." title="Link Connection" />

      <div className={clsx('mt-6 grid gap-4', onSelectCoinbase ? 'sm:grid-cols-3' : 'sm:grid-cols-2')}>
        <ChooserTile icon={Wallet} label="Crypto wallet" onClick={onSelectEVM} />
        <ChooserTile icon={Landmark} label="Bank / brokerage" onClick={onSelectBank} />
        {onSelectCoinbase ? <ChooserTile icon={Coins} label="Coinbase" onClick={onSelectCoinbase} /> : null}
      </div>
    </Modal>
  )
}
