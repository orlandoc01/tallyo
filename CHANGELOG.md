# Changelog

All notable changes to Tallyo. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/). Each GitHub Release carries the full notes for that version.

## [Unreleased]

## [0.6.1] - 2026-12-28

### Added
- [EXPERIMENTAL] **Itemized deductions on the tax estimate (behind the `taxes` flag).** A tax profile stores a federal deduction method, `STANDARD` by default, set with the new `setTaxDeductionMethod` mutation (`write:taxes`). Paired profiles share one method: setting it on one spouse sets it on the other, for both married statuses. `setTaxProfile` keeps the method of an existing profile and gives it to a mirror profile it creates or re-points; a profile that the call itself creates takes the method of a partner who already has a profile; un-pairing leaves both methods alone. Schedule A amounts are a new `TaxDeduction` type in five `TaxDeductionGroup` values (`STATE_LOCAL_TAX`, `MORTGAGE_INTEREST`, `CHARITABLE_GIFT`, `MEDICAL_EXPENSE`, `OTHER`), written with `createTaxDeduction`, `updateTaxDeduction` and `deleteTaxDeduction` (`write:taxes`), listed in `TaxEstimate.deductions` and resolvable through `node(id:)`; amounts are never negative, and the lines are deleted with their profile. State tax withheld, SDI withheld and state estimated payments already entered count as state and local tax without being entered again. `FederalTaxComputation` gains `deductionMethod`, `deduction` (what was subtracted from AGI) and `itemized` (`stateWithheld`, `stateDisabilityInsurance`, `stateEstimatedPayments`, the five categories with their entered amount, limit adjustment and allowed amount, the state-and-local-tax cap for this AGI, and the total); `itemized` is computed for either method, and `ITEMIZED` is used even when it is smaller than the standard deduction. `FederalTaxRates` gains `saltDeductionCap`, `saltPhaseDownThreshold`, `saltPhaseDownRate`, `saltDeductionFloor`, `charitableFloorRate` and `medicalFloorRate`: for 2026 a $40,400 cap on state and local tax, reduced by 30% of AGI over $505,000 but not below $10,000 (for married filing separately $20,200, 15%, $252,500 and $5,000), charitable gifts counted above 0.5% of AGI, and medical expenses above 7.5% of AGI. MCP: `set_tax_deduction_method`, `create_tax_deduction` and `update_tax_deduction` tools, `delete_tax_entry` accepts a deduction ID, and the profile, estimate and rates outputs carry the new fields. Migration 0015 adds `tax_profiles.deduction_method` (every existing profile is `STANDARD`) and the `tax_deductions` table. Not modelled: California itemized deductions (state tax still uses the California standard deduction when the federal method is Itemized); the percentage-of-AGI ceilings on charitable gifts and their carryovers; the mortgage debt limit (the amount entered is taken as deductible); the overall limitation on itemized deductions for filers in the 37% bracket; the charitable deduction for non-itemizers (charity lines have no effect while Standard is selected); and the sales-tax election and the limit on foreign real property taxes. AGI stands in wherever a rule calls for modified AGI or the contribution base.
- [EXPERIMENTAL] Taxes › Federal: the Standard deduction line becomes a Deduction row with a Standard / Itemized switch and Schedule A line items under it.

### Changed
- DeBank wallet sync waits 35 seconds between its repeated requests, up from 5. A wrong DeBank answer is repeated for 16 to 32 seconds, so a second request 5 seconds later could get the same wrong answer and agree with it. A wallet sync takes roughly 4 to 8 minutes where it took about one.

### Fixed
- The first Plaid credential can be added from Settings › Connections › Plaid: the empty list now shows "+ Store credentials". Before, the button appeared only once a credential existed, so an install that skipped the data provider step in setup could not add one from the web app. The SimpleFIN tab had the same gap for "+ Create access token". Thanks to @jamesychen for the report in #17.
- DeBank wallet sync sends a `User-Agent` header. Since 0.3.0 it sent none, and DeBank often answered with another address's data, which was stored as the wallet's snapshot. Snapshots already stored with wrong data are not repaired.
- A Plaid investment transaction of type `buy` and subtype `contribution` (money entering a retirement account, reported as the purchase it funds) is stored as money in, and `sell`/`distribution` as money out. Plaid signs both by the purchase or sale, so a 401(k) contribution showed as money out and lowered income when filed under an income category. Only these two type and subtype pairs change; every other investment transaction keeps Plaid's sign, and the stored raw Plaid payload is untouched. Migration 0014 corrects rows synced before the fix, together with the parts of any that were split.

### Security
- `es-toolkit` 1.54.0 (GHSA-mc5p-3gj7-h877).

## [0.6.0] - 2026-12-13

### Added
- **Desktop rule editor with match preview.** The desktop rule dialog is one two-column form: "When a transaction matches" on the left, "Then make these changes" on the right. A rule shows only the fields it uses; "+ Add condition" and "+ Add change" offer the rest. A Recurring row (No change / Yes / No) is available on new rules too. A matches line shows how many posted transactions from the last 90 days the conditions match, and the newest four with what each becomes. The footer says why Save is disabled. API: `Query.ruleMatchPreview` (`read:transactions`). Mobile is unchanged.
- **Coinbase account linking (experimental, server side).** `linkCoinbase` takes a view-only Coinbase CDP API key (key name, either `organizations/{org}/apiKeys/{id}` or a bare key ID, plus the private key: ECDSA P-256 in PEM form, SEC1 or PKCS#8, or Ed25519 as the base64 value from the key file; Coinbase documents only ECDSA keys for this API and may refuse an Ed25519 one, in which case the rejection message says so and nothing is stored), checks it against Coinbase, and creates one `CRYPTO_WALLET` account. One connection is allowed per Coinbase organization, or per key when the key name is a bare ID and so carries no organization. A daily balance sync sums every `wallet`, `vault` and `fiat` balance per currency into one snapshot, priced from Coinbase's public USD exchange rates; no transactions are created. A currency Coinbase gives no rate for is valued at the matched asset's forced or last price, or at 0 when it has none, and a new asset worth under $0.05 is dropped. Each currency reuses the DeBank native coin for ETH, POL, BNB and AVAX, or the one crypto asset whose identifier matches the currency code or whose tracking ticker is `<CODE>-USD` at multiplier 1; an existing `CRYPTO/<CODE>` asset wins over other candidates, a security that merely shares the ticker is never reused, and a currency left with no match or several becomes a new crypto asset. `updateCoinbaseKey` replaces a rotated or expired key without losing snapshot history and syncs right away; a replacement naming a different organization than the linked key is refused, which cannot be checked when either key name is a bare ID, and `deleteConnection` unlinks. The private key is stored in the database like other provider credentials and is never returned; `CoinbaseConnection.syncError` carries a short message about the last failed sync. A key Coinbase rejects is retried once per schedule slot. Off by default behind the `coinbase` experimental switch, which hides the entry point only. Migration 0013 adds the `coinbase_connections` table and a `coinbase` balance sync schedule.
- Experimental, behind the `coinbase` flag: the "Link connection" chooser offers Coinbase as a third option next to "Crypto wallet" and "Bank / brokerage" ("Link Coinbase" in the mobile "Add account" sheet), linked with a view-only API key from an uploaded key file or pasted values (ECDSA, the algorithm Coinbase documents for this API, or Ed25519, which Coinbase may refuse), and the Coinbase row on Accounts can replace the key or unlink.
- **OpenAI-compatible LLM provider (experimental, server side).** LLM categorization can use any server that speaks the OpenAI chat-completions API (llama.cpp `llama-server`, vLLM, LM Studio, LiteLLM, hosted providers) in place of Ollama. `LlmCategorizationConfiguration.provider` selects `OLLAMA` or `OPENAI_COMPATIBLE`, and the new `openaiCompatible` block holds the base URL (including the version prefix, for example `http://llama:8080/v1`), model, optional API key, batch size, temperature, max output tokens and request timeout. The key is sent as a bearer token, stored like the SMTP password (returned as `********`; sending `********` back keeps it, null clears it), and kept out of logs and error messages. Requests ask for structured output with `response_format: json_schema` (`strict: true`) and `max_tokens`. `Query.llmModels(provider, url, apiKey)` lists the models of either provider; `Query.ollamaModels` is unchanged. `allowedProviders` lists `OPENAI_COMPATIBLE` only while the `openaiCompatible` experimental switch is on; the switch hides the choice only, and a saved provider keeps running when it is turned off. The saved key is only sent to the saved server: saving or testing a URL with a different scheme, host or port while keeping the saved key is refused, and the key must be entered again. No migration: existing LLM settings load unchanged. Two changes are visible with Ollama: enabling LLM categorization with an empty model is now rejected on save (`ollama model is required when the ollama provider is enabled`), where before the save failed later with a different message, and the connection-check schema sent to the model gains `additionalProperties: false`.
- Experimental, behind the `openaiCompatible` flag: Settings › AI Integration gains a provider selector and per-provider fields (URL, model, API key for OpenAI-compatible, Thinking for Ollama), and Test connection works for either provider.

### Fixed
- Linking a Plaid connection no longer fails silently when the window crosses the mobile/desktop width while Plaid Link is open (a tiling window manager does this when the bank's popup opens). Plaid's exit error is now shown, and a second attempt opens Plaid Link; before, a retry after an exit, or a second "Update login" on a page, opened nothing.
- A DeBank wallet whose snapshot kept deviating was retried without end and stalled the wallets behind it.

### Security
- `serde_json` 1.0.157 and `lettre` 0.11.26 (RUSTSEC-2026-0649, -0650, -0659, -0665 to -0669).

## [0.5.1] - 2026-12-05

### Fixed
- The transaction list on Expenses (Breakdown and Trends) loads more rows as you scroll. Before, it stopped after the first 25 in the selected range.
- When a later page of transactions fails to load, on Expenses or Transactions, the rows already shown stay and the button becomes "Couldn't load more — retry". Before, on Transactions, the list went empty.

## [0.5.0] - 2026-12-05

### Added
- **Split transactions.** A posted transaction can be split by hand into two or more parts that sum to its amount, each with its own category, merchant name, notes, tags, and hidden flag. Parts replace the original in lists, spending, budgets, cash flow, and category and tag counts; unsplitting removes the parts and returns the original to Review. When the bank later changes the original's amount, the server adds, adjusts, or removes one Remainder part; date, account, and description changes are copied to the parts. Sorting by date keeps a split's parts together. A split original cannot be updated and a single part cannot be deleted; bulk update skips originals and bulk delete skips parts. Pending transactions cannot be split. CSV export lists parts with a new last column, `split_of` (the original's external id). API: `splitTransaction` and `unsplitTransaction` (`write:transactions`), `Transaction.splitParent`, `Transaction.splitParts`, `Transaction.isSplitRemainder`. MCP: `split_transaction` and `unsplit_transaction` (the latter requires `confirm: true`); `list_transactions` rows carry `splitParentId` and `isSplitRemainder`, and `get_transaction` on an original returns `splitParts`. Migrations 0010 and 0011 add the split columns on `transactions` and replace two indexes.
- **Split rules.** A rule can carry a split template in place of a category: fixed and percent lines plus one remainder line, each with a category and optional merchant name, note, tags, and hidden flag. A matching posted transaction that is unreviewed and not yet split is split at sync; a pending match waits in Review and is split when it posts. This includes unreviewed transactions that existed before the rule, at their next sync. Split rules cannot be applied retroactively, and CSV import never splits. A transaction that was unsplit is never split by a rule again. Deleting a category used by a template line deletes the rule. API: `Rule.split`, `split` on `CreateRuleInput` and `UpdateRuleInput`, `RuleSplitLine`, `RuleSplitAllocation`. MCP: `list_rules` returns the template and `create_rule` accepts it. Migration 0012 adds the `rule_split_lines` and `rule_split_line_tags` tables and two columns on `transactions`.
- **Plaid: share more accounts on Update login.** The update flow now lets you select additional accounts at an institution that is already linked (Plaid ignores this for OAuth institutions that show their own account selection). Balances refresh right after the update instead of at the next daily sync.

### Changed
- **DeBank wallet sync cross-checks its answers.** DeBank's API sometimes returns another address's data. Each request is now repeated until two answers agree (three for an empty answer), with a 5 second pause between attempts and at most 8 attempts; a wallet whose answers never agree gets no snapshot and is retried later. A wallet sync takes about a minute where it took a few seconds.
- A rule needs a merchant or original-name pattern before the form will submit; the server already required one.
- Transaction details stay open on the Transactions page when an edit moves the row out of the current filter.

### Fixed
- The daily balance sync no longer dies until restart when a Plaid security has several holding rows and none is the aggregate.
- An `Authorization` header with a scheme and no token returns 401 instead of panicking the request.
- Net worth history no longer panics when a sampled time falls in an hour that daylight saving repeats or skips.
- `transactions(last:, before:)` and `transactions(first:, before:)` honor the cursor; before, they ignored it.
- The web app recognises the Uncategorized category on real data. Since 0.3.1, Review offered Approve on uncategorized rows (and "Approve all" included them), Categories offered Delete on Uncategorized, and it lacked its grey tint.
- After Select all on a list longer than its loaded pages, a row edit could empty the list to "No transactions"; a refetched later page could render above the first.

### Security
- `jsonwebtoken` 12 moves to the patched `curve25519-dalek` (RUSTSEC-2026-0620); `react-router` 8.5.3 and `vite` 6.4.6 clear the `npm audit` high findings.

## [0.4.0] - 2026-11-28

### Added
- **Experimental settings.** A new `experimental` configuration section holds instance-wide switches for features still in development, `taxes` and `creditCardsExtended`, all off by default. Admins toggle them at Settings › Experimental (or through `updateConfiguration`); any signed-in user can read them through `Query.experimentalConfiguration`. A switch that is off hides the feature in the web app and withholds its MCP tools; GraphQL, scopes, and stored data are unaffected. Before downgrading to a build without this section, run `DELETE FROM configurations WHERE section = 'EXPERIMENTAL';`.
- **Taxes (experimental, off by default).** Per-owner federal + state estimate for a tax year from manually entered pay stubs, dividends, and line items (interest, other wages, capital gains, estimated payments). 2026 federal and California rate tables are compiled into the server for Single, Married Filing Jointly, Married Filing Separately, and Head of Household; California is the only supported state, its 2026 table uses the 2025 FTB figures, and head of household uses the single-filer brackets for now (noted in `StateTaxRates.note`). A married profile can name the owner it files with; a Married Filing Jointly pair gets one joint estimate over both owners' sources. The estimate caps Social Security at the wage base per person across pay stubs, applies the foreign tax credit and the California exemption credit, and adds payroll HSA contributions back to California AGI. Sources are edited inline on the desktop Taxes page; mobile is read-only. API: `Query.taxEstimate`, `Query.taxProfiles`, `Query.taxRates`, `setTaxProfile` / `deleteTaxProfile`, and create/update/delete for pay stubs, dividends and items, behind the new `read:taxes` / `write:taxes` scopes. MCP: `tax_estimate`, `list_tax_profiles`, `tax_rates`, `set_tax_profile`, the create/update tools per entry type, and `delete_tax_entry`. Migrations 0007–0009 add the `tax_profiles`, `tax_pay_stubs`, `tax_dividends`, and `tax_items` tables.
- **Credit card details (experimental, off by default).** CREDIT accounts can record a credit limit, annual fee, annual fee date, and a business-card flag; a daily job rolls past annual fee dates forward a year on open cards. API: `Account.details` (a union with `CreditCardDetails`), `creditCard` on `UpdateAccountInput` and `CreateManualAccountInput`, and `Query.creditCardStats`. MCP: a new `credit_card_stats` tool and `creditCard` on the account tools. Migration 0005 adds the `credit_card_details` table and the two account date columns below.
- **Opened and closed dates on accounts** (not gated), from the desktop account editor or the mobile account sheet: `Account.openedAt`, `Account.closedAt`. MCP `list_accounts` now returns mask, institution name, and the two dates.
- **LLM categorizer health.** `Query.llmCategorizationStatus` (`read:settings`) reports whether the last categorization run succeeded. When it failed, the web app shows an amber marker on Settings and AI Integration and a warning in the LLM Categorization card. The server sends one small request to the model on startup and after each LLM settings save, so a broken endpoint is noticed before any transaction needs it.
- **MCP snapshot tools.** `list_snapshots` (`read:wealth`), and `update_snapshot_holdings`, `delete_snapshot_holdings`, `copy_snapshot`, `delete_snapshot` (`write:wealth`; the destructive three require `confirm: true`) inspect and repair one account's snapshot for one day. Dates are household-timezone days, as in the UI.

### Changed
- Escape closes the topmost dismissible dialog everywhere in the web app.
- Editing a past snapshot on a manual account no longer overwrites later days whose value-only holdings were given a different value.
- An unparseable LLM response fails the run instead of being skipped, and Ollama error messages no longer include the host.

### Fixed
- Passkey registration and sign-in work again when Tallyo is served on a non-default port (for example `https://tallyo.example.com:8443`). Since 0.3.0 the server dropped the port from WebAuthn RP origins, whether derived from the issuer URL or set under Settings › Security › Passkeys, so the browser's origin never matched. Before upgrading, check that any RP origin set under Passkeys (or, when none is set, the issuer URL) names the port the browser actually uses: a wrong port was ignored until now, and after the upgrade it makes passkey registration and sign-in fail. Existing passkeys stay valid. Thanks to @vivekrathod for the fix in #11.
- Transactions no longer stay hidden while the LLM endpoint is down. A failed categorization run releases every staged transaction with the category sync gave it; uncategorized ones land in Review. They are not re-sent to the LLM after recovery unless Reprocess is run.
- A snapshot edit that races a sync now fails with "no snapshot for the account on that date" instead of merging its lines into the new snapshot.

## [0.3.8] - 2026-10-20

### Security
- **Root certificate update.** `webpki-roots` 1.0.10 and `rustls-webpki` 0.103.16 (RUSTSEC-2026-0381, RUSTSEC-2026-0382): the bundled Mozilla root store no longer trusts the distrusted emSign intermediates, so every outbound TLS connection the server makes (Plaid, SimpleFIN, price feeds, SMTP, LLM providers) rejects certificates chained through them. No other changes.

## [0.3.7] - 2026-10-17

### Security
- **Login hardening.** Browser login sessions are bound to the starting browser with an `HttpOnly` cookie and expire after two minutes (extended to the 10-minute code window once a sign-in email is sent), so email codes and magic links must be used in the same browser that began the sign-in; invite links bind the first browser that opens them. Sign-out revokes the refresh-token chain (`POST /auth/logout`), role changes revoke the user's tokens, refresh chains expire after 30 days, Google sign-in requires a verified email, email sign-in requires an SMTP host, rate limits are now per client address, repeated wrong `X-API-Key` values are throttled, and SimpleFIN setup tokens may only point at `bridge.simplefin.org`. Migration 0006 adds `login_sessions.browser_binding`, `oauth_refresh_tokens.first_issued_at`, and `oauth_clients.last_used_at`.

## [0.3.6] - 2026-10-04

### Added
- **LLM categorizer settings.** Settings › Configuration › LLM Categorization gains batch size, thinking, temperature, max output tokens, and request timeout, plus a Test connection button that lists the models the Ollama server serves. Responses are constrained with a JSON schema instead of parsed leniently. API: the new fields on `OllamaProviderConfiguration` and `Query.ollamaModels`. Existing configuration keeps today's defaults.
- Arrow keys move a highlight through the category picker's filtered list, and Enter selects it.
- On phones, holdings in a snapshot on the account Valuation tab are edited by tapping a line; tapping elsewhere or Enter saves, with a 6-second Undo.

### Changed
- The LLM categorizer can now pick income and transfer categories, not only expenses, and its examples include past income and transfer labels.
- The LLM categorizer falls back to the raw transaction name when the merchant name is blank, and finds similar reviewed examples by the first word of the merchant name (so `Google`, `GOOGLE *Storage`, and `Google Play` share history). A migration replaces the old merchant-name index with one on that key.

### Fixed
- Plaid balance sync classifies accounts by their stored type instead of Plaid's. A cash-management account held as INVESTMENT (for example Morgan Stanley CashPlus) was written as a cash-only snapshot every day, replacing its holdings; net worth totals were unaffected, but the position showed as cash. Existing snapshots are not rewritten.
- Plaid item health is recorded on every sync failure, so a connection that needs a re-link (`ITEM_LOGIN_REQUIRED`) is flagged in the UI instead of silently failing. A transaction with a null category no longer fails the whole sync page.
- Renaming a Plaid or SimpleFIN account survives the next sync and re-link; the account mask is backfilled once and then kept.
- The LLM structured-output schema no longer lists category id 0 twice, which some OpenAI-compatible servers rejected.

## [0.3.5] - 2026-09-29

### Fixed
- A SimpleFIN connection no longer fails as a whole when one account or holding reports a non-USD currency. USD accounts sync as before, including holdings such as ETH whose market value SimpleFIN reports in the account's currency, so those holdings are recorded as assets rather than dropped or recounted as cash. Accounts whose own currency is not USD are skipped, and the connection's health note lists them until a later sync finds none. Thanks to @vivekrathod for the report and initial fix in #4.

## [0.3.4] - 2026-09-28

### Fixed
- The tab strip in the desktop account detail and asset edit dialogs no longer shows a stray vertical scrollbar in browsers with classic scrollbars. The active tab underline now renders as a solid 2px line over the strip's rule.
- The snapshot history list in account details highlights the selected date as a single-choice row instead of showing a checkbox per date. The same selected-row highlight applies to the net worth, cash flow, and asset filter pickers.

## [0.3.3] - 2026-09-28

### Changed
- **Mobile form sheets.** Every remaining form popup on phones is now a bottom sheet, completing the mobile sheet work from 0.3.2: the asset editor (Info · Tracking tabs), category groups and categories (Info · Plaid tabs), budgets, tags, new transactions, rules (Filters · Changes tabs), bulk edit and bulk delete, manual accounts, sync settings, crypto wallet, home, and connection linking, new assets, balance review, Plaid credentials, and passkeys. Desktop is unchanged. No API or database changes.
- Destructive actions inside mobile sheets (delete transaction, account, budget line, rule, tag, category, Plaid credential; remove connection, wallet, or property) use one full-width tinted button at the bottom of the sheet with a two-tap confirm that resets after 4 seconds, replacing the assorted red text rows, header buttons, and native confirm dialogs.

## [0.3.2] - 2026-09-26

### Changed
- **Mobile detail sheets.** On phones, every popup is now a bottom sheet: transaction details (edits staged and saved in one step, Hidden/Recurring toggles, merchant link, delete), account details with Info and Valuation tabs (12-month sparkline, snapshots grouped by month, rows that expand in place), net worth holding details, recurring charge details, budget line details, row action menus, the add-account chooser, the Transactions "+ Create" menu, and the Expenses sort and Settings timezone pickers. Desktop is unchanged. No API or database changes.
- Mobile sheets dismiss with a swipe down on the handle, in addition to the close button, backdrop tap, and Escape.

## [0.3.1] - 2026-09-22

### Changed
- **UI revamp.** Every page of the web app is redesigned on a new design system: semantic color tokens with matching light and dark palettes (Settings › General › Appearance: Light, Dark, or System), shared primitives (buttons, cards, tabs, chips, grids, charts), and dedicated desktop and mobile layouts for Net Worth, Transactions, Cash Flow, Expenses, Portfolio, Budgets, Review, Recurring, Accounts, Settings, and the setup wizard. No API or database changes.

## [0.3.0] - 2026-09-20

The server is rewritten in Rust (axum, async-graphql, sqlx, rmcp). The web app, the GraphQL API, the 26 MCP tools, the configuration UI, and the SQLite database are unchanged. You get one static binary and a smaller image.

### Upgrading from 0.2.x

**Plaintext database** (no `DB_ENCRYPTION_KEY`): pull the new image or binary and start it. Migrations run automatically. Nothing else to do.

**Encrypted database:** 0.2.x encrypted with the adiantum VFS; 0.3.0 uses SQLCipher and cannot open the old file. Convert once, with the server stopped:

1. Decrypt with the last 0.2.x binary: `DB_PATH=/data/tallyo.db DB_ENCRYPTION_KEY=$KEY ./tallyo-0.2.1 --backup-plain-data` writes `/data/tallyo.plain.db`. Without an extracted binary: `docker run --rm --user "$(id -u):$(id -g)" -v /data:/data -e DB_PATH=/data/tallyo.db -e DB_ENCRYPTION_KEY="$KEY" ghcr.io/orlandoc01/tallyo:0.2.1 --backup-plain-data`.
2. Move the adiantum file aside and put the plaintext copy at `DB_PATH`.
3. Encrypt with the new binary: `DB_PATH=/data/tallyo.db DB_ENCRYPTION_KEY=$KEY ./tallyo --encrypt-db`. The original is kept as `tallyo.db.bak`.
4. Start 0.3.0 with the same `DB_PATH` and key.

The full runbook with a restore drill is in `server-rs/README.md` under "Converting an adiantum database to SQLCipher". Every intermediate file is a plaintext copy of your secrets; keep them on the same volume and shred them once the drill passes.

**Release artifacts changed.** Binaries are published for Linux amd64 and arm64 only; macOS and Windows archives are no longer built. SBOM files are no longer attached; `checksums.txt` remains.

### Added
- **Net Worth as of any date.** Click a point on the history chart to focus that day: the rest of the series dims, the URL gains `?focus_date=YYYY-MM-DD`, and the breakdown donut and details table re-render as of that day behind a "Breakdown as of …" banner with a "Show current" button. The hero card and account sidebar stay live. API: `NetWorthInput.asOfDate`.
- **Rules search.** A search box on the Rules page (`?q=`) and `RulesInput.search` in the API filter rules by merchant name, merchant pattern, and original pattern through an FTS5 index. The MCP `list_rules` tool takes the same filter.
- `--encrypt-db`: one-shot conversion of a plaintext database at `DB_PATH` into SQLCipher, keeping the original as `<DB_PATH>.bak`.

### Fixed
- **Duplicate Plaid dividends.** Chase and Fidelity re-issue a dividend the day after it posts under a new Plaid id, and the old one disappears from Plaid's response. Investment sync now removes stored rows that Plaid no longer returns inside the re-fetched window.
- **LLM categorization with Ollama.** Responses wrapped as `{"transactions": [...]}` failed to parse and every batch reported zero categorized. Any array-valued wrapper key is accepted.
- **Transaction filters.** An explicit `false` on `isReviewed`, `isRecurring`, `isPending`, or `isHidden` now filters; it used to mean "no filter".
- Fresh installs seed the USD asset, balance-sync schedules, and retention sweeps that the initial-data migration was meant to create.
- An empty master password is no longer treated as set by the disable-all-auth check.

### Changed
Parity with 0.2.x was verified against a copy of a production database, the full frontend test suite, and MCP flows. Differences you may notice:

- Free-text validation messages come from the Rust libraries (for example serde's ``missing field `datetimeRange` `` instead of `datetimeRange is required`). Error codes, GraphQL response shapes, and MCP tool schemas are unchanged.
- A failing non-null root field is omitted from `data` instead of nulling the whole response.
- `/query` accepts GET and POST only; other methods answer 405. `/index.html` is served directly instead of redirecting to `/`.
- CSV export no longer quotes fields with a leading space.
- Token lifetimes accept the same `15m` / `168h` strings; the docs no longer call them Go durations.
- Email is sent with lettre over SMTP with plain authentication and TLS.

### Removed
- The startup Plaid institution logo backfill.

### Internal
- Rust 1.97.1, Node 24, npm 11. Static musl binaries built with cargo-zigbuild; thin LTO release profile.
- SQL is generated by sqlc with the public `sqlc-gen-rust` plugin; GraphQL types and resolver traits are generated from `schema/*.graphql`.
- CI: cargo audit replaces govulncheck, CodeQL analyses Rust, Dependabot tracks the Cargo lockfiles. Server line coverage is 91.9% under cargo-llvm-cov.

## [0.2.1] - 2026-08-29

### Added
- Live demo at orlandoc01.github.io/tallyo: the SPA served statically with a mock API in a service worker, deployed from GitHub Actions on every release.

### Changed
- Destructive buttons are outlined red; solid red is reserved for the final confirm step.
- Modal sub-cards, Rules page layout, and Add Connection provider cards polished.
- Docker image tags carry no `v` prefix (`0.2.1`, `0.2`, `latest`); install docs pin a release tag.

## [0.2.0] - 2026-08-28

### Changed
- Authorization settings apply live; saving no longer exits the server. The setup wizard's restart step is gone.
- OAuth routes are always mounted and gated per request, so enabling the first provider needs no restart.
- Unified page headers, buttons, segmented controls, and a single dark-mode palette.
- Net Worth shows a relative last-sync time; pending transaction amounts render in italics.
- Built with Go 1.27.

### Security
- SimpleFIN setup-token and access URLs must be HTTPS and may not point at loopback or link-local addresses.
- WebAuthn login rejects a replayed `finish`; rate limiting also covers `/consent` and the Google auth routes.
- Fixed a data race between WebAuthn configuration commits and request handling.

### Performance
- SQLite runs `synchronous=NORMAL` under WAL.
- Historical net-worth series use binary search for snapshot forward-fill.

## [0.1.1] - 2026-08-22

### Changed
- Dependency refresh across Go, web, CI actions, and the busybox bootstrap stage. No functional changes.

### Fixed
- CodeQL Go analysis (autobuild) and gitleaks fixture allowlisting.

## [0.1.0] - 2026-08-22

First public release.

[Unreleased]: https://github.com/orlandoc01/tallyo/compare/v0.6.1...HEAD
[0.6.1]: https://github.com/orlandoc01/tallyo/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/orlandoc01/tallyo/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/orlandoc01/tallyo/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/orlandoc01/tallyo/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/orlandoc01/tallyo/compare/v0.3.8...v0.4.0
[0.3.8]: https://github.com/orlandoc01/tallyo/compare/v0.3.7...v0.3.8
[0.3.7]: https://github.com/orlandoc01/tallyo/compare/v0.3.6...v0.3.7
[0.3.6]: https://github.com/orlandoc01/tallyo/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/orlandoc01/tallyo/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/orlandoc01/tallyo/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/orlandoc01/tallyo/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/orlandoc01/tallyo/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/orlandoc01/tallyo/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/orlandoc01/tallyo/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/orlandoc01/tallyo/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/orlandoc01/tallyo/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/orlandoc01/tallyo/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/orlandoc01/tallyo/releases/tag/v0.1.0
