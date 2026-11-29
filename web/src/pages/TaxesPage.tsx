import { useCallback, useMemo, useState } from 'react'
import { Navigate, useLocation, useParams } from 'react-router'
import { AmountVisibilityButton } from '../components/common/AmountVisibilityButton'
import { Button } from '../components/common/Button'
import { FormWarning } from '../components/common/FormControls'
import { QueryGate } from '../components/common/QueryGate'
import { useMobileHeaderActions } from '../components/layout/useMobileHeader'
import { FilingStatusModal } from '../components/taxes/FilingStatusModal'
import { TaxesDesktopContent } from '../components/taxes/TaxesDesktopContent'
import { TaxesEmptyState, type TaxesEmptyVariant } from '../components/taxes/TaxesEmptyState'
import { TaxesHeaderCard } from '../components/taxes/TaxesHeaderCard'
import { TaxesMobileHeaderCard } from '../components/taxes/TaxesMobileHeaderCard'
import { TaxProfileModal } from '../components/taxes/TaxProfileModal'
import { TaxSummaryTree } from '../components/taxes/TaxSummaryTree'
import { FILING_STATUS_LABELS } from '../components/taxes/taxFormat'
import { resolveTaxRoute } from '../components/taxes/taxTabs'
import { useOwners } from '../hooks/useEntityQueries'
import { useIsMobile } from '../hooks/useIsMobile'
import { usePermissions } from '../hooks/usePermissions'
import { useTaxEstimate } from '../hooks/useTaxEstimate'
import { useTaxMutations } from '../hooks/useTaxMutations'
import { useTaxesParams } from '../hooks/useTaxesParams'

export function TaxesPage() {
  const { tab, sub } = useParams()
  const { search } = useLocation()
  const owners = useOwners()
  const { ownerId, year, years, amountsHidden, setOwnerId, setYear, toggleAmountsHidden } = useTaxesParams(owners.owners)
  const currentYear = years[0]
  const owner = owners.owners.find((candidate) => candidate.id === ownerId)
  const taxEstimate = useTaxEstimate(ownerId, year)
  const mutations = useTaxMutations()
  const { canWrite } = usePermissions()
  const writable = canWrite('taxes')
  const isMobile = useIsMobile()
  const [modal, setModal] = useState<'profile' | 'filing' | null>(null)
  const openProfile = useCallback(() => setModal('profile'), [])
  const closeModal = useCallback(() => setModal(null), [])
  const mobileHeaderActions = useMemo(() => <AmountVisibilityButton amountsHidden={amountsHidden} onToggle={toggleAmountsHidden} variant="mobile" />, [amountsHidden, toggleAmountsHidden])
  useMobileHeaderActions(mobileHeaderActions)
  const resolved = resolveTaxRoute(tab, sub)
  if ('redirect' in resolved) return <Navigate replace to={`${resolved.redirect}${search}`} />
  const { route } = resolved

  const current = taxEstimate.estimate?.profile.owner.id === ownerId && taxEstimate.estimate?.profile.year === year
  const estimate = current ? taxEstimate.estimate : null
  const settled = !owners.fetching && (!ownerId || (!taxEstimate.fetching && (taxEstimate.estimate === null || current)))
  const headerProps = { amountsHidden, estimate, owner, owners: owners.owners, onOwnerChange: setOwnerId, onToggleAmountsHidden: toggleAmountsHidden, year, years, onYearChange: setYear }
  const noProfileVariant = year < currentYear ? 'prior-year' : 'no-profile'
  const variant: TaxesEmptyVariant | null = estimate ? (estimate.hasSourceData ? null : 'no-sources') : noProfileVariant
  const editProfile = writable && !isMobile ? openProfile : undefined
  const editFilingStatus = editProfile ? () => setModal('filing') : undefined

  function content() {
    if (estimate && !estimate.supported) {
      return (
        <FormWarning className="flex items-center justify-between gap-3">
          <span>Estimates for {estimate.profile.year} · {FILING_STATUS_LABELS[estimate.profile.filingStatus]} · {estimate.profile.residentState} aren't supported yet</span>
          {editProfile ? <Button onClick={editProfile} size="xs" variant="secondary">Edit profile</Button> : null}
        </FormWarning>
      )
    }
    if (isMobile) {
      if (variant) return <TaxesEmptyState currentYear={currentYear} mobile owner={owner?.name ?? ''} variant={variant} year={year} />
      return estimate?.computation && estimate.rates ? <TaxSummaryTree computation={estimate.computation} masked={amountsHidden} profile={estimate.profile} rates={estimate.rates} variant="mobile" /> : null
    }
    if (!estimate) return <TaxesEmptyState currentYear={currentYear} onSetUp={editProfile} owner={owner?.name ?? ''} variant={noProfileVariant} year={year} />
    return <TaxesDesktopContent currentYear={currentYear} key={estimate.profile.id} estimate={estimate} masked={amountsHidden} mutations={mutations} onEditFilingStatus={editFilingStatus} onEditProfile={editProfile} route={route} search={search} writable={writable} />
  }

  return (
    <div className="space-y-3">
      <h1 className="sr-only">Taxes</h1>
      {isMobile ? <TaxesMobileHeaderCard {...headerProps} /> : <TaxesHeaderCard {...headerProps} onEditProfile={editProfile} search={search} tab={route.tab} />}
      <QueryGate data={settled ? taxEstimate.data : undefined} empty={!owners.fetching && owners.owners.length === 0} emptyTitle="No owners yet" emptyDescription="Add an owner under Settings to start a tax estimate." error={owners.error ?? taxEstimate.error} errorPrefix={owners.error ? 'Failed to load owners' : 'Failed to load tax estimate'} fetching={!settled} loadingLabel="Loading tax estimate" onRetry={owners.error ? () => owners.refetch({ requestPolicy: 'network-only' }) : () => taxEstimate.reexecuteQuery({ requestPolicy: 'network-only' })}>
        {content()}
      </QueryGate>
      {modal === 'profile' && ownerId ? <TaxProfileModal initial={estimate?.profile} onClose={closeModal} onSaved={closeModal} ownerId={ownerId} setTaxProfile={mutations.setTaxProfile} year={year} /> : null}
      {modal === 'filing' && estimate ? <FilingStatusModal onClose={closeModal} owners={owners.owners} profile={estimate.profile} setTaxProfile={mutations.setTaxProfile} /> : null}
    </div>
  )
}
