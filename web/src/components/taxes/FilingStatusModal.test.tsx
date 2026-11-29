import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { useTaxMutations } from '../../hooks/useTaxMutations'
import { owners } from '../../mocks/fixtures'
import type { Owner, TaxProfile } from '../../types/graphql'
import { captureMutation, mockGraphqlError } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { FilingStatusModal } from './FilingStatusModal'

type Profile = Pick<TaxProfile, 'owner' | 'year' | 'filingStatus' | 'residentState' | 'partner'>

const PROFILE: Profile = { owner: owners[0], year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partner: null }

function Harness({ onClose, owners: ownerList, profile }: { onClose: () => void; owners: Owner[]; profile: Profile }) {
  const { setTaxProfile } = useTaxMutations()
  return <FilingStatusModal onClose={onClose} owners={ownerList} profile={profile} setTaxProfile={setTaxProfile} />
}

function OpenerHarness() {
  const [open, setOpen] = useState(false)
  return <><button onClick={() => setOpen(true)} type="button">Open</button>{open ? <Harness onClose={() => setOpen(false)} owners={owners} profile={PROFILE} /> : null}</>
}

function renderModal(profile: Profile = PROFILE, ownerList: Owner[] = owners) {
  const onClose = vi.fn()
  render(<Harness onClose={onClose} owners={ownerList} profile={profile} />, { wrapper: GraphqlTestProvider })
  return onClose
}

function captureSetProfile() {
  const profile = { __typename: 'TaxProfile', id: 'tax-profile-1', owner: owners[0], year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partner: null, updatedAt: '2026-10-18T00:00:00Z' }
  return captureMutation('SetTaxProfile', { setTaxProfile: { __typename: 'SetTaxProfilePayload', profile, affectedProfiles: [] } })
}

async function pickStatus(user: ReturnType<typeof userEvent.setup>, label: string) {
  await user.click(screen.getByRole('button', { name: /^Status:/ }))
  await user.click(screen.getByRole('radio', { name: label }))
}

describe('FilingStatusModal', () => {
  it('lists the statuses in order, closes the list on pick and shows the partner box only for a married status', async () => {
    const user = userEvent.setup()
    renderModal()
    expect(screen.getByText('2026 · alex · brackets, deductions and thresholds update on save')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Status: Single' })).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'Status: Single' }))
    expect(screen.getAllByRole('radio').map((option) => option.textContent)).toEqual(['Single', 'Married filing jointly', 'Married filing separately', 'Head of household'])
    expect(screen.getByRole('radio', { name: 'Single' })).toBeChecked()
    expect(screen.queryByText('Filing with')).not.toBeInTheDocument()
    await user.click(screen.getByRole('radio', { name: 'Married filing jointly' }))
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Status: Married filing jointly' })).toHaveFocus()
    expect(screen.getByText('Filing with')).toBeInTheDocument()
    expect(screen.getByText('Their pay stubs, dividends and gains are combined on one return.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'alex' })).not.toBeInTheDocument()
    await pickStatus(user, 'Married filing separately')
    expect(screen.getByText('Thresholds are halved; their income stays on their own return.')).toBeInTheDocument()
    await pickStatus(user, 'Head of household')
    expect(screen.queryByText('Filing with')).not.toBeInTheDocument()
  })

  it('keeps Save disabled for a married status until a partner is picked, then saves the partner', async () => {
    const user = userEvent.setup()
    const setProfile = captureSetProfile()
    const onClose = renderModal()
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled()
    await pickStatus(user, 'Married filing jointly')
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    const chip = screen.getByRole('button', { name: 'sam' })
    expect(chip).toHaveAttribute('aria-pressed', 'false')
    await user.click(chip)
    expect(chip).toHaveAttribute('aria-pressed', 'true')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-1', year: 2026, filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'CA', partnerOwnerId: 'owner-2' }))
    await waitFor(() => expect(onClose).toHaveBeenCalledOnce())
  })

  it('saves a married status without a partner when there is no other owner to pick', async () => {
    const user = userEvent.setup()
    const setProfile = captureSetProfile()
    renderModal(PROFILE, [owners[0]])
    await pickStatus(user, 'Married filing separately')
    expect(screen.queryByText('Filing with')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled()
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-1', year: 2026, filingStatus: 'MARRIED_FILING_SEPARATELY', residentState: 'CA', partnerOwnerId: null }))
  })

  it('prefills the current partner and clears it when the status stops being married', async () => {
    const user = userEvent.setup()
    const setProfile = captureSetProfile()
    renderModal({ ...PROFILE, filingStatus: 'MARRIED_FILING_JOINTLY', partner: owners[1] })
    expect(screen.getByRole('button', { name: 'sam' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled()
    await pickStatus(user, 'Single')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-1', year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partnerOwnerId: null }))
  })

  it('cancels on Escape or an outside click, closing an open status list first', async () => {
    const user = userEvent.setup()
    const setProfile = captureSetProfile()
    const onClose = renderModal()
    await user.click(screen.getByRole('button', { name: 'Status: Single' }))
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Status: Single' })).toHaveFocus()
    expect(onClose).not.toHaveBeenCalled()
    await user.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledTimes(1)
    await user.click(screen.getByRole('dialog', { name: 'Filing status' }).parentElement!)
    expect(onClose).toHaveBeenCalledTimes(2)
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledTimes(3)
    expect(setProfile.called).toBe(false)
  })

  it('dismisses the status list on a pointerdown outside it without closing the modal', async () => {
    const user = userEvent.setup()
    const onClose = renderModal()
    await user.click(screen.getByRole('button', { name: 'Status: Single' }))
    expect(screen.getAllByRole('radio')).toHaveLength(4)
    await user.click(screen.getByRole('heading', { name: 'Filing status' }))
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
  })

  it('closes the status list from the keyboard on Escape with focus inside it, before the modal', async () => {
    const user = userEvent.setup()
    const onClose = renderModal()
    await user.click(screen.getByRole('button', { name: 'Status: Single' }))
    await user.tab()
    expect(screen.getByRole('radio', { name: 'Single' })).toHaveFocus()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Status: Single' })).toHaveFocus()
    expect(onClose).not.toHaveBeenCalled()
  })

  it('picks a status from the keyboard without submitting the form', async () => {
    const user = userEvent.setup()
    const setProfile = captureSetProfile()
    const onClose = renderModal()
    await user.keyboard('{Enter}')
    await user.tab()
    await user.tab()
    expect(screen.getByRole('radio', { name: 'Married filing jointly' })).toHaveFocus()
    await user.keyboard('{Enter}')
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Status: Married filing jointly' })).toHaveFocus()
    expect(screen.getByText('Filing with')).toBeInTheDocument()
    expect(setProfile.called).toBe(false)
    expect(onClose).not.toHaveBeenCalled()
  })

  it('returns focus to the control that opened it', async () => {
    const user = userEvent.setup()
    render(<OpenerHarness />, { wrapper: GraphqlTestProvider })
    await user.click(screen.getByRole('button', { name: 'Open' }))
    await user.click(screen.getByRole('button', { name: 'Status: Single' }))
    await user.click(screen.getByRole('radio', { name: 'Head of household' }))
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus()
  })

  it('surfaces a server error and stays open', async () => {
    const user = userEvent.setup()
    mockGraphqlError('SetTaxProfile', 'partnerOwnerId is not supported yet', { kind: 'mutation' })
    const onClose = renderModal({ ...PROFILE, filingStatus: 'MARRIED_FILING_JOINTLY', partner: owners[1] })
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText(/partnerOwnerId is not supported yet/)).toBeInTheDocument()
    expect(onClose).not.toHaveBeenCalled()
  })
})
