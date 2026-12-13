import { useLlmHealth } from '../../hooks/useLlmHealth'
import type { Configuration } from '../../types/graphql'
import { EmptyState } from '../common/EmptyState'
import { FormError, FormWarning } from '../common/FormControls'
import { SegmentedControl } from '../common/SegmentedControl'
import { ConfigCard, ConfigStatus, pickDirtyFields, TextInput } from './ConfigFormControls'
import { splitCSV } from './configParsing'
import { LlmProviderFields } from './LlmProviderFields'
import { emptyLlmFormState, LLM_FIELD_KEYS, LLM_PROVIDERS, llmCategorizationInput, makeLlmFormState, providerFieldsValid, selectableProviders, type LlmFormState } from './llmProviderForm'
import { useConfigurationForm } from './useConfigFormState'

type FormState = LlmFormState & {
  mcpEnabled: boolean
  mcpDynamicRedirectHosts: string
}

type SectionKey = 'llm' | 'mcp'
type FieldKey = keyof FormState

const emptyState: FormState = { ...emptyLlmFormState, mcpEnabled: false, mcpDynamicRedirectHosts: '' }

export function AiIntegrationTab() {
  const { canReadSettings, canWriteSettings, configuration, dirtyFields, error, fetching, mutationResult, save, setState, state } = useConfigurationForm(makeFormState)
  const { hasIssue } = useLlmHealth()

  if (!canReadSettings) {
    return <EmptyState title="Settings access required" description="Your account cannot view server configuration." />
  }

  const sectionDirtyFields = {
    llm: pickDirtyFields<FieldKey>(dirtyFields, LLM_FIELD_KEYS),
    mcp: pickDirtyFields(dirtyFields, ['mcpEnabled', 'mcpDynamicRedirectHosts']),
  } satisfies Record<SectionKey, Set<FieldKey>>
  const providers = configuration ? selectableProviders(configuration.llmCategorization) : []
  const invalidProviders = providers.filter(({ prefix }) => !providerFieldsValid(state, prefix))
  const hiddenInvalidProvider = invalidProviders.find(({ value }) => value !== state.llmProvider)

  return (
    <section className="space-y-3">
      <ConfigStatus configuration={configuration} error={error} fetching={fetching} mutationError={mutationResult.error} />

      {!fetching && !error && configuration ? (
        <div className="grid gap-3 lg:grid-cols-[repeat(auto-fit,minmax(300px,1fr))]">
          <ConfigCard
            dirty={sectionDirtyFields.llm.size > 0}
            disabled={!canWriteSettings || mutationResult.fetching || invalidProviders.length > 0}
            enabled={{ label: 'Enabled', checked: state.llmEnabled, dirty: sectionDirtyFields.llm.has('llmEnabled'), onChange: (llmEnabled) => setState((s) => ({ ...s, llmEnabled })) }}
            title="LLM Categorization"
            variant={hasIssue ? 'warning' : undefined}
            onSubmit={() => void save({ llmCategorization: llmCategorizationInput(state, providers) })}
          >
            {hasIssue ? <FormWarning variant="amber">LLM connection is experiencing issues. Please fix or disable.</FormWarning> : null}
            {providers.length > 1 ? (
              <SegmentedControl ariaLabel="Provider" disabled={!state.llmEnabled} fullWidth="always" options={providers} value={state.llmProvider} onChange={(llmProvider) => setState((s) => ({ ...s, llmProvider }))} />
            ) : null}
            {hiddenInvalidProvider ? <FormError>The {hiddenInvalidProvider.label} settings have an invalid value. Switch provider to fix it.</FormError> : null}
            <LlmProviderFields canTest={canWriteSettings} dirtyFields={sectionDirtyFields.llm} provider={LLM_PROVIDERS[state.llmProvider]} state={state} onChange={(patch) => setState((s) => ({ ...s, ...patch }))} />
          </ConfigCard>

          <ConfigCard
            dirty={sectionDirtyFields.mcp.size > 0}
            disabled={!canWriteSettings || mutationResult.fetching}
            enabled={{ label: 'Enabled', checked: state.mcpEnabled, dirty: sectionDirtyFields.mcp.has('mcpEnabled'), onChange: (mcpEnabled) => setState((s) => ({ ...s, mcpEnabled })) }}
            title="MCP"
            onSubmit={() => void save({
              mcp: {
                enabled: state.mcpEnabled,
                dynamicRedirectHosts: splitCSV(state.mcpDynamicRedirectHosts),
              },
            })}
          >
            <TextInput disabled={!state.mcpEnabled} dirty={sectionDirtyFields.mcp.has('mcpDynamicRedirectHosts')} label="Redirect hosts (comma-separated)" value={state.mcpDynamicRedirectHosts} onChange={(mcpDynamicRedirectHosts) => setState((s) => ({ ...s, mcpDynamicRedirectHosts }))} />
          </ConfigCard>
        </div>
      ) : null}
    </section>
  )
}

function makeFormState(configuration: Configuration | null | undefined): FormState {
  if (!configuration) return emptyState
  return {
    ...makeLlmFormState(configuration.llmCategorization),
    mcpEnabled: configuration.mcp.enabled,
    mcpDynamicRedirectHosts: configuration.mcp.dynamicRedirectHosts?.join(', ') ?? '',
  }
}
