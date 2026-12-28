import { useMemo } from 'react'
import { useMutation } from 'urql'
import {
  CREATE_TAX_DEDUCTION_MUTATION,
  CREATE_TAX_DIVIDEND_MUTATION,
  CREATE_TAX_ITEM_MUTATION,
  CREATE_TAX_PAY_STUB_MUTATION,
  DELETE_TAX_DEDUCTION_MUTATION,
  DELETE_TAX_DIVIDEND_MUTATION,
  DELETE_TAX_ITEM_MUTATION,
  DELETE_TAX_PAY_STUB_MUTATION,
  SET_TAX_DEDUCTION_METHOD_MUTATION,
  SET_TAX_PROFILE_MUTATION,
  UPDATE_TAX_DEDUCTION_MUTATION,
  UPDATE_TAX_DIVIDEND_MUTATION,
  UPDATE_TAX_ITEM_MUTATION,
  UPDATE_TAX_PAY_STUB_MUTATION,
} from '../graphql/mutations'
import type {
  CreateTaxDeductionInput,
  CreateTaxDeductionPayload,
  CreateTaxDividendInput,
  CreateTaxDividendPayload,
  CreateTaxItemInput,
  CreateTaxItemPayload,
  CreateTaxPayStubInput,
  CreateTaxPayStubPayload,
  DeleteTaxDeductionInput,
  DeleteTaxDeductionPayload,
  DeleteTaxDividendInput,
  DeleteTaxDividendPayload,
  DeleteTaxItemInput,
  DeleteTaxItemPayload,
  DeleteTaxPayStubInput,
  DeleteTaxPayStubPayload,
  SetTaxDeductionMethodInput,
  SetTaxDeductionMethodPayload,
  SetTaxProfileInput,
  SetTaxProfilePayload,
  UpdateTaxDeductionInput,
  UpdateTaxDeductionPayload,
  UpdateTaxDividendInput,
  UpdateTaxDividendPayload,
  UpdateTaxItemInput,
  UpdateTaxItemPayload,
  UpdateTaxPayStubInput,
  UpdateTaxPayStubPayload,
} from '../types/graphql'

type Input<I> = { input: I }

export function useTaxMutations() {
  const [, setTaxProfile] = useMutation<{ setTaxProfile: SetTaxProfilePayload }, Input<SetTaxProfileInput>>(SET_TAX_PROFILE_MUTATION)
  const [, setTaxDeductionMethod] = useMutation<{ setTaxDeductionMethod: SetTaxDeductionMethodPayload }, Input<SetTaxDeductionMethodInput>>(SET_TAX_DEDUCTION_METHOD_MUTATION)
  const [, createTaxPayStub] = useMutation<{ createTaxPayStub: CreateTaxPayStubPayload }, Input<CreateTaxPayStubInput>>(CREATE_TAX_PAY_STUB_MUTATION)
  const [, updateTaxPayStub] = useMutation<{ updateTaxPayStub: UpdateTaxPayStubPayload }, Input<UpdateTaxPayStubInput>>(UPDATE_TAX_PAY_STUB_MUTATION)
  const [, deleteTaxPayStub] = useMutation<{ deleteTaxPayStub: DeleteTaxPayStubPayload }, Input<DeleteTaxPayStubInput>>(DELETE_TAX_PAY_STUB_MUTATION)
  const [, createTaxDividend] = useMutation<{ createTaxDividend: CreateTaxDividendPayload }, Input<CreateTaxDividendInput>>(CREATE_TAX_DIVIDEND_MUTATION)
  const [, updateTaxDividend] = useMutation<{ updateTaxDividend: UpdateTaxDividendPayload }, Input<UpdateTaxDividendInput>>(UPDATE_TAX_DIVIDEND_MUTATION)
  const [, deleteTaxDividend] = useMutation<{ deleteTaxDividend: DeleteTaxDividendPayload }, Input<DeleteTaxDividendInput>>(DELETE_TAX_DIVIDEND_MUTATION)
  const [, createTaxItem] = useMutation<{ createTaxItem: CreateTaxItemPayload }, Input<CreateTaxItemInput>>(CREATE_TAX_ITEM_MUTATION)
  const [, updateTaxItem] = useMutation<{ updateTaxItem: UpdateTaxItemPayload }, Input<UpdateTaxItemInput>>(UPDATE_TAX_ITEM_MUTATION)
  const [, deleteTaxItem] = useMutation<{ deleteTaxItem: DeleteTaxItemPayload }, Input<DeleteTaxItemInput>>(DELETE_TAX_ITEM_MUTATION)
  const [, createTaxDeduction] = useMutation<{ createTaxDeduction: CreateTaxDeductionPayload }, Input<CreateTaxDeductionInput>>(CREATE_TAX_DEDUCTION_MUTATION)
  const [, updateTaxDeduction] = useMutation<{ updateTaxDeduction: UpdateTaxDeductionPayload }, Input<UpdateTaxDeductionInput>>(UPDATE_TAX_DEDUCTION_MUTATION)
  const [, deleteTaxDeduction] = useMutation<{ deleteTaxDeduction: DeleteTaxDeductionPayload }, Input<DeleteTaxDeductionInput>>(DELETE_TAX_DEDUCTION_MUTATION)

  return useMemo(() => ({
    setTaxProfile,
    setTaxDeductionMethod,
    createTaxPayStub,
    updateTaxPayStub,
    deleteTaxPayStub,
    createTaxDividend,
    updateTaxDividend,
    deleteTaxDividend,
    createTaxItem,
    updateTaxItem,
    deleteTaxItem,
    createTaxDeduction,
    updateTaxDeduction,
    deleteTaxDeduction,
  }), [createTaxDeduction, deleteTaxDeduction, updateTaxDeduction, createTaxDividend, createTaxItem, createTaxPayStub, deleteTaxDividend, deleteTaxItem, deleteTaxPayStub, setTaxDeductionMethod, setTaxProfile, updateTaxDividend, updateTaxItem, updateTaxPayStub])
}

export type TaxMutations = ReturnType<typeof useTaxMutations>
