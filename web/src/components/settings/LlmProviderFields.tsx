import { NumberInput, TextInput, ToggleInput } from './ConfigFormControls'
import { LlmConnectionTest } from './LlmConnectionTest'
import { GENERATION_RANGES, OUTPUT_TOKENS_PER_TRANSACTION, outputBudgetValid, type LlmFieldKey, type LlmFormState, type LlmProviderOption, type LlmTextFieldKey } from './llmProviderForm'

export function LlmProviderFields({ provider, state, dirtyFields, canTest, onChange }: {
  provider: LlmProviderOption
  state: LlmFormState
  dirtyFields: Pick<ReadonlySet<LlmFieldKey>, 'has'>
  canTest: boolean
  onChange: (patch: Partial<LlmFormState>) => void
}) {
  const { prefix } = provider
  const disabled = !state.llmEnabled
  const text = (key: LlmTextFieldKey) => ({
    disabled,
    dirty: dirtyFields.has(key),
    value: state[key],
    onChange: (value: string) => onChange({ [key]: value }),
  })
  const isOpenai = provider.value === 'OPENAI_COMPATIBLE'

  return (
    <>
      <TextInput {...text(`${prefix}Url`)} hint={provider.urlHint} label={provider.urlLabel} />
      {isOpenai ? <TextInput {...text('openaiApiKey')} label="API key" /> : null}
      <LlmConnectionTest apiKey={isOpenai ? state.openaiApiKey : ''} disabled={disabled || !canTest} model={state[`${prefix}Model`]} provider={provider.value} url={state[`${prefix}Url`]} />
      <TextInput {...text(`${prefix}Model`)} label={provider.modelLabel} />
      <p className="text-xs font-medium text-text-2">Generation</p>
      <div className="grid gap-3.5 lg:grid-cols-2">
        <NumberInput {...GENERATION_RANGES.BatchSize} {...text(`${prefix}BatchSize`)} hint="Transactions per request. 5 for a local CPU model, 50 to 100 for a hosted model." label="Batch size" />
        <NumberInput {...GENERATION_RANGES.MaxOutputTokens} {...text(`${prefix}MaxOutputTokens`)} error={outputBudgetValid(state, prefix) ? undefined : `Allow at least ${OUTPUT_TOKENS_PER_TRANSACTION} tokens per transaction in a batch.`} hint="Allow about 25 tokens per transaction in a batch." label="Max output tokens" />
        <NumberInput {...GENERATION_RANGES.Temperature} {...text(`${prefix}Temperature`)} label="Temperature" />
        <NumberInput {...GENERATION_RANGES.RequestTimeoutSeconds} {...text(`${prefix}RequestTimeoutSeconds`)} label="Request timeout (seconds)" />
      </div>
      {isOpenai ? null : <ToggleInput checked={state.ollamaThink} dirty={dirtyFields.has('ollamaThink')} disabled={disabled} label="Thinking" onChange={(ollamaThink) => onChange({ ollamaThink })} />}
    </>
  )
}
