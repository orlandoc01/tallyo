import { useState } from 'react'
import { useQuery } from 'urql'

import { LLM_MODELS_QUERY } from '../../graphql/queries'
import type { QueryllmModelsArgs } from '../../types/graphql'
import { Button } from '../common/Button'
import { nullIfBlank } from './configParsing'

const POST_ONLY = { preferGetMethod: false } as const

export function LlmConnectionTest({ provider, url, apiKey, model, disabled }: Pick<QueryllmModelsArgs, 'provider' | 'url'> & { apiKey: string; model: string; disabled: boolean }) {
  const [tested, setTested] = useState<QueryllmModelsArgs | null>(null)
  const current: QueryllmModelsArgs = { provider, url: url.trim(), apiKey: nullIfBlank(apiKey) }
  const [{ data, error, fetching }, reexecute] = useQuery<{ llmModels: string[] }, QueryllmModelsArgs>({
    query: LLM_MODELS_QUERY,
    context: POST_ONLY,
    variables: tested ?? current,
    pause: tested === null,
    requestPolicy: 'network-only',
  })
  const stale = tested?.provider !== current.provider || tested.url !== current.url || tested.apiKey !== current.apiKey

  function test() {
    if (stale) setTested(current)
    else reexecute({ requestPolicy: 'network-only' })
  }

  return (
    <div className="space-y-1.5">
      <Button disabled={disabled || current.url === '' || fetching} onClick={test} size="sm" type="button" variant="secondary">
        {fetching ? 'Testing…' : 'Test connection'}
      </Button>
      {stale || fetching ? null : <TestResult error={error?.message} model={model} models={data?.llmModels} />}
    </div>
  )
}

function TestResult({ error, model, models }: { error?: string; model: string; models?: string[] }) {
  if (error) return <p className="text-xs text-negative">{error}</p>
  if (!models) return null
  return (
    <div className="space-y-0.5 text-xs">
      <p className="text-text-2">Found {models.length} {models.length === 1 ? 'model' : 'models'}{models.length > 0 ? `: ${models.join(', ')}` : ''}</p>
      {model.trim() !== '' && !models.includes(model.trim()) ? <p className="text-warning">Model "{model.trim()}" is not in the list reported by this server.</p> : null}
    </div>
  )
}
