// AUTO-GENERATED from ../schema/*.graphql by scripts/generate-types.mjs.
// Do not edit by hand — run `npm run generate:types` instead.

export type Maybe<T> = T | null;
export type InputMaybe<T> = Maybe<T>;
/** All built-in and custom scalars, mapped to their actual values */
export interface Scalars {
  ID: { input: string; output: string; }
  String: { input: string; output: string; }
  Boolean: { input: boolean; output: boolean; }
  Int: { input: number; output: number; }
  Float: { input: number; output: number; }
  Date: { input: string; output: string; }
  DateTime: { input: string; output: string; }
  Money: { input: number; output: number; }
}

export type AccountType =
  | 'DEPOSITORY'
  | 'CREDIT'
  | 'LOAN'
  | 'INVESTMENT'
  | 'OTHER'
  | 'PROPERTY'
  | 'CRYPTO_WALLET';

export type PlaidEnvironment =
  | 'SANDBOX'
  | 'DEVELOPMENT'
  | 'PRODUCTION';

export type PlaidItemHealthState =
  | 'HEALTHY'
  | 'LINK_UPDATE_REQUIRED'
  | 'SYNC_ERROR';

/** A household owner that accounts and connections are attributed to. */
export interface Owner extends Node {
  __typename?: 'Owner';
  id: Scalars['ID']['output'];
  name: Scalars['String']['output'];
}

export interface OwnerList {
  __typename?: 'OwnerList';
  items: Array<Owner>;
}

export interface Account extends Node {
  __typename?: 'Account';
  id: Scalars['ID']['output'];
  /** The data provider connection for this account. Null for manual accounts. */
  connection?: Maybe<Connection>;
  owner: Owner;
  name: Scalars['String']['output'];
  type: AccountType;
  subtype?: Maybe<Scalars['String']['output']>;
  /** Last 4 digits of the account number. Null for manually created accounts. */
  mask?: Maybe<Scalars['String']['output']>;
  /** Free-form documentation notes visible only in account details. */
  notes?: Maybe<Scalars['String']['output']>;
  closed: Scalars['Boolean']['output'];
  hidden: Scalars['Boolean']['output'];
  /** Date the account was opened, if known. Set manually; providers do not supply it. */
  openedAt?: Maybe<Scalars['Date']['output']>;
  /** Date the account was closed, if known. Informational; does not drive `closed`. */
  closedAt?: Maybe<Scalars['Date']['output']>;
  /**
   * True when the provider could not infer the account type and defaulted it.
   * Cleared when a user sets or confirms the type via updateAccount.
   */
  needsReview: Scalars['Boolean']['output'];
  /** True for accounts created manually (not synced from Plaid). */
  manual: Scalars['Boolean']['output'];
  /** True when the account type is managed by its backing link and cannot be edited directly. */
  typeLocked: Scalars['Boolean']['output'];
  lastSyncedAt?: Maybe<Scalars['DateTime']['output']>;
  /** Type-specific details. Currently only CREDIT accounts carry any; null otherwise. */
  details?: Maybe<AccountDetails>;
  createdAt: Scalars['DateTime']['output'];
  updatedAt: Scalars['DateTime']['output'];
  /** Most recent account snapshot, including the per-asset holdings captured for that local day. */
  latestSnapshot?: Maybe<AccountSnapshot>;
  /** Wealth-owned property details for PROPERTY accounts backed by linked assets. */
  accountWealthProperty?: Maybe<AccountWealthProperty>;
}

export interface AccountList {
  __typename?: 'AccountList';
  items: Array<Account>;
}

/** Per-type account details. One member per account type that has any. */
export type AccountDetails = CreditCardDetails;

/** Card metadata for CREDIT accounts. */
export interface CreditCardDetails {
  __typename?: 'CreditCardDetails';
  creditLimit?: Maybe<Scalars['Money']['output']>;
  annualFee?: Maybe<Scalars['Money']['output']>;
  /** Next annual fee date. Rolled forward one year by a daily job once it passes, while the card is open. */
  annualFeeDate?: Maybe<Scalars['Date']['output']>;
  /** Business cards do not count toward Chase 5/24. */
  isBusiness: Scalars['Boolean']['output'];
}

/** An EVM wallet. Balances are synced across chains via an external provider. */
export interface EVMWallet {
  __typename?: 'EVMWallet';
  address: Scalars['String']['output'];
  chainIds: Array<Scalars['String']['output']>;
}

export interface EVMChain {
  __typename?: 'EVMChain';
  id: Scalars['String']['output'];
  name: Scalars['String']['output'];
}

export interface EVMChainList {
  __typename?: 'EVMChainList';
  items: Array<EVMChain>;
}

/** A linked SimpleFIN connection (one institution under an Access Token). */
export interface SimpleFinConnection extends Node {
  __typename?: 'SimpleFinConnection';
  id: Scalars['ID']['output'];
  orgDomain?: Maybe<Scalars['String']['output']>;
  orgUrl?: Maybe<Scalars['String']['output']>;
  accounts: Array<Account>;
  lastSyncedAt?: Maybe<Scalars['DateTime']['output']>;
  createdAt: Scalars['DateTime']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

/** A claimed SimpleFIN Access Token. The underlying Access URL is write-only. */
export interface SimpleFinAccessToken extends Node {
  __typename?: 'SimpleFinAccessToken';
  id: Scalars['ID']['output'];
  label?: Maybe<Scalars['String']['output']>;
  owner: Owner;
  connections: Array<SimpleFinConnection>;
  syncCron: Scalars['String']['output'];
  lastSyncedAt?: Maybe<Scalars['DateTime']['output']>;
  nextSyncAt?: Maybe<Scalars['DateTime']['output']>;
  createdAt: Scalars['DateTime']['output'];
}

export interface SimpleFinAccessTokenList {
  __typename?: 'SimpleFinAccessTokenList';
  items: Array<SimpleFinAccessToken>;
}

/** A linked Coinbase account. Every Coinbase balance syncs into one tallyo account. The key is write-only. */
export interface CoinbaseConnection {
  __typename?: 'CoinbaseConnection';
  /** API key name: organizations/{org}/apiKeys/{id}, or the bare key ID (a UUID). */
  keyName: Scalars['String']['output'];
  /** Time of the last successful balance sync. */
  lastSyncedAt?: Maybe<Scalars['DateTime']['output']>;
  /** Message from the last failed balance sync; null when the last sync succeeded. */
  syncError?: Maybe<Scalars['String']['output']>;
}

/** A Plaid item or other data provider. */
export type ConnectionProvider = PlaidItem | EVMWallet | SimpleFinConnection | CoinbaseConnection;

/**
 * A generic connection abstraction over any data provider (Plaid, Debank, etc.).
 * Each connection maps to a row in the `connections` table via (source_table, source_id).
 */
export interface Connection extends Node {
  __typename?: 'Connection';
  id: Scalars['ID']['output'];
  /** Institution or display name for this provider connection. */
  name?: Maybe<Scalars['String']['output']>;
  owner: Owner;
  isActive: Scalars['Boolean']['output'];
  provider?: Maybe<ConnectionProvider>;
}

export interface ConnectionList {
  __typename?: 'ConnectionList';
  items: Array<Connection>;
}

/**
 * A linked Plaid connection representing one financial institution. Each item
 * holds an access token and sync cursor, and maps to one or more Accounts.
 */
export interface PlaidItem extends Node {
  __typename?: 'PlaidItem';
  id: Scalars['ID']['output'];
  credential: PlaidCredential;
  /** Plaid institution ID (e.g. "ins_3"). */
  institutionId?: Maybe<Scalars['String']['output']>;
  accounts: Array<Account>;
  lastSyncedAt?: Maybe<Scalars['DateTime']['output']>;
  /** Current Plaid Item health state. LINK_UPDATE_REQUIRED means use Link update mode. */
  healthState: PlaidItemHealthState;
  /** Last Plaid error code that changed healthState, if any. */
  healthErrorCode?: Maybe<Scalars['String']['output']>;
  /** Last Plaid error message that changed healthState, if any. */
  healthErrorMessage?: Maybe<Scalars['String']['output']>;
  /** When the current healthState was last written. */
  healthUpdatedAt?: Maybe<Scalars['DateTime']['output']>;
  syncCron: Scalars['String']['output'];
  recurringSyncCron: Scalars['String']['output'];
  nextSyncAt?: Maybe<Scalars['DateTime']['output']>;
  nextRecurringSyncAt?: Maybe<Scalars['DateTime']['output']>;
  /** Whether this item is actively syncing. False = soft-deleted. */
  isActive: Scalars['Boolean']['output'];
  createdAt: Scalars['DateTime']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

export interface PlaidItemList {
  __typename?: 'PlaidItemList';
  items: Array<PlaidItem>;
}

export interface ConnectionsInput {
  includeInactive?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface PlaidItemsInput {
  includeInactive?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface CreateSimpleFinAccessTokenInput {
  /** The base64-encoded one-time Setup Token from SimpleFIN Bridge. */
  setupToken: Scalars['String']['input'];
  ownerId: Scalars['ID']['input'];
  label?: InputMaybe<Scalars['String']['input']>;
}

export interface CreateSimpleFinAccessTokenPayload {
  __typename?: 'CreateSimpleFinAccessTokenPayload';
  accessToken: SimpleFinAccessToken;
  connections: Array<SimpleFinConnection>;
  accounts: Array<Account>;
}

export interface CreateOwnerInput {
  name: Scalars['String']['input'];
}

/** Replaces the account's card details as a whole. Omitted fields become null. */
export interface CreditCardDetailsInput {
  creditLimit?: InputMaybe<Scalars['Money']['input']>;
  annualFee?: InputMaybe<Scalars['Money']['input']>;
  annualFeeDate?: InputMaybe<Scalars['Date']['input']>;
  isBusiness?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface CreateManualAccountInput {
  /** The Connection (provider) this account is grouped under. Null for truly manual accounts. */
  connectionId?: InputMaybe<Scalars['ID']['input']>;
  name: Scalars['String']['input'];
  ownerId: Scalars['ID']['input'];
  type: AccountType;
  notes?: InputMaybe<Scalars['String']['input']>;
  closed?: InputMaybe<Scalars['Boolean']['input']>;
  hidden?: InputMaybe<Scalars['Boolean']['input']>;
  openedAt?: InputMaybe<Scalars['Date']['input']>;
  closedAt?: InputMaybe<Scalars['Date']['input']>;
  /** Only valid when type is CREDIT. */
  creditCard?: InputMaybe<CreditCardDetailsInput>;
}

export interface CreateManualAccountPayload {
  __typename?: 'CreateManualAccountPayload';
  account: Account;
}

export interface UpdateAccountInput {
  id: Scalars['ID']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  ownerId?: InputMaybe<Scalars['ID']['input']>;
  type?: InputMaybe<AccountType>;
  /** Plaid account subtype (e.g. "checking", "credit card"). Must be a valid Plaid subtype string. */
  subtype?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
  closed?: InputMaybe<Scalars['Boolean']['input']>;
  hidden?: InputMaybe<Scalars['Boolean']['input']>;
  /** Omitted or null leaves the stored date unchanged; it cannot be cleared. */
  openedAt?: InputMaybe<Scalars['Date']['input']>;
  /** Omitted or null leaves the stored date unchanged; it cannot be cleared. */
  closedAt?: InputMaybe<Scalars['Date']['input']>;
  /** Only valid when the account type is CREDIT. */
  creditCard?: InputMaybe<CreditCardDetailsInput>;
}

export interface UpdateAccountPayload {
  __typename?: 'UpdateAccountPayload';
  account: Account;
}

export interface RemoveManualAccountInput {
  id: Scalars['ID']['input'];
}

export interface RemoveManualAccountPayload {
  __typename?: 'RemoveManualAccountPayload';
  success: Scalars['Boolean']['output'];
}

export interface UpdateConnectionInput {
  connectionId: Scalars['ID']['input'];
  isActive?: InputMaybe<Scalars['Boolean']['input']>;
  syncCron?: InputMaybe<Scalars['String']['input']>;
  recurringSyncCron?: InputMaybe<Scalars['String']['input']>;
  chainIds?: InputMaybe<Array<Scalars['String']['input']>>;
}

export interface UpdateConnectionPayload {
  __typename?: 'UpdateConnectionPayload';
  connection: Connection;
}

export interface DeleteConnectionInput {
  connectionId: Scalars['ID']['input'];
}

export interface DeleteConnectionPayload {
  __typename?: 'DeleteConnectionPayload';
  success: Scalars['Boolean']['output'];
}

export interface LinkEVMWalletInput {
  /** EVM address (0x followed by 40 hex characters). */
  address: Scalars['String']['input'];
  chainIds: Array<Scalars['String']['input']>;
  ownerId: Scalars['ID']['input'];
  /** Human-readable label; defaults to a truncated version of the address. */
  label?: InputMaybe<Scalars['String']['input']>;
}

export interface LinkEVMWalletPayload {
  __typename?: 'LinkEVMWalletPayload';
  connection: Connection;
  account: Account;
}

export interface LinkCoinbaseInput {
  keyName: Scalars['String']['input'];
  /** ECDSA P-256 private key in PEM form, or the base64 Ed25519 key. Stored server-side, never returned. */
  privateKey: Scalars['String']['input'];
  ownerId: Scalars['ID']['input'];
  /** Human-readable label; defaults to "Coinbase". */
  label?: InputMaybe<Scalars['String']['input']>;
}

export interface LinkCoinbasePayload {
  __typename?: 'LinkCoinbasePayload';
  connection: Connection;
  account: Account;
}

export interface UpdateCoinbaseKeyInput {
  connectionId: Scalars['ID']['input'];
  keyName: Scalars['String']['input'];
  privateKey: Scalars['String']['input'];
}

export interface UpdateCoinbaseKeyPayload {
  __typename?: 'UpdateCoinbaseKeyPayload';
  connection: Connection;
}

export interface CreateLinkTokenInput {
  credentialId: Scalars['Int']['input'];
  ownerId: Scalars['ID']['input'];
}

export interface CreateLinkTokenPayload {
  __typename?: 'CreateLinkTokenPayload';
  linkToken: Scalars['String']['output'];
  expiration: Scalars['DateTime']['output'];
}

export interface ExchangePublicTokenInput {
  publicToken: Scalars['String']['input'];
  credentialId: Scalars['Int']['input'];
  ownerId: Scalars['ID']['input'];
  institutionId?: InputMaybe<Scalars['String']['input']>;
  institutionName?: InputMaybe<Scalars['String']['input']>;
}

export interface ExchangePublicTokenPayload {
  __typename?: 'ExchangePublicTokenPayload';
  item: PlaidItem;
  /** Accounts discovered during the initial item sync. */
  accounts: Array<Account>;
}

export interface CompleteLinkUpdatePayload {
  __typename?: 'CompleteLinkUpdatePayload';
  item: PlaidItem;
}

/** Access role assigned to a user. */
export type Role =
  | 'ADMIN'
  | 'WRITER'
  | 'READONLY'
  | 'SPEND_TRACKER'
  | 'CASHFLOW_TRACKER'
  | 'NET_WORTH_TRACKER'
  | 'PORTFOLIO_TRACKER';

/** A user authorized to access the dashboard. */
export interface User extends Node {
  __typename?: 'User';
  id: Scalars['ID']['output'];
  email: Scalars['String']['output'];
  role: Role;
  createdAt: Scalars['DateTime']['output'];
}

export interface UserList {
  __typename?: 'UserList';
  items: Array<User>;
}

/** Resolved server configuration. Secret values are obfuscated. */
export interface Configuration {
  __typename?: 'Configuration';
  configFilePath?: Maybe<Scalars['String']['output']>;
  dbPath: Scalars['String']['output'];
  port: Scalars['String']['output'];
  syncOff: Scalars['Boolean']['output'];
  locale: Locale;
  general: GeneralConfiguration;
  experimental: ExperimentalConfiguration;
  authorization: AuthorizationConfiguration;
  llmCategorization: LlmCategorizationConfiguration;
  googleAuthn: GoogleAuthnConfiguration;
  passKeyAuthn: PassKeyAuthnConfiguration;
  emailCodeAuthn: EmailCodeAuthnConfiguration;
  mcp: McpConfiguration;
  security: SecurityConfiguration;
}

export interface GeneralConfiguration {
  __typename?: 'GeneralConfiguration';
  disableTransactionTracking: Scalars['Boolean']['output'];
  disableWealthTracking: Scalars['Boolean']['output'];
  hideOwners: Scalars['Boolean']['output'];
}

/**
 * Opt-in switches for features still in development. Their APIs may change in breaking ways between releases.
 * A disabled feature is hidden from the web app and its MCP tools are unavailable; stored data is kept.
 */
export interface ExperimentalConfiguration {
  __typename?: 'ExperimentalConfiguration';
  /** Tax projections: the Taxes page and the tax MCP tools. */
  taxes: Scalars['Boolean']['output'];
  /** Credit card details on accounts (limit, annual fee, business flag) and card statistics. */
  creditCardsExtended: Scalars['Boolean']['output'];
  /** Coinbase account linking. */
  coinbase: Scalars['Boolean']['output'];
  /** OpenAI-compatible backends for LLM categorization (llama.cpp, vLLM, LM Studio, hosted providers). */
  openaiCompatible: Scalars['Boolean']['output'];
}

export interface AuthorizationConfiguration {
  __typename?: 'AuthorizationConfiguration';
  masterPassword?: Maybe<Scalars['String']['output']>;
  disableAllAuth: Scalars['Boolean']['output'];
  oauthIssuerUrl: Scalars['String']['output'];
  frontendRedirectUris: Array<Scalars['String']['output']>;
  accessTokenLifetime: Scalars['String']['output'];
  refreshTokenLifetime: Scalars['String']['output'];
  devCorsAllowedOrigins?: Maybe<Array<Scalars['String']['output']>>;
}

/** LLM transaction-categorization backend. */
export type LlmProvider =
  | 'OLLAMA'
  | 'OPENAI_COMPATIBLE';

export interface LlmCategorizationConfiguration {
  __typename?: 'LlmCategorizationConfiguration';
  enabled: Scalars['Boolean']['output'];
  provider: LlmProvider;
  /** Providers selectable in this deployment. OPENAI_COMPATIBLE is listed only while the `openaiCompatible` experimental flag is on. */
  allowedProviders: Array<LlmProvider>;
  ollama: OllamaProviderConfiguration;
  openaiCompatible: OpenaiCompatibleProviderConfiguration;
}

/** Health of the background LLM categorization worker. */
export interface LlmCategorizationStatus {
  __typename?: 'LlmCategorizationStatus';
  /** False when categorization is enabled and its most recent batch failed. Always true when disabled. */
  healthy: Scalars['Boolean']['output'];
  lastError?: Maybe<Scalars['String']['output']>;
  lastErrorAt?: Maybe<Scalars['DateTime']['output']>;
  lastSuccessAt?: Maybe<Scalars['DateTime']['output']>;
}

export interface OllamaProviderConfiguration {
  __typename?: 'OllamaProviderConfiguration';
  url?: Maybe<Scalars['String']['output']>;
  model: Scalars['String']['output'];
  /** Transactions per /api/generate call. 1 to 200. */
  batchSize: Scalars['Int']['output'];
  /** Ask reasoning models to think before answering. */
  think: Scalars['Boolean']['output'];
  /** Sampling temperature. 0.0 to 2.0. Ignored by backends without sampling controls. */
  temperature: Scalars['Float']['output'];
  /** Output token budget per call (Ollama num_predict). 64 to 65535. */
  maxOutputTokens: Scalars['Int']['output'];
  /** HTTP timeout per call. 10 to 3600. */
  requestTimeoutSeconds: Scalars['Int']['output'];
}

export interface OpenaiCompatibleProviderConfiguration {
  __typename?: 'OpenaiCompatibleProviderConfiguration';
  /** API base URL including the version prefix, for example http://llama:8080/v1. */
  url?: Maybe<Scalars['String']['output']>;
  model: Scalars['String']['output'];
  /** Bearer token. Obfuscated when set. */
  apiKey?: Maybe<Scalars['String']['output']>;
  /** Transactions per /chat/completions call. 1 to 200. */
  batchSize: Scalars['Int']['output'];
  /** Sampling temperature. 0.0 to 2.0. */
  temperature: Scalars['Float']['output'];
  /** Output token budget per call (max_tokens). 64 to 65535. */
  maxOutputTokens: Scalars['Int']['output'];
  /** HTTP timeout per call. 10 to 3600. */
  requestTimeoutSeconds: Scalars['Int']['output'];
}

export interface GoogleAuthnConfiguration {
  __typename?: 'GoogleAuthnConfiguration';
  enabled: Scalars['Boolean']['output'];
  googleClientId?: Maybe<Scalars['String']['output']>;
  googleClientSecret?: Maybe<Scalars['String']['output']>;
}

export interface PassKeyAuthnConfiguration {
  __typename?: 'PassKeyAuthnConfiguration';
  enabled: Scalars['Boolean']['output'];
  webauthnRpId?: Maybe<Scalars['String']['output']>;
  webauthnRpName: Scalars['String']['output'];
  webauthnRpOrigins?: Maybe<Array<Scalars['String']['output']>>;
}

export interface EmailCodeAuthnConfiguration {
  __typename?: 'EmailCodeAuthnConfiguration';
  enabled: Scalars['Boolean']['output'];
  smtpHost?: Maybe<Scalars['String']['output']>;
  smtpPort: Scalars['String']['output'];
  smtpFrom?: Maybe<Scalars['String']['output']>;
  smtpUsername?: Maybe<Scalars['String']['output']>;
  smtpPassword?: Maybe<Scalars['String']['output']>;
}

export interface McpConfiguration {
  __typename?: 'McpConfiguration';
  enabled: Scalars['Boolean']['output'];
  /** Hosts allowed as HTTPS redirect URIs for dynamically registered MCP clients. */
  dynamicRedirectHosts?: Maybe<Array<Scalars['String']['output']>>;
}

export interface SecurityConfiguration {
  __typename?: 'SecurityConfiguration';
  trustedProxyCidrs: Array<Scalars['String']['output']>;
}

export interface Locale {
  __typename?: 'Locale';
  timezone: Scalars['String']['output'];
}

/**
 * A Plaid API credential pair (client_id + secret). Secrets are never exposed
 * via the API — only the client_id and metadata are returned.
 */
export interface PlaidCredential {
  __typename?: 'PlaidCredential';
  id: Scalars['Int']['output'];
  clientId: Scalars['String']['output'];
  environment: PlaidEnvironment;
  /** Human-readable label for credential selection UI (e.g. "Primary", "Overflow"). */
  label?: Maybe<Scalars['String']['output']>;
  /** Number of active PlaidItems using this credential. */
  itemCount: Scalars['Int']['output'];
  createdAt: Scalars['DateTime']['output'];
}

export interface PlaidCredentialList {
  __typename?: 'PlaidCredentialList';
  items: Array<PlaidCredential>;
}

export interface AddUserInput {
  email: Scalars['String']['input'];
  role?: InputMaybe<Role>;
}

export interface AddUserPayload {
  __typename?: 'AddUserPayload';
  user: User;
}

export interface CreateInviteLinkInput {
  userId: Scalars['ID']['input'];
}

export interface CreateInviteLinkPayload {
  __typename?: 'CreateInviteLinkPayload';
  url: Scalars['String']['output'];
  expiresAt: Scalars['DateTime']['output'];
}

export interface RemoveUserInput {
  id: Scalars['ID']['input'];
}

export interface RemoveUserPayload {
  __typename?: 'RemoveUserPayload';
  success: Scalars['Boolean']['output'];
}

export interface UpdateUserInput {
  id: Scalars['ID']['input'];
  role: Role;
}

export interface UpdateUserPayload {
  __typename?: 'UpdateUserPayload';
  user: User;
}

export interface CreatePlaidCredentialInput {
  clientId: Scalars['String']['input'];
  secret: Scalars['String']['input'];
  environment: PlaidEnvironment;
  label?: InputMaybe<Scalars['String']['input']>;
}

export interface CreatePlaidCredentialPayload {
  __typename?: 'CreatePlaidCredentialPayload';
  credential: PlaidCredential;
}

export interface UpdatePlaidCredentialInput {
  id: Scalars['Int']['input'];
  secret: Scalars['String']['input'];
  environment: PlaidEnvironment;
}

export interface UpdatePlaidCredentialPayload {
  __typename?: 'UpdatePlaidCredentialPayload';
  credential: PlaidCredential;
}

export interface DeletePlaidCredentialInput {
  id: Scalars['Int']['input'];
}

export interface DeletePlaidCredentialPayload {
  __typename?: 'DeletePlaidCredentialPayload';
  success: Scalars['Boolean']['output'];
}

export interface LlmCategorizationConfigurationInput {
  enabled: Scalars['Boolean']['input'];
  provider: LlmProvider;
  ollama: OllamaProviderConfigurationInput;
  /** Omit to keep the stored OpenAI-compatible settings. */
  openaiCompatible?: InputMaybe<OpenaiCompatibleProviderConfigurationInput>;
}

export interface OllamaProviderConfigurationInput {
  url?: InputMaybe<Scalars['String']['input']>;
  model: Scalars['String']['input'];
  /** Omit to keep the server default. */
  batchSize?: InputMaybe<Scalars['Int']['input']>;
  think?: InputMaybe<Scalars['Boolean']['input']>;
  temperature?: InputMaybe<Scalars['Float']['input']>;
  maxOutputTokens?: InputMaybe<Scalars['Int']['input']>;
  requestTimeoutSeconds?: InputMaybe<Scalars['Int']['input']>;
}

export interface OpenaiCompatibleProviderConfigurationInput {
  url?: InputMaybe<Scalars['String']['input']>;
  model: Scalars['String']['input'];
  /**
   * Send the obfuscated value to keep the stored key; null clears it. Keeping the stored key is refused when `url`
   * has a different origin (scheme, host and port) than the stored URL: send the key itself to use a different server.
   */
  apiKey?: InputMaybe<Scalars['String']['input']>;
  /** Omit to keep the server default. */
  batchSize?: InputMaybe<Scalars['Int']['input']>;
  temperature?: InputMaybe<Scalars['Float']['input']>;
  maxOutputTokens?: InputMaybe<Scalars['Int']['input']>;
  requestTimeoutSeconds?: InputMaybe<Scalars['Int']['input']>;
}

export interface GoogleAuthnConfigurationInput {
  enabled: Scalars['Boolean']['input'];
  googleClientId?: InputMaybe<Scalars['String']['input']>;
  googleClientSecret?: InputMaybe<Scalars['String']['input']>;
}

export interface PassKeyAuthnConfigurationInput {
  enabled: Scalars['Boolean']['input'];
  webauthnRpId?: InputMaybe<Scalars['String']['input']>;
  webauthnRpName: Scalars['String']['input'];
  webauthnRpOrigins?: InputMaybe<Array<Scalars['String']['input']>>;
}

export interface EmailCodeAuthnConfigurationInput {
  enabled: Scalars['Boolean']['input'];
  smtpHost?: InputMaybe<Scalars['String']['input']>;
  smtpPort: Scalars['String']['input'];
  smtpFrom?: InputMaybe<Scalars['String']['input']>;
  smtpUsername?: InputMaybe<Scalars['String']['input']>;
  smtpPassword?: InputMaybe<Scalars['String']['input']>;
}

export interface McpConfigurationInput {
  enabled: Scalars['Boolean']['input'];
  dynamicRedirectHosts?: InputMaybe<Array<Scalars['String']['input']>>;
}

export interface SecurityConfigurationInput {
  trustedProxyCidrs: Array<Scalars['String']['input']>;
}

export interface AuthorizationConfigurationInput {
  masterPassword?: InputMaybe<Scalars['String']['input']>;
  disableAllAuth: Scalars['Boolean']['input'];
  oauthIssuerUrl: Scalars['String']['input'];
  frontendRedirectUris: Array<Scalars['String']['input']>;
  accessTokenLifetime: Scalars['String']['input'];
  refreshTokenLifetime: Scalars['String']['input'];
  devCorsAllowedOrigins?: InputMaybe<Array<Scalars['String']['input']>>;
}

export interface LocaleConfigurationInput {
  timezone: Scalars['String']['input'];
}

export interface GeneralConfigurationInput {
  disableTransactionTracking: Scalars['Boolean']['input'];
  disableWealthTracking: Scalars['Boolean']['input'];
  hideOwners: Scalars['Boolean']['input'];
}

/** Replaces every experimental switch; send the current value for the ones left unchanged. */
export interface ExperimentalConfigurationInput {
  taxes: Scalars['Boolean']['input'];
  creditCardsExtended: Scalars['Boolean']['input'];
  coinbase: Scalars['Boolean']['input'];
  openaiCompatible: Scalars['Boolean']['input'];
}

export interface UpdateConfigurationInput {
  locale?: InputMaybe<LocaleConfigurationInput>;
  general?: InputMaybe<GeneralConfigurationInput>;
  experimental?: InputMaybe<ExperimentalConfigurationInput>;
  authorization?: InputMaybe<AuthorizationConfigurationInput>;
  llmCategorization?: InputMaybe<LlmCategorizationConfigurationInput>;
  googleAuthn?: InputMaybe<GoogleAuthnConfigurationInput>;
  passKeyAuthn?: InputMaybe<PassKeyAuthnConfigurationInput>;
  emailCodeAuthn?: InputMaybe<EmailCodeAuthnConfigurationInput>;
  mcp?: InputMaybe<McpConfigurationInput>;
  security?: InputMaybe<SecurityConfigurationInput>;
  setupComplete?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface UpdateConfigurationPayload {
  __typename?: 'UpdateConfigurationPayload';
  configuration: Configuration;
}

export interface Node {
  id: Scalars['ID']['output'];
}

export type Granularity =
  | 'DAILY'
  | 'WEEKLY'
  | 'MONTHLY'
  | 'QUARTERLY'
  | 'YEARLY';

export interface PageInfo {
  __typename?: 'PageInfo';
  hasNextPage: Scalars['Boolean']['output'];
  hasPreviousPage: Scalars['Boolean']['output'];
  startCursor?: Maybe<Scalars['String']['output']>;
  endCursor?: Maybe<Scalars['String']['output']>;
}

export interface DateTimeRange {
  /** Inclusive lower bound as an ISO 8601 timestamp. */
  from?: InputMaybe<Scalars['DateTime']['input']>;
  /** Exclusive upper bound as an ISO 8601 timestamp. */
  to?: InputMaybe<Scalars['DateTime']['input']>;
}

export interface Query {
  __typename?: 'Query';
  /** All linked accounts. */
  accounts: AccountList;
  /** Single account by ID, with latest snapshot and manual liabilities. */
  account: Account;
  /** All household owners. Use for dropdowns when assigning items and accounts. */
  owners: OwnerList;
  /** All Plaid items (institutions), including soft-deleted if specified. */
  plaidItems: PlaidItemList;
  /** All data provider connections, including inactive if specified. */
  connections: ConnectionList;
  /** All EVM chains supported by the wallet balance provider. */
  evmChains: EVMChainList;
  /** All SimpleFIN access tokens. */
  simpleFinAccessTokens: SimpleFinAccessTokenList;
  /** All authorized users. Admin only. */
  users: UserList;
  /** All Plaid API credentials for settings management. Secrets are never returned. */
  plaidCredentials: PlaidCredentialList;
  /** Resolved server configuration. Admin only. */
  configuration: Configuration;
  /** General feature visibility configuration. Readable by any authenticated user. */
  generalConfiguration: GeneralConfiguration;
  /** The instance timezone (IANA). Readable by any authenticated user. */
  instanceTimezone: Scalars['String']['output'];
  /** Experimental feature switches. Readable by any authenticated user. */
  experimentalConfiguration: ExperimentalConfiguration;
  /** Model names reported by the Ollama-compatible server at `url` (GET /api/tags). Admin only. */
  ollamaModels: Array<Scalars['String']['output']>;
  /**
   * Model names reported by the backend at `url`: Ollama GET /api/tags, OpenAI-compatible GET {url}/models.
   * Send the obfuscated `apiKey` to use the stored key; it is sent only when `url` has the same origin (scheme, host
   * and port) as the stored OpenAI-compatible URL, and the query is refused otherwise. Admin only.
   */
  llmModels: Array<Scalars['String']['output']>;
  /** Background LLM categorization health. Admin only. */
  llmCategorizationStatus: LlmCategorizationStatus;
  node?: Maybe<Node>;
  nodes?: Maybe<Array<Maybe<Node>>>;
  /** Aggregate budget totals for months with budget history. */
  budgetReportHistory: BudgetReportHistory;
  /** Budget report for a month, grouped by category group with actual-vs-budgeted lines. */
  budgetReport: BudgetReport;
  /** Card statistics per owner (5/24, recent openings, total limit, upcoming fees). */
  creditCardStats: CreditCardStatsList;
  /** Portfolio allocation analysis across multiple views. */
  analysis: AnalysisReport;
  /** Tax profiles per owner and year, newest year first. */
  taxProfiles: TaxProfileList;
  /**
   * Inputs and computed estimate for one owner and year; combined with the
   * partner's sources when the owner files MARRIED_FILING_JOINTLY with a partner
   * (see TaxEstimate). Null when the owner has no profile for that year.
   */
  taxEstimate?: Maybe<TaxEstimate>;
  /** Rate constants and bracket tables. Errors when no table exists for the year, filing status and state. */
  taxRates: TaxRates;
  /** Paginated transaction list with filtering and sorting. */
  transactions: TransactionConnection;
  /** Single transaction by ID. */
  transaction?: Maybe<Transaction>;
  /** Aggregate statistics for a filtered set of transactions. */
  transactionsSummary: TransactionsSummary;
  /** Number of transactions awaiting background LLM categorization. */
  transactionsStagedForCategorization: TransactionsStagedForCategorization;
  /** Detected recurring charges grouped by merchant. */
  recurringCharges: RecurringChargeList;
  /** All categories. */
  categories: CategoryList;
  /** Categories organized by group (for filter UI / sidebar). */
  categoryGroups: CategoryGroupList;
  /** All valid Plaid PFC2 detailed category codes. */
  plaidPFC2Codes: Array<Scalars['String']['output']>;
  tags: TagList;
  /** All rules, ordered by priority desc. */
  rules: RuleList;
  /** Posted transactions from the last 90 days that a rule with these conditions would match. Does not save anything. */
  ruleMatchPreview: RuleMatchPreview;
  /** Combined spending report grouped by category for a date range. */
  spendingByCategory: SpendingByCategoryReport;
  /**
   * Cash flow data: income and expense breakdowns by category per period,
   * with summary totals (income, expenses, savings, savings rate).
   * Excludes transfers but includes income.
   */
  cashFlow: CashFlowReport;
  /** Current household net worth snapshot with breakdowns. Closed accounts are excluded. */
  netWorth: NetWorthReport;
  /** Historical net worth and per-classifier allocation series. Closed accounts contribute only through their closure date. */
  historicalNetWorth: HistoricalNetWorthReport;
  /** Live price quote for a security ticker. */
  assetQuote: AssetQuote;
  /** Assets with optional connectivity-status and text-search filtering. */
  assets: AssetList;
  /** Pending balance snapshot reviews. */
  balanceSnapshotReviews: BalanceSnapshotReviewList;
  /** Read one balance snapshot by ID, or by account and optional local date. */
  accountSnapshot?: Maybe<AccountSnapshot>;
  /** Paginated account snapshots, newest first, one per local day. */
  accountSnapshots: AccountSnapshotConnection;
}


export interface QueryaccountArgs {
  id: Scalars['ID']['input'];
}


export interface QueryplaidItemsArgs {
  input?: InputMaybe<PlaidItemsInput>;
}


export interface QueryconnectionsArgs {
  input?: InputMaybe<ConnectionsInput>;
}


export interface QueryollamaModelsArgs {
  url: Scalars['String']['input'];
}


export interface QueryllmModelsArgs {
  provider: LlmProvider;
  url: Scalars['String']['input'];
  apiKey?: InputMaybe<Scalars['String']['input']>;
}


export interface QuerynodeArgs {
  id: Scalars['ID']['input'];
}


export interface QuerynodesArgs {
  ids: Array<Scalars['ID']['input']>;
}


export interface QuerybudgetReportHistoryArgs {
  input?: InputMaybe<BudgetReportHistoryInput>;
}


export interface QuerybudgetReportArgs {
  input: BudgetReportInput;
}


export interface QuerycreditCardStatsArgs {
  input?: InputMaybe<CreditCardStatsInput>;
}


export interface QueryanalysisArgs {
  input: AnalysisInput;
}


export interface QuerytaxProfilesArgs {
  input?: InputMaybe<TaxProfilesInput>;
}


export interface QuerytaxEstimateArgs {
  input: TaxEstimateInput;
}


export interface QuerytaxRatesArgs {
  input: TaxRatesInput;
}


export interface QuerytransactionsArgs {
  input?: InputMaybe<TransactionsInput>;
}


export interface QuerytransactionArgs {
  id: Scalars['ID']['input'];
}


export interface QuerytransactionsSummaryArgs {
  filter?: InputMaybe<TransactionsFilter>;
}


export interface QueryrulesArgs {
  input?: InputMaybe<RulesInput>;
}


export interface QueryruleMatchPreviewArgs {
  input: RuleMatchInput;
}


export interface QueryspendingByCategoryArgs {
  filter: SpendingFilter;
}


export interface QuerycashFlowArgs {
  filter: SpendingFilter;
}


export interface QuerynetWorthArgs {
  input: NetWorthInput;
}


export interface QueryhistoricalNetWorthArgs {
  input: HistoricalNetWorthInput;
}


export interface QueryassetQuoteArgs {
  ticker: Scalars['String']['input'];
}


export interface QueryassetsArgs {
  input?: InputMaybe<AssetsInput>;
}


export interface QueryaccountSnapshotArgs {
  input: AccountSnapshotInput;
}


export interface QueryaccountSnapshotsArgs {
  input: AccountSnapshotsInput;
}

export interface Mutation {
  __typename?: 'Mutation';
  createOwner: Owner;
  /** Delete a household owner by ID. Fails if accounts or items still reference it. */
  deleteOwner: Scalars['Boolean']['output'];
  createManualAccount: CreateManualAccountPayload;
  updateAccount: UpdateAccountPayload;
  removeManualAccount: RemoveManualAccountPayload;
  updateConnection: UpdateConnectionPayload;
  deleteConnection: DeleteConnectionPayload;
  /**
   * Link an EVM wallet address. Validates the address, creates the connection,
   * and triggers an initial balance sync in the background.
   */
  linkEVMWallet: LinkEVMWalletPayload;
  unlinkEVMWallet: Scalars['Boolean']['output'];
  /** Link a Coinbase account with a view-only CDP API key. */
  linkCoinbase: LinkCoinbasePayload;
  /** Replace the API key of a linked Coinbase account, keeping the account and its snapshot history. */
  updateCoinbaseKey: UpdateCoinbaseKeyPayload;
  /** Step 1 of Plaid Link: create a link_token for the frontend to initialize the Plaid Link UI. */
  createLinkToken: CreateLinkTokenPayload;
  /** Step 2 of Plaid Link: exchange the public_token returned by Plaid Link for an access_token. */
  exchangePublicToken: ExchangePublicTokenPayload;
  /** Create a link_token for Plaid Link update mode for an existing Item. */
  createUpdateLinkToken: CreateLinkTokenPayload;
  /** Called after the frontend receives Plaid Link update-mode onSuccess. Triggers an immediate sync. */
  completeLinkUpdate: CompleteLinkUpdatePayload;
  /** Claim a Setup Token, store the Access URL, create connections/accounts, trigger initial sync. */
  createSimpleFinAccessToken: CreateSimpleFinAccessTokenPayload;
  /** Delete a SimpleFIN Access Token and all its connections/accounts. */
  deleteSimpleFinAccessToken: Scalars['Boolean']['output'];
  /** Clear last_synced_at to force a full re-pull on the next background sync tick. */
  resetSimpleFinSync: SimpleFinAccessToken;
  /** Add a user. Admin only. Sends 24-hour invite link. */
  addUser: AddUserPayload;
  /** Generate a single-use, 15-minute sign-in + passkey-onboarding link for an existing user. */
  createInviteLink: CreateInviteLinkPayload;
  /** Remove a user and revoke all their tokens. Admin only. */
  removeUser: RemoveUserPayload;
  /** Update a user's role. Admin only. */
  updateUser: UpdateUserPayload;
  /** Store a Plaid API credential pair. Secrets are never returned. */
  createPlaidCredential: CreatePlaidCredentialPayload;
  /** Rotate a Plaid credential secret or environment. client_id is immutable. */
  updatePlaidCredential: UpdatePlaidCredentialPayload;
  /** Delete a Plaid credential. Fails while Plaid items still reference it. */
  deletePlaidCredential: DeletePlaidCredentialPayload;
  /** Update one or more runtime configuration sections. Omitted sections are left unchanged. */
  updateConfiguration: UpdateConfigurationPayload;
  setBudget: SetBudgetPayload;
  deleteBudget: DeleteBudgetPayload;
  /** Copy all category budgets from one month to another, skipping existing rows. */
  copyBudgets: CopyBudgetsPayload;
  setTaxProfile: SetTaxProfilePayload;
  /** Errors when the owner has no profile for the year. */
  setTaxDeductionMethod: SetTaxDeductionMethodPayload;
  deleteTaxProfile: DeleteTaxProfilePayload;
  createTaxPayStub: CreateTaxPayStubPayload;
  updateTaxPayStub: UpdateTaxPayStubPayload;
  deleteTaxPayStub: DeleteTaxPayStubPayload;
  createTaxDividend: CreateTaxDividendPayload;
  updateTaxDividend: UpdateTaxDividendPayload;
  deleteTaxDividend: DeleteTaxDividendPayload;
  createTaxItem: CreateTaxItemPayload;
  updateTaxItem: UpdateTaxItemPayload;
  deleteTaxItem: DeleteTaxItemPayload;
  createTaxDeduction: CreateTaxDeductionPayload;
  updateTaxDeduction: UpdateTaxDeductionPayload;
  deleteTaxDeduction: DeleteTaxDeductionPayload;
  createCategoryGroup: CreateCategoryGroupPayload;
  updateCategoryGroup: UpdateCategoryGroupPayload;
  deleteCategoryGroup: DeleteCategoryGroupPayload;
  createCategory: CreateCategoryPayload;
  updateCategory: UpdateCategoryPayload;
  deleteCategory: DeleteCategoryPayload;
  reorderCategories: ReorderCategoriesPayload;
  createTag: CreateTagPayload;
  updateTag: UpdateTagPayload;
  deleteTag: DeleteTagPayload;
  /**
   * Create an auto-categorization rule.
   * If applyRetroactively is true, all existing matching transactions are updated.
   */
  createRule: CreateRulePayload;
  updateRule: UpdateRulePayload;
  deleteRule: DeleteRulePayload;
  createTransaction: CreateTransactionPayload;
  /** Edit transaction metadata (notes, recurring flag, etc.). */
  updateTransaction: UpdateTransactionPayload;
  deleteTransaction: DeleteTransactionPayload;
  /** Split a transaction into parts, or replace the parts of an existing split. */
  splitTransaction: SplitTransactionPayload;
  /** Remove every part of a split and restore the original, unreviewed. */
  unsplitTransaction: UpdateTransactionPayload;
  /** Batch-update transaction metadata for selected transactions. */
  bulkUpdateTransactions: BulkUpdateTransactionsPayload;
  /** Permanently delete transactions. Exactly one of transactionIds or filter is required. */
  bulkDeleteTransactions: BulkDeleteTransactionsPayload;
  /**
   * Stage every unreviewed transaction for LLM categorization and wake the
   * background worker. Fails if LLM categorization is not enabled.
   */
  reprocessUncategorizedTransactions: ReprocessUncategorizedTransactionsPayload;
  /** Create a user-managed asset catalog row. */
  createAsset: CreateAssetPayload;
  /** Edit an asset's shared fields and type-specific details. */
  updateAsset: UpdateAssetPayload;
  mergeAsset: MergeAssetPayload;
  linkRealEstate: LinkRealEstatePayload;
  updateRealEstate: UpdateRealEstatePayload;
  unlinkRealEstate: Scalars['Boolean']['output'];
  resolveBalanceReview: ResolveBalanceReviewPayload;
  /** Overwrite a snapshot's balance and holdings in place. */
  changeAccountSnapshot: ChangeAccountSnapshotPayload;
}


export interface MutationcreateOwnerArgs {
  input: CreateOwnerInput;
}


export interface MutationdeleteOwnerArgs {
  id: Scalars['ID']['input'];
}


export interface MutationcreateManualAccountArgs {
  input: CreateManualAccountInput;
}


export interface MutationupdateAccountArgs {
  input: UpdateAccountInput;
}


export interface MutationremoveManualAccountArgs {
  input: RemoveManualAccountInput;
}


export interface MutationupdateConnectionArgs {
  input: UpdateConnectionInput;
}


export interface MutationdeleteConnectionArgs {
  input: DeleteConnectionInput;
}


export interface MutationlinkEVMWalletArgs {
  input: LinkEVMWalletInput;
}


export interface MutationunlinkEVMWalletArgs {
  id: Scalars['ID']['input'];
}


export interface MutationlinkCoinbaseArgs {
  input: LinkCoinbaseInput;
}


export interface MutationupdateCoinbaseKeyArgs {
  input: UpdateCoinbaseKeyInput;
}


export interface MutationcreateLinkTokenArgs {
  input: CreateLinkTokenInput;
}


export interface MutationexchangePublicTokenArgs {
  input: ExchangePublicTokenInput;
}


export interface MutationcreateUpdateLinkTokenArgs {
  itemId: Scalars['ID']['input'];
}


export interface MutationcompleteLinkUpdateArgs {
  itemId: Scalars['ID']['input'];
}


export interface MutationcreateSimpleFinAccessTokenArgs {
  input: CreateSimpleFinAccessTokenInput;
}


export interface MutationdeleteSimpleFinAccessTokenArgs {
  id: Scalars['ID']['input'];
}


export interface MutationresetSimpleFinSyncArgs {
  id: Scalars['ID']['input'];
}


export interface MutationaddUserArgs {
  input: AddUserInput;
}


export interface MutationcreateInviteLinkArgs {
  input: CreateInviteLinkInput;
}


export interface MutationremoveUserArgs {
  input: RemoveUserInput;
}


export interface MutationupdateUserArgs {
  input: UpdateUserInput;
}


export interface MutationcreatePlaidCredentialArgs {
  input: CreatePlaidCredentialInput;
}


export interface MutationupdatePlaidCredentialArgs {
  input: UpdatePlaidCredentialInput;
}


export interface MutationdeletePlaidCredentialArgs {
  input: DeletePlaidCredentialInput;
}


export interface MutationupdateConfigurationArgs {
  input: UpdateConfigurationInput;
}


export interface MutationsetBudgetArgs {
  input: SetBudgetInput;
}


export interface MutationdeleteBudgetArgs {
  input: DeleteBudgetInput;
}


export interface MutationcopyBudgetsArgs {
  input: CopyBudgetsInput;
}


export interface MutationsetTaxProfileArgs {
  input: SetTaxProfileInput;
}


export interface MutationsetTaxDeductionMethodArgs {
  input: SetTaxDeductionMethodInput;
}


export interface MutationdeleteTaxProfileArgs {
  input: DeleteTaxProfileInput;
}


export interface MutationcreateTaxPayStubArgs {
  input: CreateTaxPayStubInput;
}


export interface MutationupdateTaxPayStubArgs {
  input: UpdateTaxPayStubInput;
}


export interface MutationdeleteTaxPayStubArgs {
  input: DeleteTaxPayStubInput;
}


export interface MutationcreateTaxDividendArgs {
  input: CreateTaxDividendInput;
}


export interface MutationupdateTaxDividendArgs {
  input: UpdateTaxDividendInput;
}


export interface MutationdeleteTaxDividendArgs {
  input: DeleteTaxDividendInput;
}


export interface MutationcreateTaxItemArgs {
  input: CreateTaxItemInput;
}


export interface MutationupdateTaxItemArgs {
  input: UpdateTaxItemInput;
}


export interface MutationdeleteTaxItemArgs {
  input: DeleteTaxItemInput;
}


export interface MutationcreateTaxDeductionArgs {
  input: CreateTaxDeductionInput;
}


export interface MutationupdateTaxDeductionArgs {
  input: UpdateTaxDeductionInput;
}


export interface MutationdeleteTaxDeductionArgs {
  input: DeleteTaxDeductionInput;
}


export interface MutationcreateCategoryGroupArgs {
  input: CreateCategoryGroupInput;
}


export interface MutationupdateCategoryGroupArgs {
  input: UpdateCategoryGroupInput;
}


export interface MutationdeleteCategoryGroupArgs {
  id: Scalars['ID']['input'];
}


export interface MutationcreateCategoryArgs {
  input: CreateCategoryInput;
}


export interface MutationupdateCategoryArgs {
  input: UpdateCategoryInput;
}


export interface MutationdeleteCategoryArgs {
  id: Scalars['ID']['input'];
}


export interface MutationreorderCategoriesArgs {
  input: ReorderCategoriesInput;
}


export interface MutationcreateTagArgs {
  input: CreateTagInput;
}


export interface MutationupdateTagArgs {
  input: UpdateTagInput;
}


export interface MutationdeleteTagArgs {
  id: Scalars['ID']['input'];
}


export interface MutationcreateRuleArgs {
  input: CreateRuleInput;
}


export interface MutationupdateRuleArgs {
  input: UpdateRuleInput;
}


export interface MutationdeleteRuleArgs {
  id: Scalars['ID']['input'];
}


export interface MutationcreateTransactionArgs {
  input: CreateTransactionInput;
}


export interface MutationupdateTransactionArgs {
  input: UpdateTransactionInput;
}


export interface MutationdeleteTransactionArgs {
  id: Scalars['ID']['input'];
}


export interface MutationsplitTransactionArgs {
  input: SplitTransactionInput;
}


export interface MutationunsplitTransactionArgs {
  id: Scalars['ID']['input'];
}


export interface MutationbulkUpdateTransactionsArgs {
  input: BulkUpdateTransactionsInput;
}


export interface MutationbulkDeleteTransactionsArgs {
  input: BulkDeleteTransactionsInput;
}


export interface MutationcreateAssetArgs {
  input: CreateAssetInput;
}


export interface MutationupdateAssetArgs {
  input: UpdateAssetInput;
}


export interface MutationmergeAssetArgs {
  input: MergeAssetInput;
}


export interface MutationlinkRealEstateArgs {
  input: LinkRealEstateInput;
}


export interface MutationupdateRealEstateArgs {
  input: UpdateRealEstateInput;
}


export interface MutationunlinkRealEstateArgs {
  id: Scalars['ID']['input'];
}


export interface MutationresolveBalanceReviewArgs {
  input: ResolveBalanceReviewInput;
}


export interface MutationchangeAccountSnapshotArgs {
  input: ChangeAccountSnapshotInput;
}

/** A single per-category budget target for a given month. */
export interface Budget extends Node {
  __typename?: 'Budget';
  id: Scalars['ID']['output'];
  month: Scalars['String']['output'];
  category: Category;
  amount: Scalars['Money']['output'];
}

/** A budget line for one category — budgeted vs actual for the month. */
export interface BudgetLine {
  __typename?: 'BudgetLine';
  /** The budget row ID; null when only actuals exist (no budget target set). */
  id?: Maybe<Scalars['ID']['output']>;
  category: Category;
  budgeted: Scalars['Money']['output'];
  actual: Scalars['Money']['output'];
  remaining: Scalars['Money']['output'];
}

/** A budget section grouped by category group. */
export interface BudgetSection {
  __typename?: 'BudgetSection';
  label: Scalars['String']['output'];
  group: CategoryGroup;
  budgeted: Scalars['Money']['output'];
  actual: Scalars['Money']['output'];
  remaining: Scalars['Money']['output'];
  lines: Array<BudgetLine>;
}

/** Budget report for a single month with section-level rollups. */
export interface BudgetReport {
  __typename?: 'BudgetReport';
  month: Scalars['String']['output'];
  expensesBudgeted: Scalars['Money']['output'];
  expensesActual: Scalars['Money']['output'];
  incomeBudgeted: Scalars['Money']['output'];
  incomeActual: Scalars['Money']['output'];
  remainingBudgeted: Scalars['Money']['output'];
  remainingActual: Scalars['Money']['output'];
  sections: Array<BudgetSection>;
}

/** Budget report history, ordered by month descending. */
export interface BudgetReportHistory {
  __typename?: 'BudgetReportHistory';
  items: Array<BudgetReport>;
}

export interface BudgetReportInput {
  /** Month in YYYY-MM format. */
  month: Scalars['String']['input'];
}

export interface BudgetReportHistoryInput {
  /** Start month in YYYY-MM format, inclusive. */
  startMonth?: InputMaybe<Scalars['String']['input']>;
  /** End month in YYYY-MM format, exclusive. */
  endMonth?: InputMaybe<Scalars['String']['input']>;
}

export interface SetBudgetInput {
  month: Scalars['String']['input'];
  categoryId: Scalars['ID']['input'];
  amount: Scalars['Money']['input'];
}

export interface SetBudgetPayload {
  __typename?: 'SetBudgetPayload';
  budget: Budget;
}

export interface DeleteBudgetInput {
  id: Scalars['ID']['input'];
}

export interface DeleteBudgetPayload {
  __typename?: 'DeleteBudgetPayload';
  success: Scalars['Boolean']['output'];
}

export interface CopyBudgetsInput {
  fromMonth: Scalars['String']['input'];
  toMonth: Scalars['String']['input'];
}

export interface CopyBudgetsPayload {
  __typename?: 'CopyBudgetsPayload';
  copiedCount: Scalars['Int']['output'];
}

/** Open credit cards grouped by the linked connection's institution name. */
export interface InstitutionCardCount {
  __typename?: 'InstitutionCardCount';
  /** Null for manual accounts with no connection. */
  institutionName?: Maybe<Scalars['String']['output']>;
  count: Scalars['Int']['output'];
}

/** Per-owner card statistics. */
export interface CreditCardStats {
  __typename?: 'CreditCardStats';
  owner: Owner;
  openCards: Scalars['Int']['output'];
  /** Open cards per institution, largest count first. */
  perInstitution: Array<InstitutionCardCount>;
  /** Sum of creditLimit over open cards. */
  totalCreditLimit: Scalars['Money']['output'];
  /** Open cards with an annualFeeDate within the next 60 days, soonest first. */
  upcomingAnnualFees: Array<Account>;
}

export interface CreditCardStatsList {
  __typename?: 'CreditCardStatsList';
  items: Array<CreditCardStats>;
}

export interface CreditCardStatsInput {
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
}

export type AnalysisView =
  | 'COMPOSITION'
  | 'MORNINGSTAR_CATEGORY'
  | 'MORNINGSTAR_GROUP'
  | 'SECTORS';

export interface AnalysisInput {
  view: AnalysisView;
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  accountSubtypes?: InputMaybe<Array<Scalars['String']['input']>>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  includeUnclassified?: InputMaybe<Scalars['Boolean']['input']>;
}

/** One segment of an analysis breakdown, e.g. 'US Equity' or 'Technology'. */
export interface AnalysisSlice {
  __typename?: 'AnalysisSlice';
  /** Human-readable label for this segment. */
  label: Scalars['String']['output'];
  /** Total USD value attributed to this segment. */
  valueUSD: Scalars['Money']['output'];
  /** Percentage of the total analyzed portfolio (0-100). */
  percent: Scalars['Float']['output'];
  /** Individual holdings that contribute to this segment. */
  holdings: Array<AnalysisHolding>;
}

/** A single holding's contribution to an analysis slice. */
export interface AnalysisHolding {
  __typename?: 'AnalysisHolding';
  asset: Asset;
  /** USD value this holding contributes to the parent slice. */
  valueUSD: Scalars['Money']['output'];
  /** Percentage of the parent slice's total value (0-100). */
  percent: Scalars['Float']['output'];
}

/** Result of the analysis query: a full breakdown for a single view. */
export interface AnalysisReport {
  __typename?: 'AnalysisReport';
  view: AnalysisView;
  /** Total USD value of all analyzed PUBLIC holdings before slicing. */
  totalValueUSD: Scalars['Money']['output'];
  /** Breakdown segments, sorted descending by valueUSD. */
  slices: Array<AnalysisSlice>;
}

export type FilingStatus =
  | 'SINGLE'
  | 'MARRIED_FILING_JOINTLY'
  | 'MARRIED_FILING_SEPARATELY'
  | 'HEAD_OF_HOUSEHOLD';

/** Manual line-item buckets. Gains are entered net; negative = loss. */
export type TaxItemGroup =
  | 'INTEREST'
  | 'OTHER_WAGES'
  | 'SHORT_TERM_CAPITAL_GAIN'
  | 'LONG_TERM_CAPITAL_GAIN'
  | 'FEDERAL_ESTIMATED_PAYMENT'
  | 'STATE_ESTIMATED_PAYMENT';

export type DeductionMethod =
  | 'STANDARD'
  | 'ITEMIZED';

export type TaxDeductionGroup =
  | 'STATE_LOCAL_TAX'
  | 'MORTGAGE_INTEREST'
  | 'CHARITABLE_GIFT'
  | 'MEDICAL_EXPENSE'
  | 'OTHER';

/** One owner's filing choices for one tax year. Required before any estimate. */
export interface TaxProfile extends Node {
  __typename?: 'TaxProfile';
  id: Scalars['ID']['output'];
  owner: Owner;
  year: Scalars['Int']['output'];
  filingStatus: FilingStatus;
  /** Two-letter USPS state code, e.g. "CA". */
  residentState: Scalars['String']['output'];
  /**
   * The owner this profile files with. Set only when filingStatus is
   * MARRIED_FILING_JOINTLY or MARRIED_FILING_SEPARATELY, and optional even then.
   * The partner's profile for the same year always mirrors it: same
   * filingStatus and residentState, with its partner pointing back at this
   * profile's owner. A mirror created or re-pointed by setTaxProfile also takes
   * the deductionMethod of the profile being set; a profile created by the call
   * takes an existing partner's method instead. Deleting the partner's profile
   * (deleteTaxProfile) or the partner owner (deleteOwner) un-pairs this profile:
   * partner is cleared and filingStatus is reset to SINGLE; residentState and
   * deductionMethod are kept.
   */
  partner?: Maybe<Owner>;
  /**
   * Which federal deduction the estimate uses. STANDARD on a new profile, unless
   * setTaxProfile creates it with an existing partner, whose method it takes;
   * changed by setTaxDeductionMethod, or by setTaxProfile when it makes this
   * profile the mirror of one with another method. Paired profiles always hold
   * the same method.
   */
  deductionMethod: DeductionMethod;
  updatedAt: Scalars['DateTime']['output'];
}

export interface TaxProfileList {
  __typename?: 'TaxProfileList';
  items: Array<TaxProfile>;
}

/**
 * Year-to-date W-2 box values for one employer. Values the caller omits on
 * creation are derived from Medicare wages at the year's rates (see
 * CreateTaxPayStubInput) and stored, so every field here is concrete.
 */
export interface TaxPayStub extends Node {
  __typename?: 'TaxPayStub';
  id: Scalars['ID']['output'];
  /** The owner whose profile the pay stub was entered under. */
  owner: Owner;
  employer: Scalars['String']['output'];
  /** Box 5. */
  medicareWages: Scalars['Money']['output'];
  /**
   * Box 1 / Box 16: medicareWages less k401Deferrals (capped at the year's
   * elective deferral limit when a rate table exists) and otherPreTax.
   */
  taxableWages: Scalars['Money']['output'];
  /** Box 12D as entered; capped at the year's elective deferral limit when computing. */
  k401Deferrals: Scalars['Money']['output'];
  /** Section 125 / HSA pre-tax deductions. */
  otherPreTax: Scalars['Money']['output'];
  /**
   * Payroll HSA contributions already excluded from medicareWages. California
   * does not recognize HSAs, so they are added back to state AGI when the
   * resident state is CA.
   */
  hsaContributions: Scalars['Money']['output'];
  /** Box 3. */
  socialSecurityWages: Scalars['Money']['output'];
  /** Box 2. */
  federalWithheld: Scalars['Money']['output'];
  /** Box 4. */
  socialSecurityWithheld: Scalars['Money']['output'];
  /** Box 6. */
  medicareWithheld: Scalars['Money']['output'];
  /** Box 17. */
  stateWithheld: Scalars['Money']['output'];
  sdiWithheld: Scalars['Money']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

/** Dividends from one fund at one institution for the year (1099-DIV). */
export interface TaxDividend extends Node {
  __typename?: 'TaxDividend';
  id: Scalars['ID']['output'];
  /** The owner whose profile the dividend was entered under. */
  owner: Owner;
  fund: Scalars['String']['output'];
  institution?: Maybe<Scalars['String']['output']>;
  /** Box 1a. */
  gross: Scalars['Money']['output'];
  /** Box 1b; taxed at preferential rates federally, ordinary for the state. */
  qualified: Scalars['Money']['output'];
  /** gross less qualified. */
  nonQualified: Scalars['Money']['output'];
  /** Portion attributable to US government obligations; exempt from state income tax. */
  usGovernment: Scalars['Money']['output'];
  /** Box 7; credited against federal income tax (see FederalTaxComputation.foreignTaxCredit). */
  foreignTaxPaid: Scalars['Money']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

export interface TaxItem extends Node {
  __typename?: 'TaxItem';
  id: Scalars['ID']['output'];
  /** The owner whose profile the item was entered under. */
  owner: Owner;
  group: TaxItemGroup;
  name: Scalars['String']['output'];
  amount: Scalars['Money']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

/**
 * A manual itemized-deduction (Schedule A) line: an amount paid, never negative.
 * STATE_LOCAL_TAX lines hold state and local income, property and other taxes
 * paid beyond what pay stubs and state estimated payments already supply.
 */
export interface TaxDeduction extends Node {
  __typename?: 'TaxDeduction';
  id: Scalars['ID']['output'];
  /** The owner whose profile the line was entered under. */
  owner: Owner;
  group: TaxDeductionGroup;
  name: Scalars['String']['output'];
  amount: Scalars['Money']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

export interface TaxBracket {
  __typename?: 'TaxBracket';
  from: Scalars['Money']['output'];
  /** Null for the top bracket. */
  to?: Maybe<Scalars['Money']['output']>;
  rate: Scalars['Float']['output'];
  /** Tax accumulated through the brackets below this one. */
  cumulativeTax: Scalars['Money']['output'];
}

export interface FederalTaxRates {
  __typename?: 'FederalTaxRates';
  standardDeduction: Scalars['Money']['output'];
  socialSecurityWageBase: Scalars['Money']['output'];
  socialSecurityRate: Scalars['Float']['output'];
  medicareRate: Scalars['Float']['output'];
  additionalMedicareThreshold: Scalars['Money']['output'];
  additionalMedicareRate: Scalars['Float']['output'];
  netInvestmentIncomeThreshold: Scalars['Money']['output'];
  netInvestmentIncomeRate: Scalars['Float']['output'];
  capitalLossDeductionCap: Scalars['Money']['output'];
  k401DeferralLimit: Scalars['Money']['output'];
  /** Foreign tax at or under this amount, all from 1099 passive income, is credited in full without the Form 1116 limit. */
  foreignTaxCreditDeMinimis: Scalars['Money']['output'];
  incomeBrackets: Array<TaxBracket>;
  /** Qualified dividend / long-term capital gain brackets, stacked on ordinary income. */
  preferentialBrackets: Array<TaxBracket>;
  /** Most state and local tax that can be deducted, before the phase-down. */
  saltDeductionCap: Scalars['Money']['output'];
  /** AGI above which the cap shrinks. */
  saltPhaseDownThreshold: Scalars['Money']['output'];
  /** Cap lost per dollar of AGI over the threshold: the effective rate for the filing status, half the statutory 30% for married filing separately. */
  saltPhaseDownRate: Scalars['Float']['output'];
  /** The cap never shrinks below this. */
  saltDeductionFloor: Scalars['Money']['output'];
  /** Charitable gifts count only above this fraction of AGI. */
  charitableFloorRate: Scalars['Float']['output'];
  /** Medical expenses count only above this fraction of AGI. */
  medicalFloorRate: Scalars['Float']['output'];
}

export interface StateTaxRates {
  __typename?: 'StateTaxRates';
  /** Two-letter USPS state code. */
  state: Scalars['String']['output'];
  standardDeduction: Scalars['Money']['output'];
  /** State disability insurance rate on wages; 0 where the state has none. */
  sdiRate: Scalars['Float']['output'];
  /** Nonrefundable personal exemption credit before any phase-out; 0 where the state has none. */
  personalExemptionCredit: Scalars['Money']['output'];
  /** Federal AGI above which the exemption credit phases out. */
  exemptionPhaseOutThreshold: Scalars['Money']['output'];
  /** Width of each phase-out step of federal AGI over the threshold. */
  exemptionPhaseOutStep: Scalars['Money']['output'];
  /** Credit lost per step, or fraction of a step, over the threshold. */
  exemptionPhaseOutReduction: Scalars['Money']['output'];
  /** Empty for states without an income tax; marginal rate and income tax are then 0. */
  incomeBrackets: Array<TaxBracket>;
  /** Caveat shown under the bracket table, e.g. a surcharge folded into the top row. */
  note?: Maybe<Scalars['String']['output']>;
}

/** Constants for one year, filing status and state. Maintained by hand in the server. */
export interface TaxRates {
  __typename?: 'TaxRates';
  year: Scalars['Int']['output'];
  filingStatus: FilingStatus;
  federal: FederalTaxRates;
  state: StateTaxRates;
}

/**
 * Income reconciliation. Wages, dividends and items are summed across all of the
 * estimate's sources: both owners' on a joint estimate (see TaxEstimate).
 */
export interface TaxIncomeComputation {
  __typename?: 'TaxIncomeComputation';
  medicareWages: Scalars['Money']['output'];
  /** Sum of per-stub k401Deferrals, each capped at the elective deferral limit. */
  k401Deferrals: Scalars['Money']['output'];
  otherPreTax: Scalars['Money']['output'];
  /** Sum of per-stub hsaContributions; added back to stateAgi when the state is CA. */
  hsaContributions: Scalars['Money']['output'];
  otherWages: Scalars['Money']['output'];
  /** Box 1 / Box 16: Medicare wages less pre-tax deductions, plus other wages. */
  taxableWages: Scalars['Money']['output'];
  interest: Scalars['Money']['output'];
  grossDividends: Scalars['Money']['output'];
  qualifiedDividends: Scalars['Money']['output'];
  nonQualifiedDividends: Scalars['Money']['output'];
  usGovernmentDividends: Scalars['Money']['output'];
  foreignTaxPaid: Scalars['Money']['output'];
  /** Approximation of foreign-source income: the gross dividends of every fund that reported foreign tax paid. */
  foreignSourceDividends: Scalars['Money']['output'];
  shortTermCapitalGain: Scalars['Money']['output'];
  longTermCapitalGain: Scalars['Money']['output'];
  netCapitalGain: Scalars['Money']['output'];
  /** Short-term gain remaining after a long-term loss offsets it; taxed as ordinary income. */
  ordinaryShortTermGain: Scalars['Money']['output'];
  /** Long-term gain remaining after a short-term loss offsets it; taxed at preferential rates. */
  preferentialLongTermGain: Scalars['Money']['output'];
  /** Negative or zero; net loss capped at the year's deduction cap. */
  capitalLossDeduction: Scalars['Money']['output'];
  federalAgi: Scalars['Money']['output'];
  /** Federal AGI less US government obligation dividends, plus HSA contributions when the state is CA. */
  stateAgi: Scalars['Money']['output'];
  /** federalAgi less W-2 taxable wages (taxableWages − otherWages). */
  netInvestmentIncome: Scalars['Money']['output'];
  /** Qualified dividends plus preferential long-term gain. */
  preferentialIncome: Scalars['Money']['output'];
  /** Denominator for the total-tax percentage: Medicare wages + interest + gross dividends + positive net gain. */
  grossIncome: Scalars['Money']['output'];
}

export interface ItemizedDeductionCategory {
  __typename?: 'ItemizedDeductionCategory';
  group: TaxDeductionGroup;
  /** Lines in the group, plus the three derived amounts for STATE_LOCAL_TAX. */
  entered: Scalars['Money']['output'];
  /** Zero or negative: what the cap or floor takes away. */
  limitAdjustment: Scalars['Money']['output'];
  /** entered + limitAdjustment. */
  allowed: Scalars['Money']['output'];
}

/**
 * Schedule A as the server reads it. Computed whichever method is selected, so
 * a client can compare total with the standard deduction.
 */
export interface ItemizedDeductionComputation {
  __typename?: 'ItemizedDeductionComputation';
  /** State income tax withheld on pay stubs, counted as state and local tax. */
  stateWithheld: Scalars['Money']['output'];
  /** State disability insurance withheld on pay stubs, counted as state and local tax. */
  stateDisabilityInsurance: Scalars['Money']['output'];
  /** Sum of STATE_ESTIMATED_PAYMENT items, floored at 0, counted as state and local tax. */
  stateEstimatedPayments: Scalars['Money']['output'];
  /** Always all five groups, in the order STATE_LOCAL_TAX, MORTGAGE_INTEREST, CHARITABLE_GIFT, MEDICAL_EXPENSE, OTHER. */
  categories: Array<ItemizedDeductionCategory>;
  /** saltDeductionCap after the phase-down for this AGI. */
  saltCap: Scalars['Money']['output'];
  /** Sum of the categories' allowed amounts. */
  total: Scalars['Money']['output'];
}

export interface FederalTaxComputation {
  __typename?: 'FederalTaxComputation';
  agi: Scalars['Money']['output'];
  standardDeduction: Scalars['Money']['output'];
  /** The profile's method, or both owners' shared method on a joint estimate. */
  deductionMethod: DeductionMethod;
  /** What was subtracted from agi: standardDeduction, or itemized.total when deductionMethod is ITEMIZED. */
  deduction: Scalars['Money']['output'];
  itemized: ItemizedDeductionComputation;
  taxableIncome: Scalars['Money']['output'];
  ordinaryTaxableIncome: Scalars['Money']['output'];
  preferentialTaxableIncome: Scalars['Money']['output'];
  ordinaryIncomeTax: Scalars['Money']['output'];
  preferentialTax: Scalars['Money']['output'];
  /**
   * Nonrefundable credit against ordinary + preferential tax: all of
   * foreignTaxPaid when at or under the de minimis amount, otherwise capped at
   * the Form 1116 limit approximated as regular tax × foreignSourceDividends ÷
   * taxableIncome. Never offsets NIIT.
   */
  foreignTaxCredit: Scalars['Money']['output'];
  /** The limit foreignTaxCredit was capped at; equals foreignTaxPaid under the de minimis amount. */
  foreignTaxCreditLimit: Scalars['Money']['output'];
  netInvestmentIncomeTax: Scalars['Money']['output'];
  /** ordinaryIncomeTax + preferentialTax − foreignTaxCredit + netInvestmentIncomeTax. */
  totalIncomeTax: Scalars['Money']['output'];
  /** Rate of the ordinary bracket containing the last ordinary dollar; 0 when ordinaryTaxableIncome is 0. */
  marginalRate: Scalars['Float']['output'];
  /** Rate of the preferential bracket containing the last stacked dollar; 0 when preferentialTaxableIncome is 0. */
  preferentialMarginalRate: Scalars['Float']['output'];
  /** totalIncomeTax / agi; 0 when agi is 0. */
  effectiveRate: Scalars['Float']['output'];
  withheld: Scalars['Money']['output'];
  estimatedPayments: Scalars['Money']['output'];
  /** Positive = owed, negative = refund. */
  owed: Scalars['Money']['output'];
  /** 90% of totalIncomeTax. */
  safeHarborLiability: Scalars['Money']['output'];
  /** Zero when withholding plus estimated payments meet the safe harbor. */
  safeHarborShortfall: Scalars['Money']['output'];
}

export interface PayrollTaxComputation {
  __typename?: 'PayrollTaxComputation';
  medicareWages: Scalars['Money']['output'];
  medicareTax: Scalars['Money']['output'];
  additionalMedicareTax: Scalars['Money']['output'];
  /**
   * 6.2% of each pay stub's Social Security wages, summed per owner and capped
   * per owner at 6.2% of the wage base.
   */
  socialSecurityTax: Scalars['Money']['output'];
  totalLiability: Scalars['Money']['output'];
  /**
   * Each pay stub counts at most 6.2% of its own Social Security wages up to the
   * wage base; an employer refunds its own over-withholding.
   */
  socialSecurityWithheld: Scalars['Money']['output'];
  medicareWithheld: Scalars['Money']['output'];
  totalWithheld: Scalars['Money']['output'];
  /** Negative = excess withheld across employers (refundable credit). */
  owed: Scalars['Money']['output'];
}

export interface StateTaxComputation {
  __typename?: 'StateTaxComputation';
  /** Two-letter USPS state code. */
  state: Scalars['String']['output'];
  agi: Scalars['Money']['output'];
  standardDeduction: Scalars['Money']['output'];
  taxableIncome: Scalars['Money']['output'];
  /** Tax from the brackets before credits. */
  bracketTax: Scalars['Money']['output'];
  /** Personal exemption credit after its phase-out, floored at 0 and never more than bracketTax. */
  exemptionCredit: Scalars['Money']['output'];
  /** bracketTax less exemptionCredit, floored at 0. */
  incomeTax: Scalars['Money']['output'];
  /** 0 when taxableIncome is 0. */
  marginalRate: Scalars['Float']['output'];
  withheld: Scalars['Money']['output'];
  estimatedPayments: Scalars['Money']['output'];
  owed: Scalars['Money']['output'];
  sdiWithheld: Scalars['Money']['output'];
}

export interface TaxTotals {
  __typename?: 'TaxTotals';
  /** Federal income tax + payroll tax + state income tax + SDI. */
  totalTaxes: Scalars['Money']['output'];
  /** Sum of federal, payroll, and state owed; negative = net refund. */
  totalOwed: Scalars['Money']['output'];
  /** totalTaxes / grossIncome; 0 when grossIncome is 0. */
  effectiveRateOfGrossIncome: Scalars['Float']['output'];
}

export interface TaxComputation {
  __typename?: 'TaxComputation';
  income: TaxIncomeComputation;
  federal: FederalTaxComputation;
  payroll: PayrollTaxComputation;
  state: StateTaxComputation;
  totals: TaxTotals;
}

/**
 * Everything the Taxes page needs for one owner and year.
 *
 * When the profile is MARRIED_FILING_JOINTLY with a partner, the estimate is
 * joint: payStubs, dividends, items and deductions hold both owners' sources
 * (each record's owner says whose it is) and computation is the single joint
 * computation over all of them. The Social Security wage base still applies per
 * owner and the elective deferral limit per pay stub. Because paired profiles
 * share filingStatus, residentState and deductionMethod, supported, rates and
 * computation are identical whichever of the two owners is requested.
 *
 * Every other case, including MARRIED_FILING_SEPARATELY with a partner and
 * MARRIED_FILING_JOINTLY without one, covers only the requested owner's sources.
 */
export interface TaxEstimate {
  __typename?: 'TaxEstimate';
  /** The requested owner's profile, also on a joint estimate. */
  profile: TaxProfile;
  /** In insertion order; on a joint estimate the profile owner's first, then the partner's. */
  payStubs: Array<TaxPayStub>;
  /** In insertion order; on a joint estimate the profile owner's first, then the partner's. */
  dividends: Array<TaxDividend>;
  /** In insertion order; on a joint estimate the profile owner's first, then the partner's. */
  items: Array<TaxItem>;
  /** In insertion order; on a joint estimate the profile owner's first, then the partner's. */
  deductions: Array<TaxDeduction>;
  /**
   * False when no rate table exists for the profile's year, filing status and
   * resident state. rates and computation are then null.
   */
  supported: Scalars['Boolean']['output'];
  /** False when payStubs, dividends, and items are all empty. */
  hasSourceData: Scalars['Boolean']['output'];
  rates?: Maybe<TaxRates>;
  computation?: Maybe<TaxComputation>;
}

export interface TaxProfilesInput {
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
}

export interface TaxEstimateInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
}

export interface TaxRatesInput {
  year: Scalars['Int']['input'];
  filingStatus: FilingStatus;
  /** Two-letter USPS state code. */
  state: Scalars['String']['input'];
}

/**
 * Creates or replaces the profile for the owner and year. Every field is
 * replaced, the partner link included; pay stubs, dividends, items and
 * deductions are kept. deductionMethod is not part of this input and is kept on
 * an existing profile; see partnerOwnerId for a created profile and for the
 * mirror.
 */
export interface SetTaxProfileInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  filingStatus: FilingStatus;
  /** Two-letter USPS state code, upper-cased on save. States without a rate table save but mark the estimate unsupported. */
  residentState: Scalars['String']['input'];
  /**
   * The owner this profile files with. Errors unless filingStatus is
   * MARRIED_FILING_JOINTLY or MARRIED_FILING_SEPARATELY and the partner is an
   * existing owner other than ownerId. A married status without a partner is
   * allowed.
   *
   * When set, the partner's profile for the same year is created or updated to
   * mirror this one: same filingStatus, same residentState, partner = ownerId.
   * A mirror that is created or re-pointed also takes this profile's
   * deductionMethod; a profile created by the call takes an existing partner's
   * method instead.
   *
   * When omitted or null, the profile has no partner. In either case, any owner
   * who was partnered with ownerId or with partnerOwnerId for the year and is
   * not part of the new pairing has its partner cleared and its filingStatus
   * reset to SINGLE; its residentState and deductionMethod are kept.
   */
  partnerOwnerId?: InputMaybe<Scalars['ID']['input']>;
}

export interface SetTaxProfilePayload {
  __typename?: 'SetTaxProfilePayload';
  profile: TaxProfile;
  /**
   * The partner's profile whenever partnerOwnerId is set, plus every former
   * partner that was un-paired; empty when none.
   */
  affectedProfiles: Array<TaxProfile>;
}

export interface SetTaxDeductionMethodInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  method: DeductionMethod;
}

export interface SetTaxDeductionMethodPayload {
  __typename?: 'SetTaxDeductionMethodPayload';
  profile: TaxProfile;
  /** The partner's profile when the profile has one; empty otherwise. */
  affectedProfiles: Array<TaxProfile>;
}

/**
 * Deletes the profile and every pay stub, dividend, item and deduction under it. A
 * partner's profile is kept, with its partner cleared and its filingStatus
 * reset to SINGLE; its residentState and deductionMethod are kept.
 */
export interface DeleteTaxProfileInput {
  id: Scalars['ID']['input'];
}

export interface DeleteTaxProfilePayload {
  __typename?: 'DeleteTaxProfilePayload';
  success: Scalars['Boolean']['output'];
  /** The un-paired partner profile; empty when none. */
  affectedProfiles: Array<TaxProfile>;
}

/**
 * Omitted federal withholdings are derived from the federal table for the
 * profile's year and filing status (error when none exists); omitted sdiWithheld
 * is derived from the state table, or 0 when the state has none.
 */
export interface CreateTaxPayStubInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  employer: Scalars['String']['input'];
  medicareWages: Scalars['Money']['input'];
  federalWithheld: Scalars['Money']['input'];
  stateWithheld: Scalars['Money']['input'];
  /** Default 0. */
  k401Deferrals?: InputMaybe<Scalars['Money']['input']>;
  /** Default 0. */
  otherPreTax?: InputMaybe<Scalars['Money']['input']>;
  /** Default 0. */
  hsaContributions?: InputMaybe<Scalars['Money']['input']>;
  /** Default: medicareWages. */
  socialSecurityWages?: InputMaybe<Scalars['Money']['input']>;
  /** Default: socialSecurityWages (capped at the wage base) × the Social Security rate. */
  socialSecurityWithheld?: InputMaybe<Scalars['Money']['input']>;
  /** Default: medicareWages × the Medicare rate. */
  medicareWithheld?: InputMaybe<Scalars['Money']['input']>;
  /** Default: medicareWages × the state SDI rate, 0 when the state has no table. */
  sdiWithheld?: InputMaybe<Scalars['Money']['input']>;
}

export interface CreateTaxPayStubPayload {
  __typename?: 'CreateTaxPayStubPayload';
  payStub: TaxPayStub;
}

/** Only supplied fields change; omitted withholdings are not re-derived. */
export interface UpdateTaxPayStubInput {
  id: Scalars['ID']['input'];
  employer?: InputMaybe<Scalars['String']['input']>;
  medicareWages?: InputMaybe<Scalars['Money']['input']>;
  k401Deferrals?: InputMaybe<Scalars['Money']['input']>;
  otherPreTax?: InputMaybe<Scalars['Money']['input']>;
  hsaContributions?: InputMaybe<Scalars['Money']['input']>;
  socialSecurityWages?: InputMaybe<Scalars['Money']['input']>;
  federalWithheld?: InputMaybe<Scalars['Money']['input']>;
  socialSecurityWithheld?: InputMaybe<Scalars['Money']['input']>;
  medicareWithheld?: InputMaybe<Scalars['Money']['input']>;
  stateWithheld?: InputMaybe<Scalars['Money']['input']>;
  sdiWithheld?: InputMaybe<Scalars['Money']['input']>;
}

export interface UpdateTaxPayStubPayload {
  __typename?: 'UpdateTaxPayStubPayload';
  payStub: TaxPayStub;
}

export interface DeleteTaxPayStubInput {
  id: Scalars['ID']['input'];
}

export interface DeleteTaxPayStubPayload {
  __typename?: 'DeleteTaxPayStubPayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateTaxDividendInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  fund: Scalars['String']['input'];
  institution?: InputMaybe<Scalars['String']['input']>;
  gross: Scalars['Money']['input'];
  /** Must not exceed gross. */
  qualified: Scalars['Money']['input'];
  /** Default 0. Must not exceed gross. */
  usGovernment?: InputMaybe<Scalars['Money']['input']>;
  /** Default 0. */
  foreignTaxPaid?: InputMaybe<Scalars['Money']['input']>;
}

export interface CreateTaxDividendPayload {
  __typename?: 'CreateTaxDividendPayload';
  dividend: TaxDividend;
}

/** Only supplied fields change. institution cannot be cleared. */
export interface UpdateTaxDividendInput {
  id: Scalars['ID']['input'];
  fund?: InputMaybe<Scalars['String']['input']>;
  institution?: InputMaybe<Scalars['String']['input']>;
  gross?: InputMaybe<Scalars['Money']['input']>;
  qualified?: InputMaybe<Scalars['Money']['input']>;
  usGovernment?: InputMaybe<Scalars['Money']['input']>;
  foreignTaxPaid?: InputMaybe<Scalars['Money']['input']>;
}

export interface UpdateTaxDividendPayload {
  __typename?: 'UpdateTaxDividendPayload';
  dividend: TaxDividend;
}

export interface DeleteTaxDividendInput {
  id: Scalars['ID']['input'];
}

export interface DeleteTaxDividendPayload {
  __typename?: 'DeleteTaxDividendPayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateTaxItemInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  group: TaxItemGroup;
  name: Scalars['String']['input'];
  amount: Scalars['Money']['input'];
}

export interface CreateTaxItemPayload {
  __typename?: 'CreateTaxItemPayload';
  item: TaxItem;
}

/** Only supplied fields change. */
export interface UpdateTaxItemInput {
  id: Scalars['ID']['input'];
  group?: InputMaybe<TaxItemGroup>;
  name?: InputMaybe<Scalars['String']['input']>;
  amount?: InputMaybe<Scalars['Money']['input']>;
}

export interface UpdateTaxItemPayload {
  __typename?: 'UpdateTaxItemPayload';
  item: TaxItem;
}

export interface DeleteTaxItemInput {
  id: Scalars['ID']['input'];
}

export interface DeleteTaxItemPayload {
  __typename?: 'DeleteTaxItemPayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateTaxDeductionInput {
  ownerId: Scalars['ID']['input'];
  year: Scalars['Int']['input'];
  group: TaxDeductionGroup;
  name: Scalars['String']['input'];
  amount: Scalars['Money']['input'];
}

export interface CreateTaxDeductionPayload {
  __typename?: 'CreateTaxDeductionPayload';
  deduction: TaxDeduction;
}

/** Only supplied fields change. */
export interface UpdateTaxDeductionInput {
  id: Scalars['ID']['input'];
  group?: InputMaybe<TaxDeductionGroup>;
  name?: InputMaybe<Scalars['String']['input']>;
  amount?: InputMaybe<Scalars['Money']['input']>;
}

export interface UpdateTaxDeductionPayload {
  __typename?: 'UpdateTaxDeductionPayload';
  deduction: TaxDeduction;
}

export interface DeleteTaxDeductionInput {
  id: Scalars['ID']['input'];
}

export interface DeleteTaxDeductionPayload {
  __typename?: 'DeleteTaxDeductionPayload';
  success: Scalars['Boolean']['output'];
}

export type CategoryKind =
  | 'EXPENSE'
  | 'INCOME'
  | 'TRANSFER';

export type TransactionSortField =
  | 'DATE'
  | 'AMOUNT';

export type SortDirection =
  | 'ASC'
  | 'DESC';

export type RecurrenceInterval =
  | 'WEEKLY'
  | 'BIWEEKLY'
  | 'MONTHLY'
  | 'QUARTERLY'
  | 'YEARLY';

export type RecurringStreamStatus =
  | 'MATURE'
  | 'EARLY_DETECTION'
  | 'TOMBSTONED'
  | 'UNKNOWN';

export interface Category extends Node {
  __typename?: 'Category';
  id: Scalars['ID']['output'];
  name: Scalars['String']['output'];
  emoji: Scalars['String']['output'];
  groupName: Scalars['String']['output'];
  groupEmoji: Scalars['String']['output'];
  kind: CategoryKind;
  sortOrder: Scalars['Int']['output'];
  plaidPFC2Codes: Array<Scalars['String']['output']>;
}

export interface CategoryGroup extends Node {
  __typename?: 'CategoryGroup';
  id: Scalars['ID']['output'];
  name: Scalars['String']['output'];
  emoji: Scalars['String']['output'];
  kind: CategoryKind;
  categories: Array<Category>;
}

export interface CategoryList {
  __typename?: 'CategoryList';
  items: Array<Category>;
}

export interface CategoryGroupList {
  __typename?: 'CategoryGroupList';
  items: Array<CategoryGroup>;
}

export interface Tag extends Node {
  __typename?: 'Tag';
  id: Scalars['ID']['output'];
  name: Scalars['String']['output'];
  color: Scalars['String']['output'];
  transactionCount: Scalars['Int']['output'];
}

export interface TagList {
  __typename?: 'TagList';
  items: Array<Tag>;
}

export interface Transaction extends Node {
  __typename?: 'Transaction';
  id: Scalars['ID']['output'];
  account: Account;
  amount: Scalars['Money']['output'];
  /** ISO 8601 datetime when the transaction was authorized (YYYY-MM-DDTHH:mm:ssZ). */
  datetime: Scalars['DateTime']['output'];
  /** ISO 8601 datetime when the transaction posted/settled (YYYY-MM-DDTHH:mm:ssZ). */
  postedDatetime: Scalars['DateTime']['output'];
  merchantName?: Maybe<Scalars['String']['output']>;
  originalName?: Maybe<Scalars['String']['output']>;
  /** Merchant logo URL sourced from Plaid. Null when unavailable. */
  logoUrl?: Maybe<Scalars['String']['output']>;
  /** Always present — uncategorized transactions use the sentinel category (id 0). */
  category: Category;
  isRecurring: Scalars['Boolean']['output'];
  isReviewed: Scalars['Boolean']['output'];
  notes?: Maybe<Scalars['String']['output']>;
  plaidCategory?: Maybe<Scalars['String']['output']>;
  pending: Scalars['Boolean']['output'];
  isHidden: Scalars['Boolean']['output'];
  createdAt: Scalars['DateTime']['output'];
  updatedAt: Scalars['DateTime']['output'];
  tags: Array<Tag>;
  /** The original this part belongs to. Null unless this is a part of a split. */
  splitParent?: Maybe<Transaction>;
  /** This original's parts. Empty unless this transaction is split. */
  splitParts: Array<Transaction>;
  /** True on the part the server adds when the bank changes a split original's amount. */
  isSplitRemainder: Scalars['Boolean']['output'];
}

export interface TransactionConnection {
  __typename?: 'TransactionConnection';
  edges: Array<TransactionEdge>;
  pageInfo: PageInfo;
  totalCount: Scalars['Int']['output'];
}

export interface TransactionEdge {
  __typename?: 'TransactionEdge';
  node: Transaction;
  cursor: Scalars['String']['output'];
}

/** Aggregate statistics for a filtered set of transactions. */
export interface TransactionsSummary {
  __typename?: 'TransactionsSummary';
  totalCount: Scalars['Int']['output'];
  totalAmount: Scalars['Money']['output'];
  averageAmount: Scalars['Money']['output'];
  largestAmount: Scalars['Money']['output'];
  /** Date of the earliest matching transaction. */
  firstDate?: Maybe<Scalars['Date']['output']>;
  /** Date of the most recent matching transaction. */
  lastDate?: Maybe<Scalars['Date']['output']>;
}

export interface TransactionsStagedForCategorization {
  __typename?: 'TransactionsStagedForCategorization';
  count: Scalars['Int']['output'];
}

/** A recurring transaction stream sourced from Plaid's /transactions/recurring/get. */
export interface RecurringCharge extends Node {
  __typename?: 'RecurringCharge';
  id: Scalars['ID']['output'];
  merchantName: Scalars['String']['output'];
  estimatedAmount: Scalars['Money']['output'];
  interval?: Maybe<RecurrenceInterval>;
  category?: Maybe<Category>;
  transactions: Array<Transaction>;
  firstDate: Scalars['Date']['output'];
  lastDate: Scalars['Date']['output'];
  lastAmount: Scalars['Money']['output'];
  isUserModified: Scalars['Boolean']['output'];
  /** Computed from lastDate + interval. Null if interval is unknown. */
  nextExpectedDate?: Maybe<Scalars['Date']['output']>;
  status: RecurringStreamStatus;
  isActive: Scalars['Boolean']['output'];
}

export interface RecurringChargeList {
  __typename?: 'RecurringChargeList';
  items: Array<RecurringCharge>;
}

/** Aggregate spending stats for a single time bucket. */
export interface SpendingAggregatePeriod {
  __typename?: 'SpendingAggregatePeriod';
  periodLabel: Scalars['String']['output'];
  periodStart: Scalars['Date']['output'];
  periodEnd: Scalars['Date']['output'];
  totalAmount: Scalars['Money']['output'];
  transactionCount: Scalars['Int']['output'];
}

/** Aggregate spending stats for a category within a single time bucket. */
export interface CategorySpendingPeriod {
  __typename?: 'CategorySpendingPeriod';
  periodLabel: Scalars['String']['output'];
  periodStart: Scalars['Date']['output'];
  periodEnd: Scalars['Date']['output'];
  totalAmount: Scalars['Money']['output'];
  transactionCount: Scalars['Int']['output'];
  percentOfTotal: Scalars['Float']['output'];
}

/** Aggregate spending stats for a single category. */
export interface CategorySpendingAggregate {
  __typename?: 'CategorySpendingAggregate';
  category: Category;
  totalAmount: Scalars['Money']['output'];
  transactionCount: Scalars['Int']['output'];
  percentOfTotal: Scalars['Float']['output'];
  periods: Array<CategorySpendingPeriod>;
}

/** Combined spending report for totals, periods, and categories. */
export interface SpendingByCategoryReport {
  __typename?: 'SpendingByCategoryReport';
  totalAmount: Scalars['Money']['output'];
  transactionCount: Scalars['Int']['output'];
  periods: Array<SpendingAggregatePeriod>;
  categories: Array<CategorySpendingAggregate>;
}

/** Aggregate income, expenses, savings, and savings rate for a period. */
export interface CashFlowSummary {
  __typename?: 'CashFlowSummary';
  /** Total income (sum of transactions in income categories). */
  income: Scalars['Money']['output'];
  /** Total expenses (sum of transactions in non-income, non-transfer categories). */
  expenses: Scalars['Money']['output'];
  savings: Scalars['Money']['output'];
  /** Savings / income as a percentage (0–100). 0 if income is zero. */
  savingsRate: Scalars['Float']['output'];
}

/** Spending or income total for a single category within a cash flow period. */
export interface CashFlowBreakdown {
  __typename?: 'CashFlowBreakdown';
  category: Category;
  total: Scalars['Money']['output'];
  transactionCount: Scalars['Int']['output'];
  percentOfTotal: Scalars['Float']['output'];
}

/** Cash flow data for a single time bucket (month, quarter, or year). */
export interface CashFlowPeriod {
  __typename?: 'CashFlowPeriod';
  periodLabel: Scalars['String']['output'];
  periodStart: Scalars['Date']['output'];
  periodEnd: Scalars['Date']['output'];
  summary: CashFlowSummary;
  /** Income categories with their totals, sorted by total descending. */
  incomeByCategory: Array<CashFlowBreakdown>;
  /** Expense categories with their totals, sorted by total descending. */
  expensesByCategory: Array<CashFlowBreakdown>;
}

/** Envelope type for the cashFlow query. */
export interface CashFlowReport {
  __typename?: 'CashFlowReport';
  periods: Array<CashFlowPeriod>;
}

export interface Rule extends Node {
  __typename?: 'Rule';
  id: Scalars['ID']['output'];
  merchantPattern?: Maybe<Scalars['String']['output']>;
  originalPattern?: Maybe<Scalars['String']['output']>;
  merchantName?: Maybe<Scalars['String']['output']>;
  category?: Maybe<Category>;
  tags?: Maybe<Array<Tag>>;
  shouldHide?: Maybe<Scalars['Boolean']['output']>;
  shouldBeRecurring?: Maybe<Scalars['Boolean']['output']>;
  accounts?: Maybe<Array<Account>>;
  amountMin?: Maybe<Scalars['Money']['output']>;
  amountMax?: Maybe<Scalars['Money']['output']>;
  priority: Scalars['Int']['output'];
  /** The split template. Null unless the rule splits. */
  split?: Maybe<Array<RuleSplitLine>>;
  createdAt: Scalars['DateTime']['output'];
}

export type RuleSplitAllocation =
  | 'FIXED'
  | 'PERCENT'
  | 'REMAINDER';

export interface RuleSplitLine {
  __typename?: 'RuleSplitLine';
  allocation: RuleSplitAllocation;
  /** Set on a FIXED line only. */
  amount?: Maybe<Scalars['Money']['output']>;
  /** Percent of the original's amount, 0–100. PERCENT lines only. */
  percent?: Maybe<Scalars['Float']['output']>;
  category: Category;
  merchantName?: Maybe<Scalars['String']['output']>;
  notes?: Maybe<Scalars['String']['output']>;
  tags: Array<Tag>;
  isHidden: Scalars['Boolean']['output'];
}

export interface RuleList {
  __typename?: 'RuleList';
  items: Array<Rule>;
}

export interface RuleMatchPreview {
  __typename?: 'RuleMatchPreview';
  /** Matching transactions in the window, not only the ones returned. */
  totalCount: Scalars['Int']['output'];
  /** Newest first, at most 4. */
  transactions: Array<Transaction>;
}

export interface TransactionsFilter {
  datetimeRange?: InputMaybe<DateTimeRange>;
  categoryIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  isReviewed?: InputMaybe<Scalars['Boolean']['input']>;
  isRecurring?: InputMaybe<Scalars['Boolean']['input']>;
  isPending?: InputMaybe<Scalars['Boolean']['input']>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
  merchantPrefix?: InputMaybe<Scalars['String']['input']>;
  originalPrefix?: InputMaybe<Scalars['String']['input']>;
  excludeTransfers?: InputMaybe<Scalars['Boolean']['input']>;
  excludeIncome?: InputMaybe<Scalars['Boolean']['input']>;
  amountMin?: InputMaybe<Scalars['Money']['input']>;
  amountMax?: InputMaybe<Scalars['Money']['input']>;
  exactAmount?: InputMaybe<Scalars['Money']['input']>;
  tagIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  untagged?: InputMaybe<Scalars['Boolean']['input']>;
  /** Full-text query matched against merchant name, original name, and notes. */
  search?: InputMaybe<Scalars['String']['input']>;
}

export interface TransactionSort {
  field: TransactionSortField;
  direction: SortDirection;
}

export interface TransactionsInput {
  filter?: InputMaybe<TransactionsFilter>;
  sort?: InputMaybe<TransactionSort>;
  first?: InputMaybe<Scalars['Int']['input']>;
  after?: InputMaybe<Scalars['String']['input']>;
  last?: InputMaybe<Scalars['Int']['input']>;
  before?: InputMaybe<Scalars['String']['input']>;
}

export interface RulesInput {
  merchantPattern?: InputMaybe<Scalars['String']['input']>;
  originalPattern?: InputMaybe<Scalars['String']['input']>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  amountMin?: InputMaybe<Scalars['Money']['input']>;
  amountMax?: InputMaybe<Scalars['Money']['input']>;
  /** Full-text query matched against merchant name, merchant pattern, and original pattern. */
  search?: InputMaybe<Scalars['String']['input']>;
}

/** Conditions of a rule, as the rule form holds them. Nothing is saved. */
export interface RuleMatchInput {
  merchantPattern?: InputMaybe<Scalars['String']['input']>;
  originalPattern?: InputMaybe<Scalars['String']['input']>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  amountMin?: InputMaybe<Scalars['Money']['input']>;
  amountMax?: InputMaybe<Scalars['Money']['input']>;
}

export interface SpendingFilter {
  datetimeRange: DateTimeRange;
  /** Optional for spendingByCategory; required by bucketed reports when period granularity matters. */
  granularity?: InputMaybe<Granularity>;
  categoryIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
  tagIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  untagged?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface CreateCategoryGroupInput {
  name: Scalars['String']['input'];
  emoji: Scalars['String']['input'];
  kind: CategoryKind;
}

export interface CreateCategoryGroupPayload {
  __typename?: 'CreateCategoryGroupPayload';
  group: CategoryGroup;
}

export interface UpdateCategoryGroupInput {
  id: Scalars['ID']['input'];
  name: Scalars['String']['input'];
  emoji: Scalars['String']['input'];
}

export interface UpdateCategoryGroupPayload {
  __typename?: 'UpdateCategoryGroupPayload';
  group: CategoryGroup;
}

export interface DeleteCategoryGroupPayload {
  __typename?: 'DeleteCategoryGroupPayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateCategoryInput {
  name: Scalars['String']['input'];
  emoji: Scalars['String']['input'];
  groupId: Scalars['ID']['input'];
}

export interface CreateCategoryPayload {
  __typename?: 'CreateCategoryPayload';
  category: Category;
}

export interface UpdateCategoryInput {
  id: Scalars['ID']['input'];
  name: Scalars['String']['input'];
  emoji: Scalars['String']['input'];
  groupId: Scalars['ID']['input'];
  plaidPFC2Codes?: InputMaybe<Array<Scalars['String']['input']>>;
}

export interface UpdateCategoryPayload {
  __typename?: 'UpdateCategoryPayload';
  category: Category;
}

export interface DeleteCategoryPayload {
  __typename?: 'DeleteCategoryPayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateTagInput {
  name: Scalars['String']['input'];
  color: Scalars['String']['input'];
}

export interface CreateTagPayload {
  __typename?: 'CreateTagPayload';
  tag: Tag;
}

export interface UpdateTagInput {
  id: Scalars['ID']['input'];
  name: Scalars['String']['input'];
  color: Scalars['String']['input'];
}

export interface UpdateTagPayload {
  __typename?: 'UpdateTagPayload';
  tag: Tag;
}

export interface DeleteTagPayload {
  __typename?: 'DeleteTagPayload';
  success: Scalars['Boolean']['output'];
}

export interface ReorderCategoriesInput {
  groupId: Scalars['ID']['input'];
  /** Full ordered list of category IDs; backend assigns sort_order 1..N. */
  categoryIds: Array<Scalars['ID']['input']>;
}

export interface ReorderCategoriesPayload {
  __typename?: 'ReorderCategoriesPayload';
  group: CategoryGroup;
}

export interface RuleSplitLineInput {
  allocation: RuleSplitAllocation;
  /** Send on a FIXED line only. */
  amount?: InputMaybe<Scalars['Money']['input']>;
  /** Percent of the original's amount, 0–100. PERCENT lines only. */
  percent?: InputMaybe<Scalars['Float']['input']>;
  categoryId: Scalars['ID']['input'];
  merchantName?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
  tagIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface CreateRuleInput {
  merchantPattern?: InputMaybe<Scalars['String']['input']>;
  originalPattern?: InputMaybe<Scalars['String']['input']>;
  changes: TransactionUpdates;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  amountMin?: InputMaybe<Scalars['Money']['input']>;
  amountMax?: InputMaybe<Scalars['Money']['input']>;
  priority?: InputMaybe<Scalars['Int']['input']>;
  applyRetroactively?: InputMaybe<Scalars['Boolean']['input']>;
  split?: InputMaybe<Array<RuleSplitLineInput>>;
}

export interface CreateRulePayload {
  __typename?: 'CreateRulePayload';
  rule: Rule;
  retroactivelyUpdated: Scalars['Int']['output'];
}

export interface UpdateRuleInput {
  id: Scalars['ID']['input'];
  merchantPattern?: InputMaybe<Scalars['String']['input']>;
  originalPattern?: InputMaybe<Scalars['String']['input']>;
  changes: TransactionUpdates;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  amountMin?: InputMaybe<Scalars['Money']['input']>;
  amountMax?: InputMaybe<Scalars['Money']['input']>;
  priority?: InputMaybe<Scalars['Int']['input']>;
  applyRetroactively?: InputMaybe<Scalars['Boolean']['input']>;
  split?: InputMaybe<Array<RuleSplitLineInput>>;
}

export interface UpdateRulePayload {
  __typename?: 'UpdateRulePayload';
  rule: Rule;
  retroactivelyUpdated: Scalars['Int']['output'];
}

export interface DeleteRulePayload {
  __typename?: 'DeleteRulePayload';
  success: Scalars['Boolean']['output'];
}

export interface CreateTransactionInput {
  accountId: Scalars['ID']['input'];
  date: Scalars['Date']['input'];
  amount: Scalars['Money']['input'];
  merchantName?: InputMaybe<Scalars['String']['input']>;
  originalName?: InputMaybe<Scalars['String']['input']>;
  categoryId?: InputMaybe<Scalars['ID']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
  isRecurring?: InputMaybe<Scalars['Boolean']['input']>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface CreateTransactionPayload {
  __typename?: 'CreateTransactionPayload';
  transaction: Transaction;
}

export interface TransactionUpdates {
  merchantName?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
  isRecurring?: InputMaybe<Scalars['Boolean']['input']>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
  categoryId?: InputMaybe<Scalars['ID']['input']>;
  tagIds?: InputMaybe<Array<Scalars['ID']['input']>>;
}

export interface UpdateTransactionInput {
  id: Scalars['ID']['input'];
  updates: TransactionUpdates;
}

export interface UpdateTransactionPayload {
  __typename?: 'UpdateTransactionPayload';
  transaction: Transaction;
}

export interface DeleteTransactionPayload {
  __typename?: 'DeleteTransactionPayload';
  success: Scalars['Boolean']['output'];
}

export interface SplitPartInput {
  /** Send to keep an existing part. Leave out to create one. */
  id?: InputMaybe<Scalars['ID']['input']>;
  amount: Scalars['Money']['input'];
  categoryId: Scalars['ID']['input'];
  merchantName?: InputMaybe<Scalars['String']['input']>;
  notes?: InputMaybe<Scalars['String']['input']>;
  tagIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  isHidden?: InputMaybe<Scalars['Boolean']['input']>;
}

export interface SplitTransactionInput {
  /** The original's id, never a part's. */
  id: Scalars['ID']['input'];
  /** The full list of parts. An existing part left out is removed. */
  parts: Array<SplitPartInput>;
}

export interface SplitTransactionPayload {
  __typename?: 'SplitTransactionPayload';
  transaction: Transaction;
}

export interface BulkUpdateTransactionsInput {
  /** Exactly one of transactionIds or filter must be supplied. */
  transactionIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  filter?: InputMaybe<TransactionsFilter>;
  updates: TransactionUpdates;
}

export interface BulkUpdateTransactionsPayload {
  __typename?: 'BulkUpdateTransactionsPayload';
  updatedCount: Scalars['Int']['output'];
  transactions: Array<Transaction>;
}

export interface BulkDeleteTransactionsInput {
  /** Exactly one of transactionIds or filter must be supplied. */
  transactionIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  filter?: InputMaybe<TransactionsFilter>;
}

export interface BulkDeleteTransactionsPayload {
  __typename?: 'BulkDeleteTransactionsPayload';
  deletedCount: Scalars['Int']['output'];
}

export interface ReprocessUncategorizedTransactionsPayload {
  __typename?: 'ReprocessUncategorizedTransactionsPayload';
  stagedCount: Scalars['Int']['output'];
}

export type AssetClassifier =
  | 'CASH'
  | 'PUBLIC'
  | 'COMPANY_EQUITY'
  | 'CRYPTOCURRENCY'
  | 'STABLECOIN'
  | 'REAL_ESTATE';

export type AssetType =
  | 'CURRENCY'
  | 'SECURITY'
  | 'CRYPTO'
  | 'REAL_ESTATE'
  | 'OTHER';

export type AssetSourceAdapter =
  | 'PLAID'
  | 'SIMPLEFIN'
  | 'DEBANK'
  | 'COINBASE';

export type NetWorthRange =
  | 'ONE_MONTH'
  | 'THREE_MONTH'
  | 'YTD'
  | 'ONE_YEAR'
  | 'ALL';

export type ConnectivityStatus =
  | 'HEALTHY'
  | 'NOT_FOUND'
  | 'IGNORE';

export type BalanceReviewDecision =
  | 'IN_REVIEW'
  | 'APPROVED_CHANGES';

export type BalanceReviewAction =
  | 'APPROVE_CHANGES'
  | 'USE_PROVIDER';

export type LiabilityCategory =
  | 'CARD'
  | 'MORTGAGE'
  | 'LOAN'
  | 'OTHER';

export interface Address {
  __typename?: 'Address';
  street?: Maybe<Scalars['String']['output']>;
  city?: Maybe<Scalars['String']['output']>;
  state?: Maybe<Scalars['String']['output']>;
  zip?: Maybe<Scalars['String']['output']>;
  homeType?: Maybe<Scalars['String']['output']>;
}

/** Type-specific details for a real-estate asset. */
export interface RealEstateAssetDetails {
  __typename?: 'RealEstateAssetDetails';
  address: Address;
}

/**
 * Discriminated union of type-specific asset details.
 * The `assetType` field on the parent `Asset` determines which variant is returned,
 * or null when the asset has no side-table (e.g. CURRENCY).
 */
export type AssetDetails = RealEstateAssetDetails;

/** Wealth-owned property details exposed on account records. */
export type AccountWealthProperty = RealEstateAssetDetails;

export interface Asset extends Node {
  __typename?: 'Asset';
  id: Scalars['ID']['output'];
  assetType: AssetType;
  identifier: Scalars['String']['output'];
  name?: Maybe<Scalars['String']['output']>;
  classifier: AssetClassifier;
  currentPrice?: Maybe<Scalars['Float']['output']>;
  details?: Maybe<AssetDetails>;
  /** Fixed USD price per unit, overriding live price. May be negative for contra-assets. */
  forcedUsdPrice?: Maybe<Scalars['Float']['output']>;
  /** Ticker used for Yahoo price lookups. Falls back to identifier when null. */
  trackingTicker?: Maybe<Scalars['String']['output']>;
  /** Multiplier applied to the tracking ticker's price. Default 1. */
  trackingMultiplier: Scalars['Float']['output'];
  priceConnectivity: ConnectivityStatus;
  /** Provider-side IDs this asset is tracked by, across all integrations. */
  adapterSources: Array<AssetAdapterSource>;
  /** Computed current position across accounts. Null when the asset is not held. */
  latestSnapshot?: Maybe<AssetSnapshot>;
  investmentConnectivity: ConnectivityStatus;
}

/** Computed current-position projection for one asset. Not persisted; no Node ID. */
export interface AssetSnapshot {
  __typename?: 'AssetSnapshot';
  /** Latest contributing account snapshot date; older accounts carry forward. */
  asOfDate: Scalars['Date']['output'];
  /** Null when any contributing provider supplies valuation without quantity. */
  totalHeldQuantity?: Maybe<Scalars['Float']['output']>;
  totalHeldValueUSD: Scalars['Money']['output'];
  holdings?: Maybe<Array<Holding>>;
}

export interface AssetAdapterSource {
  __typename?: 'AssetAdapterSource';
  sourceAdapter: AssetSourceAdapter;
  sourceId: Scalars['String']['output'];
}

/** Live price quote for a single ticker. */
export interface AssetQuote {
  __typename?: 'AssetQuote';
  ticker: Scalars['String']['output'];
  priceUSD: Scalars['Float']['output'];
  asOf: Scalars['DateTime']['output'];
}

export interface Holding {
  __typename?: 'Holding';
  assetId: Scalars['ID']['output'];
  asset: Asset;
  accountId: Scalars['ID']['output'];
  account: Account;
  /** May be null when a provider supplies valuation without quantity. */
  quantity?: Maybe<Scalars['Float']['output']>;
  valueUSD: Scalars['Money']['output'];
  /** True for user-managed snapshot holdings. */
  manual: Scalars['Boolean']['output'];
}

export interface HoldingRollup {
  __typename?: 'HoldingRollup';
  asset: Asset;
  /** Null when any contributing provider supplies valuation without quantity. */
  totalQuantity?: Maybe<Scalars['Float']['output']>;
  valueUSD: Scalars['Money']['output'];
  percentOfClassifier: Scalars['Float']['output'];
  holdings?: Maybe<Array<Holding>>;
}

export interface NetWorthPoint {
  __typename?: 'NetWorthPoint';
  date: Scalars['Date']['output'];
  totalAssetsUSD: Scalars['Money']['output'];
  totalLiabilitiesUSD: Scalars['Money']['output'];
  netWorthUSD: Scalars['Money']['output'];
}

/** One data point in the historical per-classifier asset series. */
export interface ClassifierHistoryPoint {
  __typename?: 'ClassifierHistoryPoint';
  date: Scalars['Date']['output'];
  classifier: AssetClassifier;
  /** Human-readable label, e.g. Public Assets. */
  label: Scalars['String']['output'];
  valueUSD: Scalars['Money']['output'];
}

/** One data point in the historical per-category liability series. */
export interface LiabilityHistoryPoint {
  __typename?: 'LiabilityHistoryPoint';
  date: Scalars['Date']['output'];
  category: LiabilityCategory;
  /** Human-readable label, e.g. Credit Card. */
  label: Scalars['String']['output'];
  /** Negative USD value representing the liability amount. */
  valueUSD: Scalars['Money']['output'];
}

export interface ClassifierBreakdown {
  __typename?: 'ClassifierBreakdown';
  classifier: AssetClassifier;
  label: Scalars['String']['output'];
  valueUSD: Scalars['Money']['output'];
  percentOfAssets: Scalars['Float']['output'];
  assetCount: Scalars['Int']['output'];
  holdings: Array<HoldingRollup>;
}

export interface LiabilityBreakdown {
  __typename?: 'LiabilityBreakdown';
  category: LiabilityCategory;
  label: Scalars['String']['output'];
  valueUSD: Scalars['Money']['output'];
  percentOfLiabilities: Scalars['Float']['output'];
  accountCount: Scalars['Int']['output'];
  balances: Array<LiabilityAccountBalance>;
}

/** One account's balance inside a liability category, as of the report's date. */
export interface LiabilityAccountBalance {
  __typename?: 'LiabilityAccountBalance';
  account: Account;
  balanceUSD: Scalars['Money']['output'];
}

export interface NetWorthReport {
  __typename?: 'NetWorthReport';
  asOfDate?: Maybe<Scalars['Date']['output']>;
  currentNetWorthUSD: Scalars['Money']['output'];
  currentAssetsUSD: Scalars['Money']['output'];
  currentLiabilitiesUSD: Scalars['Money']['output'];
  classifierBreakdown: Array<ClassifierBreakdown>;
  liabilityBreakdown: Array<LiabilityBreakdown>;
}

/** Historical net worth and per-classifier breakdown over a date range. */
export interface HistoricalNetWorthReport {
  __typename?: 'HistoricalNetWorthReport';
  /** Net worth time series over the requested range. */
  series: Array<NetWorthPoint>;
  /** Per-classifier asset value series over the requested range. */
  classifierSeries: Array<ClassifierHistoryPoint>;
  /** Per-category liability value series over the requested range. */
  liabilitySeries: Array<LiabilityHistoryPoint>;
}

/** A flagged balance snapshot review for a single account. */
export interface BalanceSnapshotReview extends Node {
  __typename?: 'BalanceSnapshotReview';
  id: Scalars['ID']['output'];
  account: Account;
  firstFlaggedDate: Scalars['Date']['output'];
  latestFlaggedDate: Scalars['Date']['output'];
  flaggedSnapshotCount: Scalars['Int']['output'];
  providerBalanceUSD: Scalars['Money']['output'];
  carryForwardBalanceUSD: Scalars['Money']['output'];
  flagReason?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['DateTime']['output'];
  updatedAt: Scalars['DateTime']['output'];
}

export interface BalanceSnapshotReviewList {
  __typename?: 'BalanceSnapshotReviewList';
  items: Array<BalanceSnapshotReview>;
}

/** A single stored balance snapshot for one account on one local day, with per-asset holdings. */
export interface AccountSnapshot extends Node {
  __typename?: 'AccountSnapshot';
  id: Scalars['ID']['output'];
  /** Owning account ID. */
  accountId: Scalars['ID']['output'];
  /** Local-timezone day this snapshot represents (YYYY-MM-DD). */
  date: Scalars['Date']['output'];
  /** Stored total balance in USD for countable holdings in the snapshot. */
  balanceUSD: Scalars['Money']['output'];
  /** Sign-aware account value for this snapshot: assets are positive, liabilities negative. */
  netContributionUSD: Scalars['Money']['output'];
  /** Per-asset breakdown, including the CASH (USD) line. */
  holdings?: Maybe<Array<Holding>>;
  /** True when this snapshot is currently flagged by spike protection. */
  flagged: Scalars['Boolean']['output'];
}

export interface AccountSnapshotConnection {
  __typename?: 'AccountSnapshotConnection';
  edges: Array<AccountSnapshotEdge>;
  pageInfo: PageInfo;
  totalCount: Scalars['Int']['output'];
}

export interface AccountSnapshotEdge {
  __typename?: 'AccountSnapshotEdge';
  node: AccountSnapshot;
  cursor: Scalars['String']['output'];
}

export interface NetWorthInput {
  ownerIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  accountIds?: InputMaybe<Array<Scalars['ID']['input']>>;
  /** Report the position as of this date (latest snapshot per account on or before it). Omit for the current position. */
  asOfDate?: InputMaybe<Scalars['Date']['input']>;
}

export interface HistoricalNetWorthInput {
  range: NetWorthRange;
  granularity?: InputMaybe<Granularity>;
  filters?: InputMaybe<NetWorthInput>;
}

export interface AssetsInput {
  assetType?: InputMaybe<AssetType>;
  priceConnectivity?: InputMaybe<ConnectivityStatus>;
  includeHistorical?: InputMaybe<Scalars['Boolean']['input']>;
  /** Full-text query matched against asset identifier and name; results are ranked by relevance. */
  search?: InputMaybe<Scalars['String']['input']>;
  investmentConnectivity?: InputMaybe<ConnectivityStatus>;
}

export interface AccountSnapshotInput {
  /** Resolve a specific snapshot row directly by its ID. */
  snapshotId?: InputMaybe<Scalars['ID']['input']>;
  /** Resolve by account. With date: latest snapshot on that local day. Without date: most recent snapshot. */
  accountId?: InputMaybe<Scalars['ID']['input']>;
  /** Local-timezone day (YYYY-MM-DD). Optional; omit for most recent. */
  date?: InputMaybe<Scalars['Date']['input']>;
}

export interface AccountSnapshotsInput {
  accountId: Scalars['ID']['input'];
  first?: InputMaybe<Scalars['Int']['input']>;
  after?: InputMaybe<Scalars['String']['input']>;
}

export interface SnapshotHoldingInput {
  assetId: Scalars['ID']['input'];
  /** New quantity. For cash this is the USD amount. */
  quantity?: InputMaybe<Scalars['Float']['input']>;
  /** New USD value for the holding line. */
  valueUSD: Scalars['Money']['input'];
}

export interface AssetList {
  __typename?: 'AssetList';
  items: Array<Asset>;
}

export interface UpdateSecurityAssetInput {
  cusip?: InputMaybe<Scalars['String']['input']>;
  isin?: InputMaybe<Scalars['String']['input']>;
}

export interface CreateSecurityAssetInput {
  cusip?: InputMaybe<Scalars['String']['input']>;
  isin?: InputMaybe<Scalars['String']['input']>;
}

export interface CreateAssetInput {
  assetType: AssetType;
  identifier: Scalars['String']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  classifier: AssetClassifier;
  /** Fixed USD price per unit. */
  forcedUsdPrice?: InputMaybe<Scalars['Float']['input']>;
  trackingTicker?: InputMaybe<Scalars['String']['input']>;
  trackingMultiplier?: InputMaybe<Scalars['Float']['input']>;
  security?: InputMaybe<CreateSecurityAssetInput>;
}

export interface CreateAssetPayload {
  __typename?: 'CreateAssetPayload';
  asset: Asset;
}

export interface UpdateAssetInput {
  id: Scalars['ID']['input'];
  identifier?: InputMaybe<Scalars['String']['input']>;
  name?: InputMaybe<Scalars['String']['input']>;
  classifier?: InputMaybe<AssetClassifier>;
  /** When false, clear any forced USD price. When true, forcedUsdPrice must be provided. */
  forcePrice?: InputMaybe<Scalars['Boolean']['input']>;
  /** Fixed USD price per unit. */
  forcedUsdPrice?: InputMaybe<Scalars['Float']['input']>;
  trackingTicker?: InputMaybe<Scalars['String']['input']>;
  trackingMultiplier?: InputMaybe<Scalars['Float']['input']>;
  priceConnectivity?: InputMaybe<ConnectivityStatus>;
  security?: InputMaybe<UpdateSecurityAssetInput>;
  investmentConnectivity?: InputMaybe<ConnectivityStatus>;
}

export interface UpdateAssetPayload {
  __typename?: 'UpdateAssetPayload';
  asset: Asset;
}

export interface MergeAssetInput {
  /** Identifies the adapter-source row to re-point (currently on the duplicate). */
  sourceAdapter: AssetSourceAdapter;
  sourceId: Scalars['String']['input'];
  /** The surviving asset that absorbs the duplicate. */
  assetId: Scalars['ID']['input'];
}

export interface MergeAssetPayload {
  __typename?: 'MergeAssetPayload';
  asset: Asset;
}

export interface LinkRealEstateInput {
  street?: InputMaybe<Scalars['String']['input']>;
  city?: InputMaybe<Scalars['String']['input']>;
  state?: InputMaybe<Scalars['String']['input']>;
  zip?: InputMaybe<Scalars['String']['input']>;
  homeType?: InputMaybe<Scalars['String']['input']>;
  ownerId: Scalars['ID']['input'];
  label?: InputMaybe<Scalars['String']['input']>;
  manualValuationUSD: Scalars['Money']['input'];
}

export interface LinkRealEstatePayload {
  __typename?: 'LinkRealEstatePayload';
  connection: Connection;
  account: Account;
  valuationUSD: Scalars['Money']['output'];
}

export interface UpdateRealEstateInput {
  connectionId: Scalars['ID']['input'];
  name?: InputMaybe<Scalars['String']['input']>;
  street?: InputMaybe<Scalars['String']['input']>;
  city?: InputMaybe<Scalars['String']['input']>;
  state?: InputMaybe<Scalars['String']['input']>;
  zip?: InputMaybe<Scalars['String']['input']>;
  homeType?: InputMaybe<Scalars['String']['input']>;
  valuationUSD?: InputMaybe<Scalars['Money']['input']>;
}

export interface UpdateRealEstatePayload {
  __typename?: 'UpdateRealEstatePayload';
  account: Account;
}

export interface ResolveBalanceReviewInput {
  id: Scalars['ID']['input'];
  /** APPROVE_CHANGES keeps carry-forward; USE_PROVIDER restores provider data. */
  action: BalanceReviewAction;
}

export interface ResolveBalanceReviewPayload {
  __typename?: 'ResolveBalanceReviewPayload';
  success: Scalars['Boolean']['output'];
}

export interface ChangeAccountSnapshotInput {
  /** Snapshot ID returned by accountSnapshot(); updated in place. */
  snapshotId: Scalars['ID']['input'];
  /** Full replacement holdings set. Include 0-quantity lines to zero an asset. */
  holdings: Array<SnapshotHoldingInput>;
}

export interface ChangeAccountSnapshotPayload {
  __typename?: 'ChangeAccountSnapshotPayload';
  snapshot: AccountSnapshot;
  /** The refreshed account, so clients can update net worth and holdings views. */
  account: Account;
}
