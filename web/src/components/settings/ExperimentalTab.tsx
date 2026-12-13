import { useAuth } from '../../auth/useAuth'
import { EXPERIMENTAL_ALL_OFF, type ExperimentalFlags } from '../../auth/authContextValue'
import type { Configuration } from '../../types/graphql'
import { EmptyState } from '../common/EmptyState'
import { FormWarning } from '../common/FormControls'
import { ConfigCard, ConfigStatus, ToggleInput } from './ConfigFormControls'
import { useConfigurationForm } from './useConfigFormState'

const EXPERIMENTAL_FEATURES: { key: keyof ExperimentalFlags; label: string; explanation: string }[] = [
  { key: 'taxes', label: 'Tax projections', explanation: 'Estimated federal and state taxes per owner from manually entered income. Adds the Taxes page and the tax MCP tools. At the state level, only CA is supported for now.' },
  { key: 'creditCardsExtended', label: 'Credit card details', explanation: 'Credit limit, annual fee and business flag on credit card accounts, plus the card statistics MCP tool.' },
  { key: 'coinbase', label: 'Coinbase linking', explanation: 'Link a Coinbase account with a view-only API key and sync its balances daily.' },
  { key: 'openaiCompatible', label: 'OpenAI-compatible LLM', explanation: 'Use an OpenAI-compatible server (llama.cpp, vLLM, LM Studio, hosted providers) for LLM categorization.' },
]

export function ExperimentalTab() {
  const { refreshGeneralConfiguration } = useAuth()
  const { canReadSettings, canWriteSettings, configuration, dirtyFields, error, fetching, mutationResult, save, setState, state } = useConfigurationForm(makeFormState)

  if (!canReadSettings) {
    return <EmptyState title="Settings access required" description="Your account cannot view server configuration." />
  }

  async function saveFlags() {
    const result = await save({ experimental: state })
    if (!result.error) await refreshGeneralConfiguration().catch(() => undefined)
  }

  return (
    <section className="space-y-3">
      <FormWarning>These features are in development and their APIs may introduce breaking changes.</FormWarning>
      <ConfigStatus configuration={configuration} error={error} fetching={fetching} mutationError={mutationResult.error} />

      {!fetching && !error && configuration ? (
        <ConfigCard dirty={dirtyFields.size > 0} disabled={!canWriteSettings || mutationResult.fetching} onSubmit={() => void saveFlags()} title="Experimental features">
          {EXPERIMENTAL_FEATURES.map(({ key, label, explanation }) => (
            <ToggleInput
              checked={state[key]}
              description={explanation}
              dirty={dirtyFields.has(key)}
              disabled={!canWriteSettings}
              key={key}
              label={label}
              onChange={(value) => setState((s) => ({ ...s, [key]: value }))}
            />
          ))}
        </ConfigCard>
      ) : null}
    </section>
  )
}

function makeFormState(configuration: Configuration | null | undefined): ExperimentalFlags {
  if (!configuration) return EXPERIMENTAL_ALL_OFF
  return { taxes: configuration.experimental.taxes, creditCardsExtended: configuration.experimental.creditCardsExtended, coinbase: configuration.experimental.coinbase, openaiCompatible: configuration.experimental.openaiCompatible }
}
