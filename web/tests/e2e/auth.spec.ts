import { expect, test } from '@playwright/test'

const STATIC_RESOURCE_TYPES = new Set(['document', 'script', 'stylesheet', 'image', 'font', 'manifest'])

const AUTH_CONFIG = {
  master_password_status: 'ENABLED',
  email_auth_enabled: true,
  google_auth_enabled: true,
  webauthn_enabled: false,
  disable_all_auth: false,
  setup_complete: true,
  scopes: [],
}

// A service worker's requests bypass page.route.
test.use({ serviceWorkers: 'block' })

test('loads the built client and shows the signed-out screen', async ({ page, baseURL }) => {
  const unstubbedRequests: string[] = []
  await page.route('**/*', (route) => {
    const request = route.request()
    const url = new URL(request.url())
    if (url.pathname === '/auth/config') return route.fulfill({ json: AUTH_CONFIG })
    if (url.origin === baseURL && STATIC_RESOURCE_TYPES.has(request.resourceType())) return route.continue()
    unstubbedRequests.push(`${request.method()} ${request.url()}`)
    return route.abort()
  })

  await page.goto('/')

  await expect.soft(page.getByRole('heading', { level: 1, name: 'Tallyo' })).toBeVisible()
  for (const name of ['Sign in with Google', 'Sign in with email', 'Sign in with Master Password']) {
    await expect.soft(page.getByRole('button', { name })).toBeVisible()
  }
  expect(unstubbedRequests).toEqual([])
})
