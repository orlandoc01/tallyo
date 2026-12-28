import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { Route, Routes } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { owners } from '../mocks/fixtures'
import { server } from '../mocks/server'
import { resetTaxFixtures, sampleEstimate, TAX_FIXTURE_YEAR, taxEstimateKey, taxEstimates } from '../mocks/taxFixtures'
import { TAXES_PATHS, absoluteRoutePath } from '../routes'
import { deferred, mockGraphqlError, mockQuery } from '../test/msw'
import { LocationDisplay, MobileHeaderActionsHost, renderWithProviders } from '../test/renderWithProviders'
import type { TaxEstimate } from '../types/graphql'
import { TaxesPage } from './TaxesPage'

const mobile = vi.hoisted(() => ({ value: false }))
vi.mock('../hooks/useIsMobile', () => ({ useIsMobile: () => mobile.value }))

const YEAR = TAX_FIXTURE_YEAR
const READ_ONLY = ['read:taxes', 'read:owners']

function renderTaxesPage(route = '/taxes/summary', scopes?: string[]) {
  return renderWithProviders(
    <Routes>
      {TAXES_PATHS.map((path) => <Route element={<TaxesPage />} key={path} path={absoluteRoutePath(path)} />)}
    </Routes>,
    { auth: scopes ? { scopes } : {}, initialEntries: [route], probes: <><LocationDisplay /><MobileHeaderActionsHost /></>, withGraphql: true, withMobileHeader: true },
  )
}

async function waitForEstimate() {
  await screen.findByText(`Year to date · alex · Single · CA`)
}

function setEstimate(estimate: TaxEstimate) {
  taxEstimates.set(taxEstimateKey(estimate.profile.owner.id, estimate.profile.year), estimate)
}

beforeEach(() => {
  mobile.value = false
  resetTaxFixtures()
})

describe('TaxesPage routing', () => {
  it.each([
    ['/taxes', '/taxes/summary'],
    ['/taxes/sources', '/taxes/sources/pay-stubs'],
    ['/taxes/rates', '/taxes/rates/federal'],
    ['/taxes/bogus', '/taxes/summary'],
    ['/taxes/sources/nope?year=2025', '/taxes/sources/pay-stubs?year=2025'],
    ['/taxes/income/extra', '/taxes/income'],
  ])('redirects %s to %s', async (from, to) => {
    renderTaxesPage(from)
    await waitFor(() => expect(screen.getByTestId('location')).toHaveTextContent(to))
  })

  it('renders pill tabs as route links and keeps owner and year in the URL', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    expect(screen.getByRole('tab', { name: 'Summary' })).toHaveAttribute('aria-selected', 'true')
    await user.click(screen.getByRole('tab', { name: 'Income' }))
    expect(screen.getByTestId('location')).toHaveTextContent('/taxes/income')
    await user.click(screen.getByRole('button', { name: `Tax year: ${YEAR}` }))
    await user.click(screen.getByRole('radio', { name: String(YEAR - 2) }))
    expect(screen.getByTestId('location')).toHaveTextContent(`/taxes/income?year=${YEAR - 2}`)
    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    await user.click(screen.getByRole('radio', { name: 'sam' }))
    expect(screen.getByTestId('location')).toHaveTextContent(`year=${YEAR - 2}`)
    expect(screen.getByTestId('location')).toHaveTextContent('owner_id=owner-2')
    await user.click(screen.getByRole('tab', { name: 'Sources' }))
    expect(screen.getByTestId('location')).toHaveTextContent(`/taxes/sources/pay-stubs?year=${YEAR - 2}&owner_id=owner-2`)
  })

  it('carries the search string on every tab, sub-tab and CTA link', async () => {
    const search = '?owner_id=owner-1&year=' + YEAR
    renderTaxesPage('/taxes/sources/other-income' + search)
    await waitForEstimate()
    expect(screen.getByRole('tab', { name: 'Federal' })).toHaveAttribute('href', '/taxes/federal' + search)
    expect(screen.getByRole('tab', { name: 'Capital gains' })).toHaveAttribute('href', '/taxes/sources/capital-gains' + search)
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage('/taxes/summary' + search)
    expect(await screen.findByRole('link', { name: 'Add pay stub' })).toHaveAttribute('href', '/taxes/sources/pay-stubs' + search)
  })
})

describe('TaxesPage empty states', () => {
  it('offers to set up a profile for an owner without one and shows the no-sources card after saving', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/summary?owner_id=owner-2')
    expect(await screen.findByText('No tax profile for sam')).toBeInTheDocument()
    expect(screen.getByText(`Add a filing status and resident state, then enter pay stubs, dividends and other items to start a ${YEAR} estimate.`)).toBeInTheDocument()
    expect(screen.queryByText(/Year to date/)).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Set up tax profile' }))
    await user.type(screen.getByLabelText('Resident state'), 'ca')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText(`No sources yet for ${YEAR}`)).toBeInTheDocument()
    expect(screen.queryByText(/Year to date/)).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Add pay stub' })).toHaveAttribute('href', '/taxes/sources/pay-stubs?owner_id=owner-2')
    expect(screen.queryByText('Total taxes')).not.toBeInTheDocument()
  })

  it('shows the prior-year copy with a disabled import button', async () => {
    renderTaxesPage(`/taxes/summary?year=${YEAR - 1}`)
    expect(await screen.findByText(`Nothing on file for ${YEAR - 1}`)).toBeInTheDocument()
    expect(screen.getByText(`Tallyo only has ${YEAR} pay stubs and dividends for alex. Import a filed return to see ${YEAR - 1}.`)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Import return' })).toBeDisabled()
  })

  it('keeps Sources reachable when a profile has no data yet', async () => {
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage('/taxes/sources/pay-stubs')
    expect(await screen.findByRole('button', { name: 'Add pay stub' })).toBeInTheDocument()
    expect(screen.queryByText(`No sources yet for ${YEAR}`)).not.toBeInTheDocument()
  })

  it('replaces the tabs with a banner when the estimate is unsupported and lets the profile be edited', async () => {
    const user = userEvent.setup()
    const estimate = sampleEstimate()
    setEstimate({ ...estimate, profile: { ...estimate.profile, filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'NY' }, supported: false, rates: null, computation: null })
    renderTaxesPage()
    expect(await screen.findByText(`Estimates for ${YEAR} · Married filing jointly · NY aren't supported yet`)).toBeInTheDocument()
    expect(screen.queryByText('Settlement')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Edit profile' }))
    expect(screen.getByLabelText('Resident state')).toHaveValue('NY')
    await user.selectOptions(screen.getByLabelText('Filing status'), 'SINGLE')
    await user.clear(screen.getByLabelText('Resident state'))
    await user.type(screen.getByLabelText('Resident state'), 'ca')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitForEstimate()
    expect(screen.getByText('Settlement')).toBeInTheDocument()
  })

  it('shows the gate empty state when there are no owners', async () => {
    mockQuery('Owners', { owners: { __typename: 'OwnerList', items: [] } })
    renderTaxesPage()
    expect(await screen.findByText('No owners yet')).toBeInTheDocument()
  })

  it('names the owners query in the error banner and retries it without sending the tax query', async () => {
    const user = userEvent.setup()
    let ownerCalls = 0
    const taxCalls: string[] = []
    server.use(
      graphql.link('/query').query('Owners', () => {
        ownerCalls += 1
        return ownerCalls === 1 ? HttpResponse.json({ errors: [{ message: 'owners down' }] }) : HttpResponse.json({ data: { owners: { __typename: 'OwnerList', items: [{ __typename: 'Owner', id: 'owner-1', name: 'alex' }] } } })
      }),
      graphql.link('/query').query('TaxEstimate', ({ variables }) => {
        taxCalls.push((variables.input as { ownerId: string }).ownerId)
        return HttpResponse.json({ data: { taxEstimate: sampleEstimate() } })
      }),
    )
    renderTaxesPage()
    expect(await screen.findByText(/Failed to load owners: .*owners down/)).toBeInTheDocument()
    expect(taxCalls).toEqual([])
    await user.click(screen.getByRole('button', { name: /retry/i }))
    await waitForEstimate()
    expect(ownerCalls).toBe(2)
    expect(taxCalls).toEqual(['owner-1'])
  })

  it('offers Edit profile on the no-sources card and hides it for read-only sessions on the banner', async () => {
    const user = userEvent.setup()
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage()
    await user.click(await screen.findByRole('button', { name: 'Edit profile' }))
    expect(screen.getByRole('dialog', { name: 'Tax profile' })).toBeInTheDocument()
    expect(screen.getByLabelText('Resident state')).toHaveValue('CA')
  })

  it('shows the unsupported banner without Edit profile for a read-only session', async () => {
    const estimate = sampleEstimate()
    setEstimate({ ...estimate, profile: { ...estimate.profile, residentState: 'NY' }, supported: false, rates: null, computation: null })
    renderTaxesPage('/taxes/summary', READ_ONLY)
    expect(await screen.findByText(/aren't supported yet/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Edit profile' })).not.toBeInTheDocument()
  })

  it('shows the safe-harbor shortfall when withholding falls short', async () => {
    const estimate = sampleEstimate()
    estimate.computation!.federal = { ...estimate.computation!.federal, withheld: 20000, owed: 10776, safeHarborShortfall: 7698.4 }
    setEstimate(estimate)
    renderTaxesPage('/taxes/federal')
    await waitForEstimate()
    expect(screen.getByText('$10,776.00')).toHaveClass('text-negative')
    renderTaxesPage('/taxes/summary')
    const settlement = (await screen.findAllByText('Settlement'))[0].closest('div')!.parentElement!
    expect(within(settlement).getByText('$7,698.40')).toHaveClass('text-negative')
    expect(within(settlement).queryByText('On track')).not.toBeInTheDocument()
  })

  it('leaves a zero Owed stat neutral', async () => {
    const estimate = sampleEstimate()
    estimate.computation!.totals.totalOwed = 0
    setEstimate(estimate)
    renderTaxesPage()
    await waitForEstimate()
    const owed = screen.getByText('Owed').nextSibling as HTMLElement
    expect(owed).toHaveTextContent('$0.00')
    expect(owed.querySelector('span')).not.toHaveClass('text-positive')
    expect(owed.querySelector('span')).not.toHaveClass('text-negative')
  })

  it('subtitles the state bracket table with only the filing status when there is no note', async () => {
    const user = userEvent.setup()
    const estimate = sampleEstimate()
    estimate.rates!.state.note = null
    setEstimate(estimate)
    renderTaxesPage('/taxes/rates/state')
    await waitForEstimate()
    expect(screen.getByRole('heading', { name: 'Income tax brackets' }).nextSibling).toHaveTextContent(/^Single$/)
    await user.click(screen.getAllByRole('tab', { name: 'Federal' })[1])
    expect(await screen.findByText('LTCG / qualified dividend brackets')).toBeInTheDocument()
  })

  it('closes the owner dropdown when the year dropdown opens', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    expect(screen.getByRole('radio', { name: 'sam' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: `Tax year: ${YEAR}` }))
    expect(screen.queryByRole('radio', { name: 'sam' })).not.toBeInTheDocument()
    expect(screen.getByRole('radio', { name: String(YEAR - 1) })).toBeInTheDocument()
  })

  it('keeps the estimate rendered while a same-variables refetch after a mutation is pending', async () => {
    const user = userEvent.setup()
    let calls = 0
    let release!: () => void
    server.use(graphql.link('/query').query('TaxEstimate', async () => {
      calls += 1
      if (calls > 1) await new Promise<void>((resolve) => { release = resolve })
      return HttpResponse.json({ data: { taxEstimate: sampleEstimate() } })
    }))
    renderTaxesPage('/taxes/sources/estimated-payments')
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Q3 voucher')
    await user.type(screen.getByLabelText('Amount'), '500{Enter}')
    await waitFor(() => expect(calls).toBe(2))
    expect(screen.getByText(/Year to date/)).toBeInTheDocument()
    expect(screen.queryByText('Loading tax estimate')).not.toBeInTheDocument()
    release()
    await waitFor(() => expect(screen.queryByLabelText('Description')).not.toBeInTheDocument())
  })

  it('shows the error state with a working retry', async () => {
    const user = userEvent.setup()
    let calls = 0
    server.use(graphql.link('/query').query('TaxEstimate', () => {
      calls += 1
      return calls === 1 ? HttpResponse.json({ errors: [{ message: 'boom' }] }) : HttpResponse.json({ data: { taxEstimate: sampleEstimate() } })
    }))
    renderTaxesPage()
    expect(await screen.findByText(/Failed to load tax estimate: .*boom/)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /retry/i }))
    await waitForEstimate()
  })
})

describe('TaxesPage tabs', () => {
  it('renders the summary with stats, tree, caption with Edit profile, and settlement using the state code', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    expect(screen.getByText('Total taxes').nextSibling).toHaveTextContent('$58,202')
    expect(screen.getByText('Federal income tax', { selector: 'div' }).nextSibling).toHaveTextContent('$30,476')
    expect(screen.getByText('CA', { selector: 'div' }).nextSibling).toHaveTextContent('$11,616')
    screen.getAllByText('($2,907.84)').forEach((cell) => expect(cell).toHaveClass('text-positive'))
    expect(screen.getByText('CA Income Tax')).toBeInTheDocument()
    const settlement = screen.getByText('Settlement').closest('div')!.parentElement!
    expect(within(settlement).getByText('Federal payroll (Medicare + Social Security)')).toBeInTheDocument()
    expect(within(settlement).getByText('CA income tax')).toBeInTheDocument()
    expect(within(settlement).getByText('CA SDI')).toBeInTheDocument()
    expect(within(settlement).getByText('Federal safe harbor')).toBeInTheDocument()
    expect(within(settlement).getByText('On track')).toHaveClass('text-positive')
    expect(within(settlement).getByText('($2,524.00)')).toHaveClass('text-positive')
    await user.click(screen.getByRole('button', { name: 'Edit profile' }))
    expect(screen.getByRole('dialog', { name: 'Tax profile' })).toBeInTheDocument()
    expect(screen.getByLabelText('Resident state')).toHaveValue('CA')
  })

  it('colours owed amounts red and leaves a zero balance neutral', async () => {
    const estimate = sampleEstimate()
    estimate.computation!.totals.totalOwed = 1234.56
    estimate.computation!.federal.owed = 0.004
    setEstimate(estimate)
    renderTaxesPage()
    await waitForEstimate()
    expect(screen.getAllByText('$1,234.56')).toHaveLength(2)
    screen.getAllByText('$1,234.56').forEach((cell) => expect(cell).toHaveClass('text-negative'))
    const zero = screen.getAllByText('$0.00').find((cell) => cell.previousElementSibling?.textContent === '$33,000.00')
    expect(zero).not.toHaveClass('text-positive')
    expect(zero).not.toHaveClass('text-negative')
  })

  it('masks every money value in privacy mode and keeps the param across tabs', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Hide amounts' }).at(-1)!)
    expect(screen.getByTestId('location')).toHaveTextContent('hide_amounts=true')
    expect(screen.queryByText('$58,202')).not.toBeInTheDocument()
    expect(screen.queryByText('$30,476.00')).not.toBeInTheDocument()
    expect(screen.getByText('Total taxes').nextSibling).toHaveTextContent('$••,•••')
    await user.click(screen.getByRole('tab', { name: 'Income' }))
    expect(screen.getByTestId('location')).toHaveTextContent('/taxes/income?hide_amounts=true')
    expect(await screen.findByText('Medicare wages (Box 5)')).toBeInTheDocument()
    expect(screen.queryByText('$180,000.00')).not.toBeInTheDocument()
  })

  it('renders the income reconciliation with state-code labels', async () => {
    renderTaxesPage('/taxes/income')
    await waitForEstimate()
    expect(screen.getByText('CA-exempt dividends (US govt obligations)')).toBeInTheDocument()
    expect(screen.getByText('Taxable wages (Box 1 / Box 16)')).toBeInTheDocument()
    expect(screen.getAllByText('$165,000.00')).toHaveLength(2)
    expect(screen.getByText('-$6,000.00')).toBeInTheDocument()
  })

  it('renders the federal walk and payroll table with rate-derived labels', async () => {
    renderTaxesPage('/taxes/federal')
    await waitForEstimate()
    expect(screen.getByText('Preferential tax (0 / 15 / 20% stacked on ordinary)')).toBeInTheDocument()
    expect(screen.getByText('Federal payroll tax')).toBeInTheDocument()
    expect(screen.getByText('Medicare 1.45%')).toBeInTheDocument()
    expect(screen.getByText('Social Security 6.2% to wage base')).toBeInTheDocument()
    expect(screen.getByText('Payroll net owed / (excess withheld)')).toBeInTheDocument()
  })

  it('renders the state tab under a single state pill', async () => {
    renderTaxesPage('/taxes/state')
    await waitForEstimate()
    expect(screen.getByRole('tab', { name: 'CA' })).toHaveAttribute('href', '/taxes/state')
    expect(screen.getByText('CA AGI')).toBeInTheDocument()
    expect(screen.getByText('CA income tax withheld')).toBeInTheDocument()
    expect(screen.getByText('CA owed / (refund)')).toBeInTheDocument()
    expect(screen.getByText('CA SDI withheld')).toBeInTheDocument()
  })

  it('derives every state label from a non-CA profile', async () => {
    const estimate = sampleEstimate()
    estimate.profile.residentState = 'NY'
    estimate.rates!.state = { ...estimate.rates!.state, state: 'NY', incomeBrackets: [], note: null, sdiRate: 0 }
    estimate.computation!.state = { ...estimate.computation!.state, state: 'NY', incomeTax: 0 }
    setEstimate(estimate)
    renderTaxesPage('/taxes/state')
    await screen.findByText('Year to date · alex · Single · NY')
    expect(screen.getByRole('tab', { name: 'NY' })).toBeInTheDocument()
    expect(screen.getByText('NY AGI')).toBeInTheDocument()
    expect(screen.getByText('NY SDI withheld')).toBeInTheDocument()
    expect(document.body.textContent).not.toMatch(/\bCA\b/)
  })

  it('renders every sources sub-tab', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/sources/pay-stubs')
    await waitForEstimate()
    expect(screen.getByText('Acme Corp')).toBeInTheDocument()
    expect(screen.getAllByText('Box 17 — CA income tax withheld')).toHaveLength(2)
    await user.click(screen.getByRole('tab', { name: 'Other income' }))
    expect(await screen.findByText('Dividends')).toBeInTheDocument()
    expect(screen.getByText('Treasury Index · Bank One')).toBeInTheDocument()
    expect(screen.getAllByText('100%')).toHaveLength(3)
    expect(screen.getByText('Other wages / adjustments')).toBeInTheDocument()
    await user.click(screen.getByRole('tab', { name: 'Capital gains' }))
    expect(await screen.findByText('Short-term capital gain / (loss)')).toBeInTheDocument()
    expect(screen.getAllByText('-$8,000.00')).toHaveLength(2)
    await user.click(screen.getByRole('tab', { name: 'Estimated payments' }))
    expect(await screen.findByText('Federal (IRS)')).toBeInTheDocument()
    expect(screen.getByText('CA estimated payments')).toBeInTheDocument()
  })

  it('refetches the estimate after a mutation so the new line appears', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/sources/estimated-payments')
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Add line item' })[0])
    await user.type(screen.getByLabelText('Description'), 'Q3 voucher')
    await user.type(screen.getByLabelText('Amount'), '500{Enter}')
    expect(await screen.findByRole('button', { name: 'Edit Q3 voucher' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Q3 voucher' }))
    await waitFor(() => expect(screen.queryByText('Q3 voucher')).not.toBeInTheDocument())
  })

  it('hides every write control for a read-only session', async () => {
    renderTaxesPage('/taxes/sources/other-income', READ_ONLY)
    await waitForEstimate()
    expect(screen.queryByRole('button', { name: 'Edit profile' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Add/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Remove/ })).not.toBeInTheDocument()
    expect(screen.getByText('Treasury Index · Bank One').tagName).toBe('SPAN')
    renderTaxesPage('/taxes/summary?owner_id=owner-2', READ_ONLY)
    expect(await screen.findByText('No tax profile for sam')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Set up tax profile' })).not.toBeInTheDocument()
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage('/taxes/summary?owner_id=owner-1', READ_ONLY)
    expect(await screen.findByText(`No sources yet for ${YEAR}`)).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Add pay stub' })).not.toBeInTheDocument()
    renderTaxesPage('/taxes/sources/pay-stubs?owner_id=owner-1', READ_ONLY)
    await waitFor(() => expect(screen.getAllByRole('tab', { name: 'Pay stubs' }).length).toBeGreaterThan(0))
    expect(screen.queryByRole('button', { name: 'Add pay stub' })).not.toBeInTheDocument()
  })

  it('renders both rate sets with manual badges and bracket tables', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/rates/federal')
    await waitForEstimate()
    expect(screen.getByText('Standard deduction (single)')).toBeInTheDocument()
    expect(screen.getAllByText('manual')).toHaveLength(17)
    expect(screen.getByText('SALT deduction cap (single)')).toBeInTheDocument()
    expect(screen.getByText('$40,400')).toBeInTheDocument()
    expect(screen.getByText('SALT phase-down threshold (single)')).toBeInTheDocument()
    expect(screen.getByText('SALT phase-down rate (single)')).toBeInTheDocument()
    expect(screen.getByText('SALT deduction floor (single)')).toBeInTheDocument()
    expect(screen.getByText('Charitable gift floor')).toBeInTheDocument()
    expect(screen.getByText('0.5% of AGI')).toBeInTheDocument()
    expect(screen.getByText('Medical expense floor')).toBeInTheDocument()
    expect(screen.getByText('7.5% of AGI')).toBeInTheDocument()
    expect(screen.getByText('LTCG / qualified dividend brackets')).toBeInTheDocument()
    expect(screen.getAllByText('and up')).toHaveLength(2)
    expect(screen.getByText('$192,979')).toBeInTheDocument()
    await user.click(screen.getByRole('tab', { name: 'CA' }))
    expect(await screen.findByText('Single · Top row includes the 1% Mental Health Services surcharge')).toBeInTheDocument()
    expect(screen.getByText('13.3%')).toBeInTheDocument()
  })

  it('shows the spinner instead of the previous owner while a switch is pending', async () => {
    const user = userEvent.setup()
    const gate = deferred()
    server.use(graphql.link('/query').query('TaxEstimate', async ({ variables }) => {
      const input = variables.input as { ownerId: string; year: number }
      if (input.ownerId === 'owner-2') await gate.wait()
      return HttpResponse.json({ data: { taxEstimate: input.ownerId === 'owner-1' ? sampleEstimate() : null } })
    }))
    renderTaxesPage()
    await waitForEstimate()
    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    await user.click(screen.getByRole('radio', { name: 'sam' }))
    expect(await screen.findByText('Loading tax estimate')).toBeInTheDocument()
    expect(screen.queryByText(/Year to date/)).not.toBeInTheDocument()
    gate.resolve()
    expect(await screen.findByText('No tax profile for sam')).toBeInTheDocument()
  })
})

describe('TaxesPage filing status', () => {
  async function fileJointlyWithSam(user: ReturnType<typeof userEvent.setup>) {
    await user.click(screen.getByRole('button', { name: 'Filing Status' }))
    const dialog = screen.getByRole('dialog', { name: 'Filing status' })
    await user.click(within(dialog).getByRole('button', { name: 'Status: Single' }))
    await user.click(within(dialog).getByRole('radio', { name: 'Married filing jointly' }))
    await user.click(within(dialog).getByRole('button', { name: 'sam' }))
    await user.click(within(dialog).getByRole('button', { name: 'Save' }))
    await screen.findByText('Year to date · alex · Married filing jointly with sam · CA')
  }

  it('pairs two owners from the summary row, mirrors the partner profile and merges the joint estimate', async () => {
    const user = userEvent.setup()
    const samStub = { ...sampleEstimate().payStubs[1], id: 'tax-stub-9', owner: owners[1], employer: 'Initech' }
    renderTaxesPage()
    await waitForEstimate()
    await fileJointlyWithSam(user)
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Filing with sam' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filing Status' })).toHaveFocus()
    const mirror = taxEstimates.get(taxEstimateKey('owner-2', YEAR))!
    expect(mirror.profile).toMatchObject({ filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'CA', partner: { id: 'owner-1' } })
    mirror.payStubs.push(samStub)
    mirror.deductions.push({ ...sampleEstimate().deductions[0], id: 'tax-deduction-9', owner: owners[1], name: 'Vehicle fee' })
    taxEstimates.get(taxEstimateKey('owner-1', YEAR))!.computation!.federal.deductionMethod = 'ITEMIZED'

    await user.click(screen.getByRole('tab', { name: 'Rates' }))
    expect(await screen.findByText('Standard deduction (MFJ)')).toBeInTheDocument()
    expect(screen.getByText('NIIT threshold (MFJ)')).toBeInTheDocument()
    expect(screen.getByText('$32,200')).toBeInTheDocument()
    expect(screen.getAllByText('Married filing jointly')).toHaveLength(2)

    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    await user.click(screen.getByRole('radio', { name: 'sam' }))
    expect(await screen.findByText('Year to date · sam · Married filing jointly with alex · CA')).toBeInTheDocument()
    await user.click(screen.getByRole('tab', { name: 'Sources' }))
    expect(await screen.findByRole('heading', { name: 'sam Initech' })).toBeInTheDocument()
    expect(screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual(['SInitech', 'AAcme Corp', 'AGlobex'])
    expect(screen.getAllByRole('img', { name: 'alex' })).toHaveLength(2)
    expect(screen.getAllByRole('img', { name: 'sam' })).toHaveLength(1)

    await user.click(screen.getByRole('tab', { name: 'Federal' }))
    expect((await screen.findAllByRole('button', { name: /^Edit .+ (fee|tax|interest|bank)$/ })).map((button) => button.getAttribute('aria-label'))).toEqual(['Edit Vehicle fee', 'Edit County property tax', 'Edit Home loan interest', 'Edit Food bank'])
  })

  it('refreshes a spouse viewed before the pairing, in both directions', async () => {
    const user = userEvent.setup()
    const switchOwner = async (from: string, to: string) => {
      await user.click(screen.getByRole('button', { name: `Owner: ${from}` }))
      await user.click(screen.getByRole('radio', { name: to }))
    }
    renderTaxesPage('/taxes/summary?owner_id=owner-2')
    expect(await screen.findByText('No tax profile for sam')).toBeInTheDocument()
    await switchOwner('sam', 'alex')
    await waitForEstimate()
    await fileJointlyWithSam(user)
    await switchOwner('alex', 'sam')
    expect(await screen.findByText('Year to date · sam · Married filing jointly with alex · CA')).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Filing with alex' })).toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Filing Status' }))
    await user.click(screen.getByRole('button', { name: 'Status: Married filing jointly' }))
    await user.click(screen.getByRole('radio', { name: 'Single' }))
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText(`No sources yet for ${YEAR}`)).toBeInTheDocument()
    await switchOwner('sam', 'alex')
    await waitForEstimate()
    expect(screen.queryByRole('img', { name: 'Filing with sam' })).not.toBeInTheDocument()
  })

  it('un-pairs the former partner when an owner re-pairs with a third owner', async () => {
    const user = userEvent.setup()
    owners.push({ __typename: 'Owner', id: 'owner-3', name: 'Lena' })
    try {
      renderTaxesPage()
      await waitForEstimate()
      await fileJointlyWithSam(user)
      await user.click(screen.getByRole('button', { name: 'Filing Status' }))
      await user.click(screen.getByRole('button', { name: 'Lena' }))
      await user.click(screen.getByRole('button', { name: 'Save' }))
      expect(await screen.findByText('Year to date · alex · Married filing jointly with Lena · CA')).toBeInTheDocument()
      expect(taxEstimates.get(taxEstimateKey('owner-2', YEAR))!.profile).toMatchObject({ filingStatus: 'SINGLE', partner: null })
      expect(taxEstimates.get(taxEstimateKey('owner-3', YEAR))!.profile).toMatchObject({ filingStatus: 'MARRIED_FILING_JOINTLY', partner: { id: 'owner-1' } })
    } finally {
      owners.splice(owners.findIndex((owner) => owner.id === 'owner-3'), 1)
    }
  })

  it('opens the editor from the no-sources card and returns focus to its button', async () => {
    const user = userEvent.setup()
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage()
    await user.click(await screen.findByRole('button', { name: 'Filing status' }))
    expect(screen.getByRole('dialog', { name: 'Filing status' })).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filing status' })).toHaveFocus()
  })

  it('reverts the former partner to Single when the pairing is dropped', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    await fileJointlyWithSam(user)
    await user.click(screen.getByRole('button', { name: 'Filing Status' }))
    expect(screen.getByRole('button', { name: 'sam' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(screen.getByRole('button', { name: 'Status: Married filing jointly' }))
    await user.click(screen.getByRole('radio', { name: 'Head of household' }))
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText('Year to date · alex · Head of household · CA')).toBeInTheDocument()
    expect(screen.queryByTitle('Filing with sam')).not.toBeInTheDocument()
    expect(taxEstimates.get(taxEstimateKey('owner-2', YEAR))!.profile).toMatchObject({ filingStatus: 'SINGLE', residentState: 'CA', partner: null })
  })

  it('keeps the partner when the profile modal changes only the resident state, and mirrors the state', async () => {
    const user = userEvent.setup()
    renderTaxesPage()
    await waitForEstimate()
    await fileJointlyWithSam(user)
    await user.click(screen.getByRole('button', { name: 'Edit profile' }))
    await user.clear(screen.getByLabelText('Resident state'))
    await user.type(screen.getByLabelText('Resident state'), 'ny')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText(`Estimates for ${YEAR} · Married filing jointly · NY aren't supported yet`)).toBeInTheDocument()
    expect(taxEstimates.get(taxEstimateKey('owner-2', YEAR))!.profile).toMatchObject({ filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'NY', partner: { id: 'owner-1' } })
  })

  it('does not open the editor for a read-only session', async () => {
    renderTaxesPage('/taxes/summary', READ_ONLY)
    await waitForEstimate()
    expect(screen.getByText('Filing Status')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Filing Status' })).not.toBeInTheDocument()
  })
})

describe('TaxesPage inline source editing', () => {
  it('keeps one alert per failed row and clears each only from its own row', async () => {
    const user = userEvent.setup()
    const stub = sampleEstimate().payStubs[0]
    server.use(graphql.link('/query').mutation('UpdateTaxPayStub', ({ variables }) => {
      const input = variables.input as Record<string, unknown>
      return 'federalWithheld' in input
        ? HttpResponse.json({ errors: [{ message: 'stub is locked' }] })
        : HttpResponse.json({ data: { updateTaxPayStub: { __typename: 'UpdateTaxPayStubPayload', payStub: stub } } })
    }))
    renderTaxesPage('/taxes/sources/pay-stubs')
    await waitForEstimate()
    const editBox = async (name: string, card: number, value: string) => {
      await user.click(screen.getAllByRole('button', { name })[card])
      await user.clear(screen.getByLabelText('Amount'))
      await user.type(screen.getByLabelText('Amount'), value)
      await user.click(screen.getByRole('heading', { name: 'alex Globex' }))
    }
    await editBox('Edit Box 2 — Federal income tax withheld', 0, '24500')
    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(1))
    await user.keyboard('{Escape}')
    await editBox('Edit Box 2 — Federal income tax withheld', 1, '9500')
    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(2))
    await user.keyboard('{Escape}')
    await editBox('Edit Box 17 — CA income tax withheld', 1, '3500')
    await waitFor(() => expect(screen.getAllByRole('button', { name: 'Edit Box 17 — CA income tax withheld' })[1]).not.toHaveAttribute('aria-disabled'))
    expect(screen.getAllByRole('alert')).toHaveLength(2)
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    expect(screen.getAllByRole('alert')).toHaveLength(1)
  })

  it('drops the alert when switching to an owner whose estimate is already cached', async () => {
    const user = userEvent.setup()
    const estimate = sampleEstimate()
    setEstimate({ ...estimate, profile: { ...estimate.profile, id: 'tax-profile-2', owner: owners[1] }, payStubs: [], dividends: [], items: [{ ...estimate.items[0], id: 'tax-item-9', owner: owners[1] }] })
    mockGraphqlError('UpdateTaxPayStub', 'stub is locked', { kind: 'mutation' })
    renderTaxesPage('/taxes/sources/pay-stubs?owner_id=owner-2')
    await screen.findByText('Year to date · sam · Single · CA')
    await user.click(screen.getByRole('button', { name: 'Owner: sam' }))
    await user.click(screen.getByRole('radio', { name: 'alex' }))
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '24500')
    await user.click(screen.getByRole('heading', { name: 'alex Globex' }))
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await user.keyboard('{Escape}')
    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    await user.click(screen.getByRole('radio', { name: 'sam' }))
    await screen.findByText('Year to date · sam · Single · CA')
    expect(screen.queryByText('Loading tax estimate')).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('still reports a save that fails after the user switched tabs, until dismissed', async () => {
    const user = userEvent.setup()
    mockGraphqlError('UpdateTaxPayStub', 'stub is locked', { kind: 'mutation' })
    renderTaxesPage('/taxes/sources/pay-stubs')
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 2 — Federal income tax withheld' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '24500')
    await user.click(screen.getByRole('tab', { name: 'Other income' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Acme Corp · Box 2 — Federal income tax withheld: .*stub is locked/)
    expect(screen.getByText('Dividends')).toBeInTheDocument()
    await user.click(screen.getByRole('tab', { name: 'Summary' }))
    expect(screen.getByRole('alert')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })


  it('saves a pay stub box on blur and shows the refetched value', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/sources/pay-stubs')
    await waitForEstimate()
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 12D — 401(k) elective deferrals' })[0])
    await user.clear(screen.getByLabelText('Amount'))
    await user.type(screen.getByLabelText('Amount'), '20500')
    await user.click(screen.getByRole('heading', { name: 'alex Acme Corp' }))
    expect(await screen.findByText('$20,500.00')).toBeInTheDocument()
    expect(screen.getAllByText('$99,500.00')).toHaveLength(2)
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
    await waitFor(() => expect(screen.getAllByRole('button', { name: 'Edit Box 12D — 401(k) elective deferrals' })[0]).not.toHaveAttribute('aria-disabled'))
    await user.click(screen.getAllByRole('button', { name: 'Edit Box 12D — 401(k) elective deferrals' })[0])
    expect(screen.getByLabelText('Amount')).toHaveValue('20500')
  })
})

describe('TaxesPage deduction', () => {
  it('shows Deduction with the switch in place of the standard deduction line, and follows the server after a change', async () => {
    const user = userEvent.setup()
    renderTaxesPage('/taxes/federal')
    await waitForEstimate()
    expect(screen.getByText('Deduction')).toBeInTheDocument()
    expect(screen.queryByText('Standard deduction')).not.toBeInTheDocument()
    expect(screen.getByRole('radio', { name: 'Standard' })).toBeChecked()
    expect(screen.getByText('Itemizing would deduct $15,550 more')).toBeInTheDocument()
    expect(screen.queryByText('Food bank')).not.toBeInTheDocument()
    await user.click(screen.getByRole('radio', { name: 'Itemized' }))
    expect(await screen.findByText('Food bank')).toBeInTheDocument()
    expect(screen.getByRole('radio', { name: 'Itemized' })).toBeChecked()
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Standard' })).not.toHaveAttribute('aria-disabled'))
    expect(screen.getByText('-$31,649.50')).toBeInTheDocument()
    expect(screen.getByText('$15,550 more than standard')).toBeInTheDocument()
  })

  it('adds, moves and removes a line through the stub', async () => {
    const user = userEvent.setup()
    const estimate = sampleEstimate()
    Object.assign(estimate.profile, { deductionMethod: 'ITEMIZED' })
    Object.assign(estimate.computation!.federal, { deductionMethod: 'ITEMIZED', deduction: 31649.5 })
    setEstimate(estimate)
    renderTaxesPage('/taxes/federal')
    await waitForEstimate()
    await user.click(screen.getByRole('button', { name: 'Add line item' }))
    await user.selectOptions(screen.getByLabelText('Category'), 'Medical and dental')
    await user.type(screen.getByLabelText('Amount'), '420{Enter}')
    const added = await screen.findByRole('button', { name: 'Edit Medical and dental' })
    expect(within(added.parentElement!).getByText('Medical')).toBeInTheDocument()
    await user.click(added)
    await user.selectOptions(screen.getByLabelText('Category'), 'Other deductions')
    await user.keyboard('{Enter}')
    await waitFor(() => expect(within(screen.getByRole('button', { name: 'Edit Medical and dental' }).parentElement!).getByText('Other')).toBeInTheDocument())
    await user.click(screen.getByRole('button', { name: 'Remove Medical and dental' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Edit Medical and dental' })).not.toBeInTheDocument())
    expect(screen.getByText('Food bank')).toBeInTheDocument()
  })

  it('reports a failed change in the page alert and keeps the server method', async () => {
    const user = userEvent.setup()
    mockGraphqlError('SetTaxDeductionMethod', 'profile is locked', { kind: 'mutation' })
    renderTaxesPage('/taxes/federal')
    await waitForEstimate()
    await user.click(screen.getByRole('radio', { name: 'Itemized' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Deduction method: .*profile is locked/)
    expect(screen.getByRole('radio', { name: 'Standard' })).toBeChecked()
  })

  it('shows a read-only session the method as the label, without the switch', async () => {
    renderTaxesPage('/taxes/federal?owner_id=owner-1', READ_ONLY)
    await waitForEstimate()
    expect(screen.getByText('Standard deduction')).toBeInTheDocument()
    expect(screen.queryByRole('radiogroup', { name: 'Deduction method' })).not.toBeInTheDocument()
  })
})

describe('TaxesPage mobile', () => {
  it('shows the filing status and partner read-only', async () => {
    const estimate = sampleEstimate()
    setEstimate({ ...estimate, profile: { ...estimate.profile, filingStatus: 'MARRIED_FILING_SEPARATELY', partner: owners[1] } })
    mobile.value = true
    renderTaxesPage()
    expect(await screen.findByText('Married filing separately')).toBeInTheDocument()
    expect(screen.getByTitle('Filing with sam')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Filing Status' })).not.toBeInTheDocument()
  })

  it('renders the picker header, a hide-amounts action and a collapsed tree without tabs', async () => {
    const user = userEvent.setup()
    mobile.value = true
    renderTaxesPage()
    expect(await screen.findByText('$58,202')).toBeInTheDocument()
    expect(screen.queryByRole('tab')).not.toBeInTheDocument()
    expect(screen.queryByText('Settlement')).not.toBeInTheDocument()
    expect(screen.queryByText('Wages (Box 1)')).not.toBeInTheDocument()
    expect(screen.queryByText(/Year to date/)).not.toBeInTheDocument()
    expect(screen.getByText('Total Taxes')).toBeInTheDocument()
    await user.click(within(screen.getByTestId('mobile-header-actions')).getByRole('button', { name: 'Hide amounts' }))
    expect(screen.queryByText('$58,202')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Owner: alex' }))
    await user.click(within(screen.getByRole('dialog', { name: 'Owner' })).getByRole('radio', { name: 'sam' }))
    expect(screen.getByTestId('location')).toHaveTextContent('owner_id=owner-2')
    expect(await screen.findByText('No tax profile for sam')).toBeInTheDocument()
    expect(screen.getByText('Set up a tax profile on desktop to start an estimate.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Set up tax profile' })).not.toBeInTheDocument()
  })

  it('shows the mobile no-sources copy and tolerates a null computation', async () => {
    mobile.value = true
    setEstimate({ ...sampleEstimate(), payStubs: [], dividends: [], items: [], hasSourceData: false })
    renderTaxesPage()
    expect(await screen.findByText(`No sources yet for ${YEAR}`)).toBeInTheDocument()
    expect(screen.getByText('Add a pay stub, dividend or line item under Sources on desktop.')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Add pay stub' })).not.toBeInTheDocument()
    setEstimate({ ...sampleEstimate(), computation: null })
    renderTaxesPage('/taxes/summary?owner_id=owner-1')
    await waitFor(() => expect(screen.getAllByRole('button', { name: 'Owner: alex' }).length).toBeGreaterThan(1))
    expect(screen.queryByText('Total Taxes')).not.toBeInTheDocument()
  })

  it('switches year from the picker sheet and shows the prior-year copy without the import sentence', async () => {
    const user = userEvent.setup()
    mobile.value = true
    renderTaxesPage()
    await screen.findByText('$58,202')
    await user.click(screen.getByRole('button', { name: `Tax year: ${YEAR}` }))
    await user.click(within(screen.getByRole('dialog', { name: 'Tax year' })).getByRole('radio', { name: String(YEAR - 1) }))
    expect(screen.getByTestId('location')).toHaveTextContent(`year=${YEAR - 1}`)
    expect(await screen.findByText(`Nothing on file for ${YEAR - 1}`)).toBeInTheDocument()
    expect(screen.getByText(`Tallyo only has ${YEAR} pay stubs and dividends for alex.`)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Import return' })).not.toBeInTheDocument()
  })
})
