import { ChevronDown } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { Button } from '../common/Button'
import { Card } from '../common/FormControls'
import { OwnerDot } from '../common/OwnerDot'
import { PickerSheet } from '../common/PickerSheet'
import { TaxStats, type TaxesHeaderProps } from './TaxesHeaderCard'

function TriggerButton({ ariaLabel, children, className, onClick }: { ariaLabel: string; children: ReactNode; className: string; onClick: () => void }) {
  return (
    <Button aria-haspopup="dialog" aria-label={ariaLabel} className={`justify-between ${className}`} onClick={onClick} variant="secondary">
      {children}
      <ChevronDown aria-hidden className="h-3 w-3 shrink-0 text-text-muted" />
    </Button>
  )
}

export function TaxesMobileHeaderCard({ amountsHidden, estimate, owner, owners, onOwnerChange, year, years, onYearChange }: Omit<TaxesHeaderProps, 'onEditProfile' | 'onToggleAmountsHidden'>) {
  const [sheet, setSheet] = useState<'owner' | 'year' | null>(null)
  const computation = estimate?.hasSourceData ? estimate.computation : null
  return (
    <Card padded>
      <div className="flex gap-2">
        <TriggerButton ariaLabel={`Owner: ${owner?.name ?? 'none'}`} className="min-w-0 flex-1" onClick={() => setSheet('owner')}>
          <span className="flex min-w-0 items-center gap-2">{owner ? <OwnerDot name={owner.name} size={18} /> : null}<span className="truncate">{owner?.name ?? 'Owner'}</span></span>
        </TriggerButton>
        <TriggerButton ariaLabel={`Tax year: ${year}`} className="w-[104px]" onClick={() => setSheet('year')}>{year}</TriggerButton>
      </div>
      {computation && estimate ? <TaxStats code={estimate.profile.residentState} computation={computation} masked={amountsHidden} /> : null}
      {sheet === 'owner' ? <PickerSheet onChange={onOwnerChange} onClose={() => setSheet(null)} options={owners.map((option) => ({ id: option.id, label: option.name }))} title="Owner" value={owner?.id ?? ''} /> : null}
      {sheet === 'year' ? <PickerSheet onChange={(value) => onYearChange(Number(value))} onClose={() => setSheet(null)} options={years.map((option) => ({ id: String(option), label: String(option) }))} title="Tax year" value={String(year)} /> : null}
    </Card>
  )
}
