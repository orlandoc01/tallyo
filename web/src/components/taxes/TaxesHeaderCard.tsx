import { useCallback, useState } from 'react'
import type { Owner, TaxComputation, TaxEstimate } from '../../types/graphql'
import { AmountVisibilityButton } from '../common/AmountVisibilityButton'
import { Button } from '../common/Button'
import { FilterDropdown, FilterPresetRow } from '../common/FilterChip'
import { Card } from '../common/FormControls'
import { OwnerDot } from '../common/OwnerDot'
import { PillTabs } from '../common/PillTabs'
import { StatBlock, StatGrid } from '../common/StatBlock'
import { maskMoneyText, owedCell, taxCaption, TONE_CLASS, wholeDollars } from './taxFormat'
import { TAX_TABS, TAX_TAB_LABELS, taxPath, type TaxTab } from './taxTabs'

export interface TaxesHeaderProps {
  amountsHidden: boolean
  estimate: TaxEstimate | null
  owner: Owner | undefined
  owners: Owner[]
  onOwnerChange: (ownerId: string) => void
  onEditProfile?: () => void
  onToggleAmountsHidden: () => void
  year: number
  years: number[]
  onYearChange: (year: number) => void
}

export function TaxStats({ computation, code, masked }: { computation: TaxComputation; code: string; masked: boolean }) {
  const owed = owedCell(computation.totals.totalOwed)
  const show = (value: string) => maskMoneyText(value, masked)
  return (
    <StatGrid className="mt-5 lg:mt-6" columns={2}>
      <StatBlock label="Total taxes" size="lg" value={show(wholeDollars(computation.totals.totalTaxes))} />
      <StatBlock label="Federal income tax" size="lg" value={show(wholeDollars(computation.federal.totalIncomeTax))} />
      <StatBlock label={code} size="lg" value={show(wholeDollars(computation.state.incomeTax))} />
      <StatBlock label="Owed" size="lg" value={<span className={owed.tone ? TONE_CLASS[owed.tone] : undefined}>{show(owed.value)}</span>} />
    </StatGrid>
  )
}

function TaxesCaption({ estimate, onEditProfile }: { estimate: TaxEstimate; onEditProfile?: () => void }) {
  return (
    <p className="mt-[18px] flex items-center justify-between gap-3 border-t border-border pt-3 text-xs text-text-2">
      <span>{taxCaption(estimate)}</span>
      {onEditProfile ? <Button onClick={onEditProfile} size="xs" variant="ghost-muted">Edit profile</Button> : null}
    </p>
  )
}

export function TaxesHeaderCard({ amountsHidden, estimate, owner, owners, onOwnerChange, onEditProfile, onToggleAmountsHidden, search, tab, year, years, onYearChange }: TaxesHeaderProps & { search: string; tab: TaxTab }) {
  const [openMenu, setOpenMenu] = useState<'owner' | 'year' | null>(null)
  const onOwnerOpenChange = useCallback((open: boolean) => setOpenMenu(open ? 'owner' : null), [])
  const onYearOpenChange = useCallback((open: boolean) => setOpenMenu(open ? 'year' : null), [])
  const tabs = TAX_TABS.map((value) => ({ value, label: TAX_TAB_LABELS[value], to: taxPath(value, undefined, search) }))
  const computation = estimate?.hasSourceData ? estimate.computation : null

  return (
    <Card overflow="visible" padded>
      <div className="flex flex-wrap items-center justify-between gap-4">
        <PillTabs ariaLabel="Taxes tabs" tabs={tabs} value={tab} />
        <div className="flex items-center gap-2">
          <FilterDropdown active={false} align="right" ariaLabel={`Owner: ${owner?.name ?? 'none'}`} label={owner?.name ?? 'Owner'} leading={owner ? <OwnerDot name={owner.name} size={16} /> : null} onOpenChange={onOwnerOpenChange} open={openMenu === 'owner'} width={200}>
            {(close) => owners.map((option) => (
              <FilterPresetRow key={option.id} label={option.name} leading={<OwnerDot name={option.name} size={16} />} selected={option.id === owner?.id} onSelect={() => { onOwnerChange(option.id); close() }} />
            ))}
          </FilterDropdown>
          <FilterDropdown active={false} align="right" ariaLabel={`Tax year: ${year}`} label={String(year)} onOpenChange={onYearOpenChange} open={openMenu === 'year'} width={220}>
            {(close) => years.map((option) => (
              <FilterPresetRow key={option} label={String(option)} selected={option === year} onSelect={() => { onYearChange(option); close() }} />
            ))}
          </FilterDropdown>
          <AmountVisibilityButton amountsHidden={amountsHidden} onToggle={onToggleAmountsHidden} variant="toolbar" />
        </div>
      </div>
      {computation && estimate ? (
        <>
          <TaxStats code={estimate.profile.residentState} computation={computation} masked={amountsHidden} />
          <TaxesCaption estimate={estimate} onEditProfile={onEditProfile} />
        </>
      ) : null}
    </Card>
  )
}
