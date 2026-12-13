import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { graphql, HttpResponse } from 'msw'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'

import { configuration as configurationHandlerFixture, llmCategorizationStatus } from '../../mocks/handlers'
import { server } from '../../mocks/server'
import { captureMutation, captureQuery, deferred, mockGraphqlError, mockQuery } from '../../test/msw'
import { renderWithProviders } from '../../test/renderWithProviders'
import type { Configuration } from '../../types/graphql'
import { AiIntegrationTab } from './AiIntegrationTab'
import { ExperimentalTab } from './ExperimentalTab'

const settingsScopes = ['read:settings', 'write:settings']
const baseConfiguration = configurationHandlerFixture as unknown as Configuration

const savedOpenaiCompatible: Configuration['llmCategorization']['openaiCompatible'] = { __typename: 'OpenaiCompatibleProviderConfiguration', url: 'http://llama:8080/v1', model: 'llama3', apiKey: '********', batchSize: 50, temperature: 0.2, maxOutputTokens: 4096, requestTimeoutSeconds: 120 }

const bothProviders: Configuration['llmCategorization']['allowedProviders'] = ['OLLAMA', 'OPENAI_COMPATIBLE']

function renderTab(auth: { scopes: string[] } = { scopes: settingsScopes }) {
  return renderWithProviders(<AiIntegrationTab />, { withGraphql: true, auth })
}

function TabSwitch() {
  const [showAi, setShowAi] = useState(false)
  return (
    <>
      <button onClick={() => setShowAi(true)} type="button">AI integration</button>
      {showAi ? <AiIntegrationTab /> : <ExperimentalTab />}
    </>
  )
}

function mockConfigurationQuery(configuration: Configuration) {
  mockQuery('Configuration', { configuration })
}

function configuration(overrides: Partial<Configuration['llmCategorization']> = {}): Configuration {
  return {
    ...baseConfiguration,
    mcp: { ...baseConfiguration.mcp, dynamicRedirectHosts: ['claude.ai'] },
    llmCategorization: { ...baseConfiguration.llmCategorization, allowedProviders: ['OLLAMA'], ...overrides },
  }
}

function sectionForm(title: string) {
  const form = screen.getByText(title).closest('form')
  if (!form) throw new Error(`${title} form not found`)
  return form
}

describe('AiIntegrationTab', () => {
  it('requires settings read access', () => {
    renderTab({ scopes: [] })
    expect(screen.getByText('Settings access required')).toBeTruthy()
  })

  it('renders independent LLM and MCP cards', async () => {
    mockConfigurationQuery(configuration())
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    const mcpForm = sectionForm('MCP')
    expect(within(llmForm).getByLabelText('Ollama URL')).toHaveValue('http://ollama:11434')
    expect(within(llmForm).getByLabelText('Ollama model')).toHaveValue('llama3')
    expect(within(llmForm).getByLabelText('Batch size')).toHaveValue(5)
    expect(within(llmForm).getByLabelText('Max output tokens')).toHaveValue(2048)
    expect(within(llmForm).getByLabelText('Temperature')).toHaveValue(0.1)
    expect(within(llmForm).getByLabelText('Request timeout (seconds)')).toHaveValue(300)
    expect(within(llmForm).getByRole('switch', { name: 'Thinking' })).not.toBeChecked()
    expect(within(mcpForm).getByRole('switch', { name: 'Enabled' })).toBeChecked()
    expect(within(mcpForm).getByLabelText('Redirect hosts (comma-separated)')).toHaveValue('claude.ai')
    expect(screen.queryByRole('button', { name: 'save' })).not.toBeInTheDocument()
  })

  it('saves only the Ollama block while Ollama is the only selectable provider', async () => {
    const current = configuration()
    mockConfigurationQuery(current)
    const update = captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current },
    })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Ollama URL'), { target: { value: ' http://ollama.internal:11434 ' } })
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '50' } })
    fireEvent.change(within(llmForm).getByLabelText('Ollama model'), { target: { value: ' mistral ' } })
    fireEvent.submit(llmForm)

    await waitFor(() => expect(update.called).toBe(true))
    expect(update.input).toEqual({
      llmCategorization: {
        enabled: true,
        provider: 'OLLAMA',
        ollama: {
          url: 'http://ollama.internal:11434',
          model: 'mistral',
          batchSize: 50,
          think: false,
          temperature: 0.1,
          maxOutputTokens: 2048,
          requestTimeoutSeconds: 300,
        },
      },
    })
  })

  it('saves the provider picked in the selector with both provider blocks', async () => {
    const current = configuration({ allowedProviders: bothProviders })
    mockConfigurationQuery(current)
    const update = captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current },
    })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    expect(within(llmForm).queryByRole('button', { name: 'save' })).not.toBeInTheDocument()
    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))
    fireEvent.click(within(llmForm).getByRole('button', { name: 'save' }))

    await waitFor(() => expect(update.called).toBe(true))
    expect(update.input).toEqual({
      llmCategorization: {
        enabled: true,
        provider: 'OPENAI_COMPATIBLE',
        ollama: { url: 'http://ollama:11434', model: 'llama3', batchSize: 5, think: false, temperature: 0.1, maxOutputTokens: 2048, requestTimeoutSeconds: 300 },
        openaiCompatible: { url: null, model: '', apiKey: null, batchSize: 5, temperature: 0.1, maxOutputTokens: 2048, requestTimeoutSeconds: 300 },
      },
    })
  })

  it('ignores an invalid stored OpenAI-compatible block while the selector is hidden', async () => {
    mockConfigurationQuery(configuration({ openaiCompatible: { ...savedOpenaiCompatible, batchSize: 0 } }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '10' } })
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeEnabled()
    expect(within(llmForm).queryByText(/settings have an invalid value/)).not.toBeInTheDocument()
  })

  it('hides the provider selector while Ollama is the only allowed and saved provider', async () => {
    mockConfigurationQuery(configuration())
    renderTab()

    await screen.findByText('LLM Categorization')
    expect(screen.queryByRole('radiogroup', { name: 'Provider' })).not.toBeInTheDocument()
    expect(screen.getByLabelText('Ollama URL')).toBeInTheDocument()
    expect(screen.queryByLabelText('API key')).not.toBeInTheDocument()
  })

  it('swaps the fields when the provider changes', async () => {
    mockConfigurationQuery(configuration({ allowedProviders: bothProviders }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    expect(within(llmForm).getByRole('radiogroup', { name: 'Provider' })).toBeInTheDocument()
    expect(within(llmForm).getByRole('radio', { name: 'Ollama' })).toBeChecked()
    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))

    expect(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' })).toBeChecked()
    expect(within(llmForm).getByLabelText('API base URL')).toHaveAccessibleDescription('Include the version prefix, for example http://llama:8080/v1.')
    expect(within(llmForm).getByLabelText('API key')).toHaveValue('')
    expect(within(llmForm).getByLabelText('Model')).toHaveValue('')
    expect(within(llmForm).getByLabelText('Batch size')).toHaveValue(5)
    expect(within(llmForm).queryByLabelText('Ollama URL')).not.toBeInTheDocument()
    expect(within(llmForm).queryByRole('switch', { name: 'Thinking' })).not.toBeInTheDocument()

    fireEvent.click(within(llmForm).getByRole('radio', { name: 'Ollama' }))
    expect(within(llmForm).getByLabelText('Ollama URL')).toHaveValue('http://ollama:11434')
    expect(within(llmForm).getByRole('switch', { name: 'Thinking' })).toBeInTheDocument()
  })

  it('keeps a saved OpenAI-compatible provider selectable while it is no longer allowed', async () => {
    mockConfigurationQuery(configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    expect(within(llmForm).getAllByRole('radio').map((radio) => radio.textContent)).toEqual(['Ollama', 'OpenAI-compatible'])
    expect(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' })).toBeChecked()
    expect(within(llmForm).getByLabelText('API base URL')).toHaveValue('http://llama:8080/v1')
    expect(within(llmForm).getByLabelText('API key')).toHaveValue('********')
  })

  it('saves a stored OpenAI-compatible provider that is no longer allowed, with the untouched key obfuscated and the model trimmed', async () => {
    const current = configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible })
    mockConfigurationQuery(current)
    const update = captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current },
    })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Model'), { target: { value: ' mistral ' } })
    fireEvent.submit(llmForm)

    await waitFor(() => expect(update.called).toBe(true))
    expect(update.input).toEqual({
      llmCategorization: {
        enabled: true,
        provider: 'OPENAI_COMPATIBLE',
        ollama: { url: 'http://ollama:11434', model: 'llama3', batchSize: 5, think: false, temperature: 0.1, maxOutputTokens: 2048, requestTimeoutSeconds: 300 },
        openaiCompatible: { url: 'http://llama:8080/v1', model: 'mistral', apiKey: '********', batchSize: 50, temperature: 0.2, maxOutputTokens: 4096, requestTimeoutSeconds: 120 },
      },
    })
  })

  it.each([
    ['a replaced API key trimmed', ' test-key ', 'test-key'],
    ['null for a cleared API key', '', null],
  ])('sends %s', async (_name, typed, apiKey) => {
    const current = configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible })
    mockConfigurationQuery(current)
    const update = captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current },
    })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('API key'), { target: { value: typed } })
    fireEvent.submit(llmForm)

    await waitFor(() => expect(update.called).toBe(true))
    expect(update.input).toMatchObject({ llmCategorization: { openaiCompatible: { apiKey } } })
  })

  it('blocks the save while the provider that is not shown holds an invalid value', async () => {
    mockConfigurationQuery(configuration({ allowedProviders: bothProviders }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '0' } })
    fireEvent.click(within(llmForm).getByRole('radio', { name: 'Ollama' }))

    expect(within(llmForm).getByText('The OpenAI-compatible settings have an invalid value. Switch provider to fix it.')).toBeInTheDocument()
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()

    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))
    expect(within(llmForm).queryByText(/settings have an invalid value/)).not.toBeInTheDocument()
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '10' } })
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeEnabled()
  })

  it('rejects a fraction in a whole-number field of either provider', async () => {
    mockConfigurationQuery(configuration({ allowedProviders: bothProviders }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))
    fireEvent.change(within(llmForm).getByLabelText('Temperature'), { target: { value: '0.5' } })
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeEnabled()
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '5.5' } })
    expect(within(llmForm).getByText('Enter a whole number between 1 and 200.')).toBeInTheDocument()
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()

    fireEvent.click(within(llmForm).getByRole('radio', { name: 'Ollama' }))
    expect(within(llmForm).getByText('The OpenAI-compatible settings have an invalid value. Switch provider to fix it.')).toBeInTheDocument()
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()
  })

  it('shows the mask again and a clean card after a save that replaced the API key', async () => {
    let current = configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: { ...savedOpenaiCompatible, apiKey: null } })
    server.use(
      graphql.link('/query').query('Configuration', () => HttpResponse.json({ data: { configuration: current } })),
      graphql.link('/query').mutation('UpdateConfiguration', () => {
        current = configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible })
        return HttpResponse.json({ data: { updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current } } })
      }),
    )
    renderTab()

    await screen.findByText('LLM Categorization')
    fireEvent.change(within(sectionForm('LLM Categorization')).getByLabelText('API key'), { target: { value: 'test-key' } })
    fireEvent.submit(sectionForm('LLM Categorization'))

    await waitFor(() => expect(screen.getByLabelText('API key')).toHaveValue('********'))
    expect(within(sectionForm('LLM Categorization')).queryByRole('button', { name: 'save' })).not.toBeInTheDocument()
  })

  it('shows the selector after the flag was enabled on a tab that was left before its save answered', async () => {
    let allowedProviders = configuration().llmCategorization.allowedProviders
    const saveGate = deferred()
    server.use(
      graphql.link('/query').query('Configuration', () => HttpResponse.json({ data: { configuration: configuration({ allowedProviders }) } })),
      graphql.link('/query').mutation('UpdateConfiguration', async () => {
        await saveGate.wait()
        allowedProviders = bothProviders
        return HttpResponse.json({ data: { updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: configuration({ allowedProviders }) } } })
      }),
    )
    renderWithProviders(<TabSwitch />, { withGraphql: true, auth: { scopes: settingsScopes } })

    fireEvent.click(await screen.findByRole('switch', { name: 'OpenAI-compatible LLM' }))
    fireEvent.click(screen.getByRole('button', { name: 'save' }))
    fireEvent.click(screen.getByRole('button', { name: 'AI integration' }))
    await screen.findByText('LLM Categorization')
    expect(screen.queryByRole('radiogroup', { name: 'Provider' })).not.toBeInTheDocument()

    saveGate.resolve()
    expect(await screen.findByRole('radiogroup', { name: 'Provider' })).toBeInTheDocument()
  })

  it('disables the provider selector while categorization is off', async () => {
    mockConfigurationQuery(configuration({ allowedProviders: bothProviders, enabled: false }))
    renderTab()

    await screen.findByText('LLM Categorization')
    for (const radio of screen.getAllByRole('radio')) expect(radio).toBeDisabled()
  })

  it('disables save while a generation field is out of range', async () => {
    mockConfigurationQuery(configuration())
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '0' } })
    expect(within(llmForm).getByText('Enter a whole number between 1 and 200.')).toBeInTheDocument()
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()

    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '10' } })
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeEnabled()

    fireEvent.change(within(llmForm).getByLabelText('Batch size'), { target: { value: '100' } })
    fireEvent.change(within(llmForm).getByLabelText('Max output tokens'), { target: { value: '1000' } })
    expect(within(llmForm).getByText('Allow at least 20 tokens per transaction in a batch.')).toBeInTheDocument()
    expect(within(llmForm).getByLabelText('Max output tokens')).toHaveAttribute('aria-invalid', 'true')
    expect(within(llmForm).getByRole('button', { name: 'save' })).toBeDisabled()
  })

  it('shows the server error when the connection test fails', async () => {
    mockConfigurationQuery(configuration())
    mockGraphqlError('LlmModels', 'ollama http: error sending request')
    renderTab()

    await screen.findByText('LLM Categorization')
    fireEvent.click(screen.getByRole('button', { name: 'Test connection' }))
    expect(await screen.findByText(/ollama http: error sending request/)).toBeInTheDocument()
  })

  it('offers Test connection only with write access', async () => {
    mockConfigurationQuery(configuration())
    renderTab({ scopes: ['read:settings'] })

    await screen.findByText('LLM Categorization')
    expect(screen.getByRole('button', { name: 'Test connection' })).toBeDisabled()
  })

  it('tests the connection with the URL in the form', async () => {
    mockConfigurationQuery(configuration())
    const models = captureQuery('LlmModels', { llmModels: ['qwen2.5:7b-instruct', 'mistral'] })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Ollama URL'), { target: { value: 'http://ollama.internal:11434' } })
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))

    expect(await within(llmForm).findByText('Found 2 models: qwen2.5:7b-instruct, mistral')).toBeInTheDocument()
    expect(within(llmForm).getByText('Model "llama3" is not in the list reported by this server.')).toBeInTheDocument()
    expect(models.variables).toEqual({ provider: 'OLLAMA', url: 'http://ollama.internal:11434', apiKey: null })

    fireEvent.change(within(llmForm).getByLabelText('Ollama URL'), { target: { value: 'http://other:11434' } })
    expect(within(llmForm).queryByText(/Found 2 models/)).not.toBeInTheDocument()
  })

  it('tests an OpenAI-compatible connection with the stored key, then with a typed one', async () => {
    mockConfigurationQuery(configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible }))
    const models = captureQuery('LlmModels', { llmModels: ['llama3'] })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))
    expect(await within(llmForm).findByText('Found 1 model: llama3')).toBeInTheDocument()
    expect(models.variables).toEqual({ provider: 'OPENAI_COMPATIBLE', url: 'http://llama:8080/v1', apiKey: '********' })

    fireEvent.change(within(llmForm).getByLabelText('API key'), { target: { value: 'test-key' } })
    expect(within(llmForm).queryByText(/Found 1 model/)).not.toBeInTheDocument()
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))
    await waitFor(() => expect(models.calls).toBe(2))
    expect(models.variables).toEqual({ provider: 'OPENAI_COMPATIBLE', url: 'http://llama:8080/v1', apiKey: 'test-key' })
  })

  it('replaces the model list with the error when the same connection is tested again and fails', async () => {
    mockConfigurationQuery(configuration())
    let calls = 0
    server.use(graphql.link('/query').query('LlmModels', () => {
      calls += 1
      return HttpResponse.json(calls === 1 ? { data: { llmModels: ['llama3'] } } : { errors: [{ message: 'The saved API key is only sent to the saved server. Re-enter the API key to test a different server.' }] })
    }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))
    expect(await within(llmForm).findByText('Found 1 model: llama3')).toBeInTheDocument()

    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))
    expect(await within(llmForm).findByText(/The saved API key is only sent to the saved server/)).toBeInTheDocument()
    expect(within(llmForm).queryByText(/Found 1 model/)).not.toBeInTheDocument()
  })

  it('drops the connection result when the provider changes while URL and key stay the same', async () => {
    mockConfigurationQuery(configuration({ allowedProviders: bothProviders, openaiCompatible: { ...savedOpenaiCompatible, url: 'http://ollama:11434', apiKey: null } }))
    mockQuery('LlmModels', { llmModels: ['llama3'] })
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))
    expect(await within(llmForm).findByText('Found 1 model: llama3')).toBeInTheDocument()

    fireEvent.click(within(llmForm).getByRole('radio', { name: 'OpenAI-compatible' }))
    expect(within(llmForm).getByLabelText('API base URL')).toHaveValue('http://ollama:11434')
    expect(within(llmForm).queryByText(/Found 1 model/)).not.toBeInTheDocument()
  })

  it('posts the connection test so a typed API key stays out of the URL', async () => {
    mockConfigurationQuery(configuration({ provider: 'OPENAI_COMPATIBLE', openaiCompatible: savedOpenaiCompatible }))
    const requests: Request[] = []
    server.use(graphql.link('/query').query('LlmModels', ({ request }) => {
      requests.push(request)
      return HttpResponse.json({ data: { llmModels: ['llama3'] } })
    }))
    renderTab()

    await screen.findByText('LLM Categorization')
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('API key'), { target: { value: 'test-key' } })
    fireEvent.click(within(llmForm).getByRole('button', { name: 'Test connection' }))

    expect(await within(llmForm).findByText('Found 1 model: llama3')).toBeInTheDocument()
    expect(requests.map(({ method }) => method)).toEqual(['POST'])
    expect(requests[0].url).not.toContain('test-key')
  })

  it('keeps the MCP redirect hosts editing behavior', async () => {
    const current = configuration()
    mockConfigurationQuery(current)
    const update = captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current },
    })
    renderTab()

    await screen.findByText('MCP')
    const mcpForm = sectionForm('MCP')
    fireEvent.change(within(mcpForm).getByLabelText('Redirect hosts (comma-separated)'), { target: { value: 'claude.ai, mcp.example.com' } })
    fireEvent.submit(mcpForm)

    await waitFor(() => expect(update.called).toBe(true))
    expect(update.input).toEqual({ mcp: { enabled: true, dynamicRedirectHosts: ['claude.ai', 'mcp.example.com'] } })
  })

  it('warns inside the LLM card while the worker is failing', async () => {
    mockConfigurationQuery(configuration())
    mockQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(false) })
    renderTab()

    const banner = (await screen.findByText('LLM connection is experiencing issues. Please fix or disable.')).closest<HTMLElement>('[role="status"]')
    const llmForm = sectionForm('LLM Categorization')
    expect(llmForm).toContainElement(banner)
    expect(llmForm).toHaveClass('border-[rgba(255,178,36,.45)]')
    expect(within(llmForm).getByText('Enabled')).toBeInTheDocument()
    expect(within(llmForm).getByLabelText('Ollama URL')).toHaveValue('http://ollama:11434')
    expect(screen.queryByText('ollama http: error sending request')).not.toBeInTheDocument()
    expect(sectionForm('MCP')).not.toHaveClass('border-[rgba(255,178,36,.45)]')
  })

  it('shows no warning while the worker is healthy', async () => {
    mockConfigurationQuery(configuration())
    renderTab()

    await screen.findByText('LLM Categorization')
    expect(screen.queryByText(/experiencing issues/)).not.toBeInTheDocument()
    expect(sectionForm('LLM Categorization')).toHaveClass('border-border')
  })

  it('refetches the status after a successful save', async () => {
    mockConfigurationQuery(configuration())
    const status = captureQuery('LlmCategorizationStatus', (calls) => ({ llmCategorizationStatus: llmCategorizationStatus(calls === 1) }))
    captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: configuration() },
    })
    renderTab()

    await screen.findByText('LLM Categorization')
    await waitFor(() => expect(status.calls).toBe(1))
    expect(screen.queryByText(/experiencing issues/)).not.toBeInTheDocument()

    const llmForm = sectionForm('LLM Categorization')
    fireEvent.click(within(llmForm).getByRole('switch', { name: 'Enabled' }))
    fireEvent.submit(llmForm)

    await waitFor(() => expect(status.calls).toBe(2))
    expect(await screen.findByText('LLM connection is experiencing issues. Please fix or disable.')).toBeInTheDocument()
  })

  it('refetches the status after saving the MCP section too', async () => {
    mockConfigurationQuery(configuration())
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    captureMutation('UpdateConfiguration', {
      updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: configuration() },
    })
    renderTab()

    await screen.findByText('MCP')
    await waitFor(() => expect(status.calls).toBe(1))
    const mcpForm = sectionForm('MCP')
    fireEvent.change(within(mcpForm).getByLabelText('Redirect hosts (comma-separated)'), { target: { value: 'mcp.example.com' } })
    fireEvent.submit(mcpForm)

    await waitFor(() => expect(status.calls).toBe(2))
  })

  it('does not refetch the status when the save fails', async () => {
    mockConfigurationQuery(configuration())
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    mockGraphqlError('UpdateConfiguration', 'invalid ollama url', { kind: 'mutation' })
    renderTab()

    await screen.findByText('LLM Categorization')
    await waitFor(() => expect(status.calls).toBe(1))
    const llmForm = sectionForm('LLM Categorization')
    fireEvent.change(within(llmForm).getByLabelText('Ollama URL'), { target: { value: 'nope' } })
    fireEvent.submit(llmForm)

    expect(await screen.findByText(/invalid ollama url/)).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(status.calls).toBe(1)
  })

  it('disables Ollama inputs while categorization is off', async () => {
    mockConfigurationQuery(configuration({ enabled: false }))
    renderTab()

    expect(await screen.findByLabelText('Ollama URL')).toBeDisabled()
    expect(screen.getByLabelText('Ollama model')).toBeDisabled()
    expect(screen.getByLabelText('Batch size')).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Test connection' })).toBeDisabled()
  })
})
