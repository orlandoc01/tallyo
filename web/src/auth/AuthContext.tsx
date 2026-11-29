import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Provider } from 'urql'
import { createGraphqlClient } from '../graphql/client'
import { GENERAL_CONFIGURATION_QUERY } from '../graphql/queries'
import type { ExperimentalConfiguration, GeneralConfiguration } from '../types/graphql'
import { AuthContext, EXPERIMENTAL_ALL_OFF, type AuthContextValue, type ExperimentalFlags, type MasterPasswordStatus } from './authContextValue'
import { beginEmailOAuthLogin } from './emailAuth'
import { beginOAuthLogin } from './oauth'
import { getApiBaseUrl } from '../utils/apiUrl'
import { beginPasskeyOAuthLogin } from './webauthn'
import { isPastIdleTimeout, markActivity, useIdleTimeout } from '../hooks/useIdleTimeout'
import { IdleWarning } from './IdleWarning'
import { clearMasterPassword, clearTokens, getMasterPassword, getScopes, hasAccessToken, hasRefreshToken, refreshAccessToken, revokeRefreshToken, setMasterPassword } from './tokenStore'

const fullScopes = [
  'read:transactions',
  'write:transactions',
  'read:accounts',
  'write:accounts',
  'read:users',
  'write:users',
  'read:rules',
  'write:rules',
  'read:categories',
  'write:categories',
  'read:spending',
  'read:cashflow',
  'read:owners',
  'write:owners',
  'read:assets',
  'write:assets',
  'read:wealth',
  'write:wealth',
  'read:holdings',
  'read:portfolio',
  'read:budgets',
  'write:budgets',
  'read:tags',
  'write:tags',
  'read:settings',
  'write:settings',
  'read:taxes',
  'write:taxes',
]

type AuthConfigResponse = {
  master_password_status: MasterPasswordStatus
  email_auth_enabled: boolean
  google_auth_enabled: boolean
  webauthn_enabled: boolean
  disable_all_auth: boolean
  setup_complete?: boolean
  scopes: string[]
}

type GeneralConfigurationResponse = {
  generalConfiguration: GeneralConfiguration
  experimentalConfiguration: ExperimentalConfiguration
}

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const [isAuthenticated, setIsAuthenticated] = useState(() => hasAccessToken() || Boolean(getMasterPassword()))
  const [isLoading, setIsLoading] = useState(() => !hasAccessToken() && hasRefreshToken() && !getMasterPassword())
  const [scopes, setScopes] = useState<string[]>(() => getMasterPassword() ? fullScopes : getScopes())
  const [masterPasswordStatus, setMasterPasswordStatus] = useState<MasterPasswordStatus>('DISABLED')
  const [emailAuthEnabled, setEmailAuthEnabled] = useState(false)
  const [googleAuthEnabled, setGoogleAuthEnabled] = useState(false)
  const [webauthnEnabled, setWebauthnEnabled] = useState(false)
  const [authConfigScopes, setAuthConfigScopes] = useState<string[]>([])
  const [disableAllAuth, setDisableAllAuth] = useState(false)
  const [disableTransactionTracking, setDisableTransactionTracking] = useState(false)
  const [disableWealthTracking, setDisableWealthTracking] = useState(false)
  const [hideOwners, setHideOwners] = useState(false)
  const [experimental, setExperimental] = useState<ExperimentalFlags | null>(null)
  const [setupComplete, setSetupComplete] = useState(true)
  const [authConfigLoaded, setAuthConfigLoaded] = useState(false)
  const [showIdleWarning, setShowIdleWarning] = useState(false)
  const client = useMemo(() => createGraphqlClient(), [])

  const applyAuthConfig = useCallback((data: AuthConfigResponse) => {
    const configScopes = data.scopes ?? []
    setMasterPasswordStatus(data.master_password_status ?? 'DISABLED')
    setEmailAuthEnabled(data.email_auth_enabled)
    setGoogleAuthEnabled(data.google_auth_enabled)
    setWebauthnEnabled(data.webauthn_enabled ?? false)
    setAuthConfigScopes(configScopes)
    setDisableAllAuth(data.disable_all_auth)
    setSetupComplete(data.setup_complete ?? true)
    if (data.disable_all_auth) {
      setIsAuthenticated(true)
      setScopes(configScopes.length > 0 ? configScopes : fullScopes)
      setIsLoading(false)
    } else if (getMasterPassword()) {
      setScopes(configScopes.length > 0 ? configScopes : fullScopes)
    }
  }, [])

  const refreshAuthConfig = useCallback(async () => {
    const res = await fetch(`${getApiBaseUrl()}/auth/config`)
    const data = await res.json() as AuthConfigResponse
    applyAuthConfig(data)
  }, [applyAuthConfig])

  useEffect(() => {
    refreshAuthConfig().catch(() => {
      setMasterPasswordStatus('DISABLED')
      setEmailAuthEnabled(false)
      setGoogleAuthEnabled(false)
      setAuthConfigScopes([])
      setDisableAllAuth(false)
    }).finally(() => setAuthConfigLoaded(true))
  }, [refreshAuthConfig])

  const fetchGeneralConfiguration = useCallback(async () => {
    const result = await client.query<GeneralConfigurationResponse>(GENERAL_CONFIGURATION_QUERY, {}, { requestPolicy: 'network-only' }).toPromise()
    if (result.error) throw result.error
    if (!result.data) throw new Error('general configuration response was empty')
    return result.data
  }, [client])

  const applyGeneralConfiguration = useCallback((general: GeneralConfiguration | null, experimentalFlags: ExperimentalFlags | null) => {
    setDisableTransactionTracking(general?.disableTransactionTracking ?? false)
    setDisableWealthTracking(general?.disableWealthTracking ?? false)
    setHideOwners(general?.hideOwners ?? false)
    setExperimental(experimentalFlags)
  }, [])

  // A response or failure that lands while signed out is dropped, so the flags stay null.
  const signedInRef = useRef(false)

  const refreshGeneralConfiguration = useCallback(async () => {
    const data = await fetchGeneralConfiguration()
    if (signedInRef.current) applyGeneralConfiguration(data.generalConfiguration, data.experimentalConfiguration)
  }, [fetchGeneralConfiguration, applyGeneralConfiguration])

  useEffect(() => {
    signedInRef.current = isAuthenticated
    if (!isAuthenticated) {
      applyGeneralConfiguration(null, null)
      return
    }
    refreshGeneralConfiguration().catch(() => {
      if (signedInRef.current) applyGeneralConfiguration(null, EXPERIMENTAL_ALL_OFF)
    })
  }, [isAuthenticated, refreshGeneralConfiguration, applyGeneralConfiguration])

  useEffect(() => {
    if (isPastIdleTimeout()) {
      clearTokens()
      clearMasterPassword()
      setIsAuthenticated(false)
      setScopes([])
      setIsLoading(false)
      return
    }
    if (hasAccessToken() || getMasterPassword() || !hasRefreshToken()) return
    let cancelled = false
    refreshAccessToken().then((ok) => {
      if (!cancelled) {
        setIsAuthenticated(ok)
        setScopes(getScopes())
        setIsLoading(false)
      }
    })
    return () => {
      cancelled = true
    }
  }, [])

  const logout = () => {
    void revokeRefreshToken()
    clearTokens()
    clearMasterPassword()
    setIsAuthenticated(false)
    setScopes([])
    setShowIdleWarning(false)
  }

  const resetIdleTimer = useIdleTimeout({
    enabled: isAuthenticated && !disableAllAuth,
    onWarn: () => setShowIdleWarning(true),
    onIdle: logout,
  })

  const value = useMemo<AuthContextValue>(
    () => ({
      isAuthenticated,
      isLoading,
      scopes,
      masterPasswordStatus,
      emailAuthEnabled,
      googleAuthEnabled,
      webauthnEnabled,
      disableAllAuth,
      disableTransactionTracking,
      disableWealthTracking,
      hideOwners,
      experimental,
      setupComplete,
      authConfigLoaded,
      login() {
        void beginOAuthLogin()
      },
      loginWithPasskey() {
        return beginPasskeyOAuthLogin()
      },
      loginWithEmail() {
        void beginEmailOAuthLogin()
      },
      refreshGeneralConfiguration,
      loginWithMasterPassword(password: string) {
        setMasterPassword(password)
        markActivity()
        setScopes(authConfigScopes.length > 0 ? authConfigScopes : fullScopes)
        setIsAuthenticated(true)
      },
      logout,
    }),
    [isAuthenticated, isLoading, scopes, masterPasswordStatus, emailAuthEnabled, googleAuthEnabled, webauthnEnabled, authConfigScopes, disableAllAuth, disableTransactionTracking, disableWealthTracking, hideOwners, experimental, setupComplete, authConfigLoaded, refreshGeneralConfiguration],
  )

  return (
    <AuthContext.Provider value={value}>
      <Provider value={client}>{children}</Provider>
      {showIdleWarning ? <IdleWarning onLogout={logout} onStay={() => { resetIdleTimer(); setShowIdleWarning(false) }} /> : null}
    </AuthContext.Provider>
  )
}
