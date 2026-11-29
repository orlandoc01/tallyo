import { Percent } from 'lucide-react'
import { Button, ButtonLink } from '../common/Button'
import { EmptyState } from '../common/EmptyState'
import { taxPath } from './taxTabs'

export type TaxesEmptyVariant = 'no-profile' | 'prior-year' | 'no-sources'

export function TaxesEmptyState({ currentYear, mobile = false, onEditFilingStatus, onEditProfile, onSetUp, owner, search = '', variant, writable = false, year }: {
  currentYear: number
  mobile?: boolean
  onEditFilingStatus?: () => void
  onEditProfile?: () => void
  onSetUp?: () => void
  owner: string
  search?: string
  variant: TaxesEmptyVariant
  writable?: boolean
  year: number
}) {
  switch (variant) {
    case 'no-profile':
      return (
        <EmptyState
          action={onSetUp ? <Button onClick={onSetUp} size="md">Set up tax profile</Button> : undefined}
          description={mobile ? 'Set up a tax profile on desktop to start an estimate.' : `Add a filing status and resident state, then enter pay stubs, dividends and other items to start a ${year} estimate.`}
          icon={Percent}
          title={`No tax profile for ${owner}`}
        />
      )
    case 'prior-year':
      return (
        <EmptyState
          action={mobile ? undefined : <Button disabled size="md" title="Coming soon">Import return</Button>}
          description={`Tallyo only has ${currentYear} pay stubs and dividends for ${owner}.${mobile ? '' : ` Import a filed return to see ${year}.`}`}
          icon={Percent}
          title={`Nothing on file for ${year}`}
        />
      )
    case 'no-sources':
      return (
        <EmptyState
          action={mobile || !writable ? undefined : <><ButtonLink size="md" to={taxPath('sources', 'pay-stubs', search)}>Add pay stub</ButtonLink>{onEditFilingStatus ? <Button className="ml-3" onClick={onEditFilingStatus} size="md" variant="secondary">Filing status</Button> : null}{onEditProfile ? <Button className="ml-3" onClick={onEditProfile} size="md" variant="secondary">Edit profile</Button> : null}</>}
          description={mobile ? 'Add a pay stub, dividend or line item under Sources on desktop.' : 'Add a pay stub, dividend or line item under Sources.'}
          icon={Percent}
          title={`No sources yet for ${year}`}
        />
      )
  }
}
