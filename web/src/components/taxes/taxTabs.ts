import { isOneOf } from '../../hooks/urlParams'

export const TAX_TABS = ['summary', 'income', 'federal', 'state', 'sources', 'rates'] as const
export type TaxTab = (typeof TAX_TABS)[number]
export const TAX_TAB_LABELS: Record<TaxTab, string> = { summary: 'Summary', income: 'Income', federal: 'Federal', state: 'State', sources: 'Sources', rates: 'Rates' }

export const SOURCE_SUBS = ['pay-stubs', 'other-income', 'capital-gains', 'estimated-payments'] as const
export type SourceSub = (typeof SOURCE_SUBS)[number]
export const SOURCE_SUB_LABELS: Record<SourceSub, string> = { 'pay-stubs': 'Pay stubs', 'other-income': 'Other income', 'capital-gains': 'Capital gains', 'estimated-payments': 'Estimated payments' }

export const RATE_SUBS = ['federal', 'state'] as const
export type RateSub = (typeof RATE_SUBS)[number]

export type TaxRoute =
  | { tab: 'summary' | 'income' | 'federal' | 'state' }
  | { tab: 'sources'; sub: SourceSub }
  | { tab: 'rates'; sub: RateSub }

export function taxPath(tab: TaxTab, sub?: string, search = '') {
  return `/taxes/${tab}${sub ? `/${sub}` : ''}${search}`
}

export function resolveTaxRoute(tab: string | undefined, sub: string | undefined): { route: TaxRoute } | { redirect: string } {
  if (!isOneOf(TAX_TABS, tab)) return { redirect: taxPath('summary') }
  if (tab === 'sources') return isOneOf(SOURCE_SUBS, sub) ? { route: { tab, sub } } : { redirect: taxPath('sources', SOURCE_SUBS[0]) }
  if (tab === 'rates') return isOneOf(RATE_SUBS, sub) ? { route: { tab, sub } } : { redirect: taxPath('rates', RATE_SUBS[0]) }
  return sub === undefined ? { route: { tab } } : { redirect: taxPath(tab) }
}
