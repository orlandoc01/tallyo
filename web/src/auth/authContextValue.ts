import { createContext } from 'react'
import type { ExperimentalConfigurationInput } from '../types/graphql'

export type MasterPasswordStatus = 'DISABLED' | 'ENABLED' | 'ENV_VAR_OVERRIDE'

export type ExperimentalFlags = ExperimentalConfigurationInput

export const EXPERIMENTAL_ALL_OFF: ExperimentalFlags = { taxes: false, creditCardsExtended: false, coinbase: false, openaiCompatible: false }

export interface AuthContextValue {
  isAuthenticated: boolean
  isLoading: boolean
  scopes: string[]
  masterPasswordStatus: MasterPasswordStatus
  emailAuthEnabled: boolean
  googleAuthEnabled: boolean
  webauthnEnabled: boolean
  disableAllAuth: boolean
  disableTransactionTracking: boolean
  disableWealthTracking: boolean
  hideOwners: boolean
  // null until the flags have loaded for the current sign-in
  experimental: ExperimentalFlags | null
  setupComplete: boolean
  authConfigLoaded: boolean
  login: () => void
  loginWithPasskey: () => Promise<void>
  loginWithMasterPassword: (password: string) => void
  loginWithEmail: () => void
  refreshGeneralConfiguration: () => Promise<void>
  logout: () => void
}

export const AuthContext = createContext<AuthContextValue | null>(null)
