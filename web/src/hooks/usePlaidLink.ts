import { useCallback, useEffect, useRef, useState } from 'react'
import {
  usePlaidLink as useReactPlaidLink,
  type PlaidLinkOnExit,
  type PlaidLinkOnSuccess,
} from 'react-plaid-link'
import { useMutation } from 'urql'
import { COMPLETE_LINK_UPDATE_MUTATION, CREATE_LINK_TOKEN_MUTATION, CREATE_UPDATE_LINK_TOKEN_MUTATION, EXCHANGE_PUBLIC_TOKEN_MUTATION } from '../graphql/mutations'
import type { CompleteLinkUpdatePayload, ExchangePublicTokenPayload } from '../types/graphql'

interface LinkRequest {
  mode: 'create'
  credentialId: number
  ownerId: string
}

interface UpdateLinkRequest {
  mode: 'update'
  itemId: string
}

type PlaidLinkRequest = LinkRequest | UpdateLinkRequest

interface CreateLinkTokenResult {
  createLinkToken: {
    linkToken: string
    expiration: string
  }
}

interface CreateUpdateLinkTokenResult {
  createUpdateLinkToken: {
    linkToken: string
    expiration: string
  }
}

interface LinkTokenResult {
  error?: { message: string }
  linkToken?: string
}

interface ExchangePublicTokenResult {
  exchangePublicToken: ExchangePublicTokenPayload
}

interface CompleteLinkUpdateResult {
  completeLinkUpdate: CompleteLinkUpdatePayload
}

export function usePlaidLink({ onSuccess, onUpdateSuccess }: { onSuccess?: (payload: ExchangePublicTokenPayload) => void; onUpdateSuccess?: (payload: CompleteLinkUpdatePayload) => void } = {}) {
  const [request, setRequest] = useState<PlaidLinkRequest | null>(null)
  const [linkToken, setLinkToken] = useState<string | null>(null)
  const [isCreatingToken, setIsCreatingToken] = useState(false)
  const [isExchanging, setIsExchanging] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const attemptRef = useRef(0)
  const [, createLinkToken] = useMutation<CreateLinkTokenResult, { input: { credentialId: number; ownerId: string } }>(CREATE_LINK_TOKEN_MUTATION)
  const [, createUpdateLinkToken] = useMutation<CreateUpdateLinkTokenResult, { itemId: string }>(CREATE_UPDATE_LINK_TOKEN_MUTATION)
  const [, exchangePublicToken] = useMutation<
    ExchangePublicTokenResult,
    { input: { credentialId: number; ownerId: string; publicToken: string; institutionId?: string; institutionName?: string } }
  >(EXCHANGE_PUBLIC_TOKEN_MUTATION)
  const [, completeLinkUpdate] = useMutation<CompleteLinkUpdateResult, { itemId: string }>(COMPLETE_LINK_UPDATE_MUTATION)

  const reset = useCallback(() => {
    attemptRef.current += 1
    setRequest(null)
    setLinkToken(null)
    setIsCreatingToken(false)
    setIsExchanging(false)
    setError(null)
  }, [])

  const handleSuccess = useCallback<PlaidLinkOnSuccess>(
    async (publicToken, metadata) => {
      if (!request) return

      const attempt = attemptRef.current
      const isCurrentAttempt = () => attemptRef.current === attempt
      const failExchange = (message: string) => {
        if (!isCurrentAttempt()) return
        setIsExchanging(false)
        setError(message)
      }
      setIsExchanging(true)
      setError(null)

      if (request.mode === 'update') {
        const result = await completeLinkUpdate({ itemId: request.itemId })

        if (result.error) {
          failExchange(result.error.message)
          return
        }

        if (result.data?.completeLinkUpdate) {
          onUpdateSuccess?.(result.data.completeLinkUpdate)
        }

        if (isCurrentAttempt()) reset()
        return
      }

      const institution = metadata.institution
      const result = await exchangePublicToken({
        input: {
          credentialId: request.credentialId,
          ownerId: request.ownerId,
          publicToken,
          institutionId: institution?.institution_id,
          institutionName: institution?.name,
        },
      })

      if (result.error) {
        failExchange(result.error.message)
        return
      }

      if (result.data?.exchangePublicToken) {
        onSuccess?.(result.data.exchangePublicToken)
      }

      if (isCurrentAttempt()) reset()
    },
    [completeLinkUpdate, exchangePublicToken, onSuccess, onUpdateSuccess, request, reset],
  )

  const handleExit = useCallback<PlaidLinkOnExit>((exitError) => {
    reset()
    if (exitError) setError(exitError.display_message || exitError.error_message || exitError.error_code)
  }, [reset])

  const { open, ready } = useReactPlaidLink({
    token: linkToken,
    onSuccess: handleSuccess,
    onExit: handleExit,
  })
  // react-plaid-link keeps returning the previous, destroyed handler's open until the handler for a new token exists.
  const lastOpenRef = useRef<typeof open | null>(null)

  useEffect(() => {
    if (!linkToken || !ready || lastOpenRef.current === open) return

    lastOpenRef.current = open
    open()
  }, [linkToken, open, ready])

  const beginLink = useCallback(
    async (nextRequest: PlaidLinkRequest, createToken: () => Promise<LinkTokenResult>) => {
      reset()
      const attempt = attemptRef.current
      setRequest(nextRequest)
      setIsCreatingToken(true)

      const result = await createToken()
      if (attemptRef.current !== attempt) return

      setIsCreatingToken(false)

      if (result.error) {
        setError(result.error.message)
        setRequest(null)
        return
      }

      setLinkToken(result.linkToken ?? null)
    },
    [reset],
  )

  const startLink = useCallback(
    (credentialId: number, ownerId: string) => beginLink({ mode: 'create', credentialId, ownerId }, async () => {
      const result = await createLinkToken({ input: { credentialId, ownerId } })
      return { error: result.error, linkToken: result.data?.createLinkToken.linkToken }
    }),
    [beginLink, createLinkToken],
  )

  const startUpdateLink = useCallback(
    (itemId: string) => beginLink({ mode: 'update', itemId }, async () => {
      const result = await createUpdateLinkToken({ itemId })
      return { error: result.error, linkToken: result.data?.createUpdateLinkToken.linkToken }
    }),
    [beginLink, createUpdateLinkToken],
  )

  return {
    startLink,
    startUpdateLink,
    reset,
    error,
    isLoading: isCreatingToken || isExchanging || Boolean(linkToken && !ready),
  }
}
