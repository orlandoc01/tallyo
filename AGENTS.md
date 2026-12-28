# AGENTS.md

This repository contains two independently documented subsystems:

- **`server-rs/`** — Rust `tallyo` binary: GraphQL API, OAuth 2.1, Plaid/SimpleFIN/crypto sync loops, MCP, embedded SPA.
  See [server-rs/AGENTS.md](server-rs/AGENTS.md) and [server-rs/README.md](server-rs/README.md).
- **`web/`** — React/TypeScript SPA + PWA frontend.
  See [web/AGENTS.md](web/AGENTS.md) and [web/README.md](web/README.md).

**`schema/`** at the repository root houses the shared GraphQL schema — the API contract source of truth, split by domain:

- base.graphql — scalars, directives, `Node` interface, shared primitives
- transactions.graphql — transactions, categories, rules, tags, spending, cash flow, recurring
- accounts.graphql — accounts, connections (Plaid / SimpleFIN / EVM wallets / Coinbase), owners, link flow
- wealth.graphql — assets, holdings, snapshots, net worth, manual holdings/liabilities, wealth-owned Account extensions
- budgets.graphql — budgets and budget reports
- credit_cards.graphql — per-owner credit card statistics (open cards per institution, limits, upcoming annual fees)
- taxes.graphql — per-owner tax profiles, manual pay stubs / dividends / line items / itemized deductions, rate tables, and the computed estimate
- portfolio.graphql — portfolio analysis views (composition, Morningstar category/group, sectors)
- admin.graphql — users, roles, runtime configuration

**`Dockerfile`** at the repository root packages binaries staged by the release workflow.

Runtime general settings for disabling transaction or wealth tracking affect both subsystems: the web app hides matching routes, and the server skips the matching background pollers.

The runtime `experimental` settings (`taxes`, `creditCardsExtended`, `coinbase`, `openaiCompatible`; instance-wide, off by default) also affect both subsystems: the web app hides the feature's UI, and the MCP server withholds its tools and the `creditCard` account fields. They are visibility switches, not access control: GraphQL resolvers, scopes, and stored data stay live when a flag is off.

## Code Comments

Don't write doc comments that restate what a function's name or body already
says — a private helper with a self-explanatory name (`normalizeEmail`) needs
none. Comment only non-obvious constraints the code can't express.

## Environment Setup

Each subsystem may pin a specific Node.js version. Before running `web/` commands, verify `node --version` matches `web/.nvmrc`. If it doesn't, prefix all `web/` commands with `mise exec --` (e.g. `mise exec -- npm run test:coverage`) so mise picks up the pinned version from `web/mise.toml` without requiring shell re-activation.

For Rust enum string conversions, prefer existing `strum` derives such as `EnumString` and `IntoStaticStr` over custom `parse` or `as_str` implementations.
