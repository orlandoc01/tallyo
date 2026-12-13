import { AlertTriangle } from 'lucide-react'
import { useState } from 'react'
import { useTwoStepConfirm } from '../../hooks/useTwoStepConfirm'
import type { Account, CoinbaseConnection } from '../../types/graphql'
import { institutionColor } from '../../utils/colors'
import { RowActionsMenu, type RowAction } from '../common/RowActionsMenu'
import { SheetAvatar, SheetHero } from '../common/SheetHero'
import { syncChipStatus } from './accountCards'
import { AccountTable } from './AccountRows'
import { InstitutionCard, ProviderChip } from './InstitutionCard'
import { ReplaceCoinbaseKeyModal } from './ReplaceCoinbaseKeyModal'

export function CoinbaseRow({
  account,
  amountsHidden = false,
  coinbase,
  connectionId,
  isActive,
  onAccountClick,
  onDisconnect,
  onKeyReplaced,
  onReconnect,
  onUnlink,
}: {
  account?: Account
  amountsHidden?: boolean
  coinbase: CoinbaseConnection
  connectionId: string
  isActive: boolean
  onAccountClick?: (account: Account) => void
  onDisconnect?: () => void
  onKeyReplaced?: () => void
  onReconnect?: () => void
  onUnlink?: () => void
}) {
  const confirm = useTwoStepConfirm()
  const [isMenuOpen, setIsMenuOpen] = useState(false)
  const [replacingKey, setReplacingKey] = useState(false)
  const sync = syncChipStatus(isActive, coinbase.lastSyncedAt)
  const title = account?.name || 'Coinbase'

  function toggleMenu() {
    confirm.reset()
    setIsMenuOpen((open) => !open)
  }

  function handleUnlink() {
    if (!confirm.confirming) return confirm.arm()
    setIsMenuOpen(false)
    confirm.reset()
    onUnlink?.()
  }

  const menuItems: RowAction[] = [
    ...(onKeyReplaced ? [{ label: 'Replace API key', onSelect: () => { setIsMenuOpen(false); setReplacingKey(true) } }] : []),
    ...(isActive && onDisconnect ? [{ label: 'Disconnect', onSelect: () => { setIsMenuOpen(false); onDisconnect() } }] : []),
    ...(!isActive && onReconnect ? [{ label: 'Reconnect', onSelect: () => { setIsMenuOpen(false); onReconnect() } }] : []),
    ...(onUnlink ? [{ label: 'Unlink', destructive: true, confirming: confirm.confirming, onSelect: handleUnlink }] : []),
  ]

  return (
    <>
      <InstitutionCard
        chips={(
          <>
            <ProviderChip tone={sync.tone}>
              <span>Coinbase</span>
              <span aria-hidden>·</span>
              <span>{sync.text}</span>
            </ProviderChip>
            {coinbase.syncError ? (
              <>
                <span className="inline-flex items-center gap-1 text-warning">
                  <AlertTriangle aria-hidden className="h-3.5 w-3.5" />
                  Sync error
                </span>
                <span className="min-w-0 break-words">{coinbase.syncError}</span>
              </>
            ) : null}
          </>
        )}
        menu={menuItems.length > 0 ? (
          <RowActionsMenu
            ariaLabel="Open Coinbase actions"
            hero={<SheetHero avatar={<SheetAvatar color={institutionColor(title)} glyph={title.charAt(0).toUpperCase()} />} sub={`Coinbase · ${sync.text}`} title={title} />}
            isOpen={isMenuOpen}
            items={menuItems}
            onToggle={toggleMenu}
            title="Coinbase"
          />
        ) : undefined}
        subtitle={`Coinbase · ${coinbase.keyName}`}
        title={title}
        titleAttr={coinbase.keyName}
      >
        {account ? <AccountTable accounts={[account]} amountsHidden={amountsHidden} onAccountClick={onAccountClick} /> : null}
      </InstitutionCard>

      {replacingKey ? (
        <ReplaceCoinbaseKeyModal
          connectionId={connectionId}
          onClose={() => setReplacingKey(false)}
          onReplaced={() => { setReplacingKey(false); onKeyReplaced?.() }}
        />
      ) : null}
    </>
  )
}
