import { describe, expect, it } from 'vitest'
import { accounts } from '../../mocks/fixtures'
import { accountInfoDirty, accountInfoDraft, buildAccountInfoInput } from './accountInfoDraft'

const card = accounts.find((item) => item.id === 'acct-4')!
const draftWithChangedLimit = { ...accountInfoDraft(card), creditCard: { ...accountInfoDraft(card).creditCard, creditLimit: '20000' } }

describe('card details in the account info draft', () => {
  it('counts a changed card draft as dirty and sends it when card details are enabled', () => {
    expect(accountInfoDirty(card, draftWithChangedLimit, false, true)).toBe(true)
    expect(buildAccountInfoInput(card, draftWithChangedLimit, true)).toEqual({
      creditCard: { creditLimit: 20000, annualFee: 95, annualFeeDate: '2027-02-14', isBusiness: false },
    })
  })

  it('ignores a changed card draft when card details are disabled', () => {
    expect(accountInfoDirty(card, draftWithChangedLimit, false, false)).toBe(false)
    expect(buildAccountInfoInput(card, draftWithChangedLimit, false)).toEqual({})
  })
})
