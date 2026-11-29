import { useQuery } from 'urql'
import { TAX_ESTIMATE_QUERY } from '../graphql/queries'
import type { TaxEstimate, TaxEstimateInput } from '../types/graphql'

export function useTaxEstimate(ownerId: string | undefined, year: number) {
  const [result, reexecuteQuery] = useQuery<{ taxEstimate: TaxEstimate | null }, { input: TaxEstimateInput }>({
    query: TAX_ESTIMATE_QUERY,
    variables: { input: { ownerId: ownerId ?? '', year } },
    pause: !ownerId,
  })
  return { estimate: result.data?.taxEstimate ?? null, data: result.data, fetching: result.fetching, error: result.error, reexecuteQuery }
}
