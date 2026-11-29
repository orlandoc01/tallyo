import { useEffect } from 'react'
import { useQuery } from 'urql'
import { LLM_CATEGORIZATION_STATUS_QUERY } from '../graphql/queries'
import type { LlmCategorizationStatus } from '../types/graphql'
import { usePermissions } from './usePermissions'

export const LLM_HEALTH_POLL_MS = 60_000
export const LLM_ATTENTION_TITLE = 'LLM categorization needs attention'

// Every caller shares one urql operation, so only one caller (AppShell) polls.
export function useLlmHealth({ poll = false }: { poll?: boolean } = {}) {
  const { canRead } = usePermissions()
  const pause = !canRead('settings')
  const [{ data }, reexecute] = useQuery<{ llmCategorizationStatus: Pick<LlmCategorizationStatus, 'healthy'> }>({
    query: LLM_CATEGORIZATION_STATUS_QUERY,
    pause,
    requestPolicy: 'cache-and-network',
  })

  useEffect(() => {
    if (pause || !poll) return
    const refreshIfVisible = () => {
      if (document.visibilityState === 'visible') reexecute({ requestPolicy: 'network-only' })
    }
    const interval = window.setInterval(refreshIfVisible, LLM_HEALTH_POLL_MS)
    document.addEventListener('visibilitychange', refreshIfVisible)
    return () => {
      window.clearInterval(interval)
      document.removeEventListener('visibilitychange', refreshIfVisible)
    }
  }, [pause, poll, reexecute])

  return { hasIssue: data?.llmCategorizationStatus.healthy === false }
}
