import type { LlmCategorizationConfiguration, LlmCategorizationConfigurationInput, LlmProvider } from '../../types/graphql'
import { nullIfBlank, numberInRange, type NumberRange } from './configParsing'

type ProviderPrefix = 'ollama' | 'openai'
type GenerationField = 'BatchSize' | 'Temperature' | 'MaxOutputTokens' | 'RequestTimeoutSeconds'
type ProviderTextField = 'Url' | 'Model' | GenerationField

export type LlmTextFieldKey = `${ProviderPrefix}${ProviderTextField}` | 'openaiApiKey'

export type LlmFormState = Record<LlmTextFieldKey, string> & {
  llmEnabled: boolean
  llmProvider: LlmProvider
  ollamaThink: boolean
}

export type LlmFieldKey = keyof LlmFormState

export const LLM_PROVIDERS = {
  OLLAMA: { value: 'OLLAMA', label: 'Ollama', prefix: 'ollama', urlLabel: 'Ollama URL', urlHint: undefined, modelLabel: 'Ollama model' },
  OPENAI_COMPATIBLE: { value: 'OPENAI_COMPATIBLE', label: 'OpenAI-compatible', prefix: 'openai', urlLabel: 'API base URL', urlHint: 'Include the version prefix, for example http://llama:8080/v1.', modelLabel: 'Model' },
} as const satisfies { [P in LlmProvider]: { value: P; prefix: ProviderPrefix; label: string; urlLabel: string; urlHint?: string; modelLabel: string } }

export type LlmProviderOption = (typeof LLM_PROVIDERS)[LlmProvider]

export const GENERATION_RANGES: Record<GenerationField, NumberRange> = {
  BatchSize: { min: 1, max: 200 },
  Temperature: { min: 0, max: 2, step: 0.1 },
  MaxOutputTokens: { min: 64, max: 65535 },
  RequestTimeoutSeconds: { min: 10, max: 3600 },
}

export const OUTPUT_TOKENS_PER_TRANSACTION = 20

export const emptyLlmFormState: LlmFormState = {
  llmEnabled: false,
  llmProvider: 'OLLAMA',
  ollamaUrl: '',
  ollamaModel: 'qwen2.5:7b-instruct',
  ollamaBatchSize: '5',
  ollamaThink: false,
  ollamaTemperature: '0.1',
  ollamaMaxOutputTokens: '2048',
  ollamaRequestTimeoutSeconds: '300',
  openaiUrl: '',
  openaiModel: '',
  openaiApiKey: '',
  openaiBatchSize: '5',
  openaiTemperature: '0.1',
  openaiMaxOutputTokens: '2048',
  openaiRequestTimeoutSeconds: '300',
}

export const LLM_FIELD_KEYS = Object.keys(emptyLlmFormState) as LlmFieldKey[]

export function outputBudgetValid(state: LlmFormState, prefix: ProviderPrefix) {
  return Number(state[`${prefix}MaxOutputTokens`]) >= Number(state[`${prefix}BatchSize`]) * OUTPUT_TOKENS_PER_TRANSACTION
}

export function providerFieldsValid(state: LlmFormState, prefix: ProviderPrefix) {
  return outputBudgetValid(state, prefix) && (Object.entries(GENERATION_RANGES) as [GenerationField, NumberRange][]).every(([field, range]) => numberInRange(state[`${prefix}${field}`], range))
}

export function selectableProviders({ allowedProviders, provider }: Pick<LlmCategorizationConfiguration, 'allowedProviders' | 'provider'>) {
  return Object.values(LLM_PROVIDERS).filter(({ value }) => value === provider || allowedProviders.includes(value))
}

export function makeLlmFormState({ enabled, provider, ollama, openaiCompatible }: LlmCategorizationConfiguration): LlmFormState {
  return {
    llmEnabled: enabled,
    llmProvider: provider,
    ollamaUrl: ollama.url ?? '',
    ollamaModel: ollama.model,
    ollamaBatchSize: String(ollama.batchSize),
    ollamaThink: ollama.think,
    ollamaTemperature: String(ollama.temperature),
    ollamaMaxOutputTokens: String(ollama.maxOutputTokens),
    ollamaRequestTimeoutSeconds: String(ollama.requestTimeoutSeconds),
    openaiUrl: openaiCompatible.url ?? '',
    openaiModel: openaiCompatible.model,
    openaiApiKey: openaiCompatible.apiKey ?? '',
    openaiBatchSize: String(openaiCompatible.batchSize),
    openaiTemperature: String(openaiCompatible.temperature),
    openaiMaxOutputTokens: String(openaiCompatible.maxOutputTokens),
    openaiRequestTimeoutSeconds: String(openaiCompatible.requestTimeoutSeconds),
  }
}

function providerInput(state: LlmFormState, prefix: ProviderPrefix) {
  return {
    url: nullIfBlank(state[`${prefix}Url`]),
    model: state[`${prefix}Model`].trim(),
    batchSize: Number(state[`${prefix}BatchSize`]),
    temperature: Number(state[`${prefix}Temperature`]),
    maxOutputTokens: Number(state[`${prefix}MaxOutputTokens`]),
    requestTimeoutSeconds: Number(state[`${prefix}RequestTimeoutSeconds`]),
  }
}

export function llmCategorizationInput(state: LlmFormState, providers: readonly LlmProviderOption[]): LlmCategorizationConfigurationInput {
  return {
    enabled: state.llmEnabled,
    provider: state.llmProvider,
    ollama: { ...providerInput(state, 'ollama'), think: state.ollamaThink },
    ...(providers.includes(LLM_PROVIDERS.OPENAI_COMPATIBLE) ? { openaiCompatible: { ...providerInput(state, 'openai'), apiKey: nullIfBlank(state.openaiApiKey) } } : {}),
  }
}
