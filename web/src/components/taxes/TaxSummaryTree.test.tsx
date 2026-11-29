import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { sampleEstimate } from '../../mocks/taxFixtures'
import { TaxSummaryTree } from './TaxSummaryTree'

function renderTree(variant: 'desktop' | 'mobile' = 'desktop', masked = false) {
  const estimate = sampleEstimate()
  return render(<TaxSummaryTree computation={estimate.computation!} masked={masked} profile={estimate.profile} rates={estimate.rates!} variant={variant} />)
}

describe('TaxSummaryTree', () => {
  it('opens every group on desktop with state-code labels, whole-dollar amounts and rate-derived notes', async () => {
    const user = userEvent.setup()
    renderTree()
    expect(screen.getByText('Wages (Box 1)')).toBeInTheDocument()
    expect(screen.getByText('CA Income Tax')).toBeInTheDocument()
    expect(screen.getByText('CA SDI')).toBeInTheDocument()
    expect(screen.getByText('-$58,202')).toBeInTheDocument()
    expect(screen.getByText('$178,100')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Adjusted Gross Income' })).toHaveAttribute('aria-expanded', 'true')
    await user.hover(screen.getByRole('button', { name: 'About Social Security' }))
    expect(screen.getByRole('tooltip')).toHaveTextContent('6.2% to $184,500 per person')
    await user.hover(screen.getByRole('button', { name: 'About Capital loss deduction' }))
    expect(screen.getByRole('tooltip')).toHaveTextContent('-$7,500 net loss, capped at $3,000')
  })

  it('omits the capital-loss note when there is a net gain', () => {
    const estimate = sampleEstimate()
    estimate.computation!.income.netCapitalGain = 500
    render(<TaxSummaryTree computation={estimate.computation!} profile={estimate.profile} rates={estimate.rates!} />)
    expect(screen.queryByRole('button', { name: 'About Capital loss deduction' })).not.toBeInTheDocument()
  })

  it('collapses every group on mobile and drops the info tooltips', async () => {
    const user = userEvent.setup()
    renderTree('mobile')
    expect(screen.queryByText('Wages (Box 1)')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^About/ })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'FICA Taxes' }))
    expect(screen.getByText('Social Security')).toBeInTheDocument()
  })

  it('shows a tooltip on hover without toggling the row, dismisses on Escape, and masks amounts', async () => {
    const user = userEvent.setup()
    renderTree('desktop', true)
    const info = screen.getByRole('button', { name: 'About Adjusted Gross Income' })
    await user.hover(info)
    expect(screen.getByRole('tooltip')).toHaveTextContent('Federal · CA $•••,•••')
    expect(info).toHaveAttribute('aria-describedby', screen.getByRole('tooltip').id)
    await user.click(info)
    expect(screen.getByText('Wages (Box 1)')).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    expect(screen.queryByText('$178,100')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Adjusted Gross Income' }))
    expect(screen.queryByText('Wages (Box 1)')).not.toBeInTheDocument()
  })
})

describe('row toggling', () => {
  it('toggles from the amount or empty space but not from the info icon', async () => {
    const user = userEvent.setup()
    renderTree()
    await user.click(screen.getByText('$178,100'))
    expect(screen.queryByText('Wages (Box 1)')).not.toBeInTheDocument()
    await user.click(screen.getByText('$178,100'))
    expect(screen.getByText('Wages (Box 1)')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'About Adjusted Gross Income' }))
    expect(screen.getByText('Wages (Box 1)')).toBeInTheDocument()
  })
})

describe('filing status row', () => {
  it('opens the editor from the label button or the value and shows the partner avatar before the value', async () => {
    const user = userEvent.setup()
    const estimate = sampleEstimate()
    const onEditFilingStatus = vi.fn()
    render(<TaxSummaryTree computation={estimate.computation!} onEditFilingStatus={onEditFilingStatus} profile={{ filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'CA', partner: { __typename: 'Owner', id: 'owner-2', name: 'sam' } }} rates={estimate.rates!} />)
    const avatar = screen.getByTitle('Filing with sam')
    expect(avatar).toHaveTextContent('S')
    expect(avatar.parentElement).toHaveTextContent(/^SMarried filing jointly$/)
    await user.click(screen.getByRole('button', { name: 'Filing Status' }))
    await user.click(screen.getByText('Married filing jointly'))
    expect(onEditFilingStatus).toHaveBeenCalledTimes(2)
  })

  it('stays plain text without an edit handler or a partner', () => {
    renderTree('mobile')
    expect(screen.queryByRole('button', { name: 'Filing Status' })).not.toBeInTheDocument()
    expect(screen.queryByTitle(/^Filing with/)).not.toBeInTheDocument()
    expect(screen.getByText('Single')).toBeInTheDocument()
  })
})
