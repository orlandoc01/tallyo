import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { describe, expect, it, vi } from 'vitest'
import { useTaxMutations } from '../../hooks/useTaxMutations'
import { server } from '../../mocks/server'
import type { TaxProfile } from '../../types/graphql'
import { captureMutation, mockGraphqlError } from '../../test/msw'
import { GraphqlTestProvider } from '../../test/renderWithProviders'
import { TaxProfileModal } from './TaxProfileModal'

function Harness({ initial, onClose, onSaved }: { initial?: Pick<TaxProfile, 'filingStatus' | 'residentState' | 'partner'>; onClose: () => void; onSaved: () => void }) {
  const { setTaxProfile } = useTaxMutations()
  return <TaxProfileModal initial={initial} onClose={onClose} onSaved={onSaved} ownerId="owner-2" setTaxProfile={setTaxProfile} year={2026} />
}

function renderModal(initial?: Pick<TaxProfile, 'filingStatus' | 'residentState' | 'partner'>, onClose = vi.fn()) {
  const onSaved = vi.fn()
  render(<Harness initial={initial} onClose={onClose} onSaved={onSaved} />, { wrapper: GraphqlTestProvider })
  return onSaved
}

describe('TaxProfileModal', () => {
  it('keeps Save disabled until the state has two letters and upper-cases the input', async () => {
    const user = userEvent.setup()
    const onSaved = renderModal()
    const save = screen.getByRole('button', { name: 'Save' })
    const state = screen.getByLabelText('Resident state')
    expect(save).toBeDisabled()
    await user.type(state, 'c')
    expect(state).toHaveValue('C')
    expect(save).toBeDisabled()
    await user.type(state, 'a')
    expect(state).toHaveValue('CA')
    expect(save).toBeEnabled()

    const setProfile = captureMutation<{ ownerId: string; year: number; filingStatus: string; residentState: string }>('SetTaxProfile', {
      setTaxProfile: { __typename: 'SetTaxProfilePayload', profile: { __typename: 'TaxProfile', id: 'tax-profile-9', owner: { __typename: 'Owner', id: 'owner-2', name: 'sam' }, year: 2026, filingStatus: 'HEAD_OF_HOUSEHOLD', residentState: 'CA', partner: null, updatedAt: '2026-10-18T00:00:00Z' }, affectedProfiles: [] },
    })
    await user.selectOptions(screen.getByLabelText('Filing status'), 'HEAD_OF_HOUSEHOLD')
    await user.click(save)
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-2', year: 2026, filingStatus: 'HEAD_OF_HOUSEHOLD', residentState: 'CA', partnerOwnerId: null }))
    await waitFor(() => expect(onSaved).toHaveBeenCalledOnce())
  })

  it('cancels on Escape', async () => {
    const user = userEvent.setup()
    const onClose = vi.fn()
    renderModal(undefined, onClose)
    await user.type(screen.getByLabelText('Resident state'), 'c{Escape}')
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('prefills an existing profile for editing', () => {
    renderModal({ filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'NY', partner: null })
    expect(screen.getByLabelText('Filing status')).toHaveValue('MARRIED_FILING_JOINTLY')
    expect(screen.getByLabelText('Resident state')).toHaveValue('NY')
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled()
  })

  it('passes the current partner through only while the status stays married', async () => {
    const user = userEvent.setup()
    const payload = { setTaxProfile: { __typename: 'SetTaxProfilePayload', profile: { __typename: 'TaxProfile', id: 'tax-profile-9', owner: { __typename: 'Owner', id: 'owner-2', name: 'sam' }, year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partner: null, updatedAt: '2026-10-18T00:00:00Z' }, affectedProfiles: [] } }
    const setProfile = captureMutation('SetTaxProfile', payload)
    renderModal({ filingStatus: 'MARRIED_FILING_JOINTLY', residentState: 'CA', partner: { __typename: 'Owner', id: 'owner-1', name: 'alex' } })
    await user.selectOptions(screen.getByLabelText('Filing status'), 'MARRIED_FILING_SEPARATELY')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-2', year: 2026, filingStatus: 'MARRIED_FILING_SEPARATELY', residentState: 'CA', partnerOwnerId: 'owner-1' }))
    await user.selectOptions(screen.getByLabelText('Filing status'), 'SINGLE')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(setProfile.input).toEqual({ ownerId: 'owner-2', year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partnerOwnerId: null }))
  })

  it('surfaces a server bad_input error and stays open', async () => {
    const user = userEvent.setup()
    mockGraphqlError('SetTaxProfile', 'resident state must be a two-letter USPS code', { kind: 'mutation' })
    const onSaved = renderModal()
    await user.type(screen.getByLabelText('Resident state'), 'zz')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText(/resident state must be a two-letter USPS code/)).toBeInTheDocument()
    expect(screen.getByRole('dialog', { name: 'Tax profile' })).toBeInTheDocument()
    expect(onSaved).not.toHaveBeenCalled()
  })

  it('sends one mutation when Enter is pressed twice while saving', async () => {
    const user = userEvent.setup()
    let calls = 0
    let release!: () => void
    server.use(graphql.link('/query').mutation('SetTaxProfile', async () => {
      calls += 1
      await new Promise<void>((resolve) => { release = resolve })
      return HttpResponse.json({ data: { setTaxProfile: { __typename: 'SetTaxProfilePayload', profile: { __typename: 'TaxProfile', id: 'p', owner: { __typename: 'Owner', id: 'owner-2', name: 'sam' }, year: 2026, filingStatus: 'SINGLE', residentState: 'CA', partner: null, updatedAt: '2026-10-18T00:00:00Z' }, affectedProfiles: [] } } })
    }))
    const onSaved = renderModal()
    await user.type(screen.getByLabelText('Resident state'), 'ca{Enter}{Enter}')
    expect(await screen.findByRole('button', { name: 'Saving...' })).toBeDisabled()
    expect(calls).toBe(1)
    release()
    await waitFor(() => expect(onSaved).toHaveBeenCalledOnce())
  })
})
