import { useMutation } from 'urql'
import { afterEach, describe, vi } from 'vitest'

import { usePermissions } from '../../hooks/usePermissions'
import { itHandlesConfigTabQueryStates } from '../../test/permissions'
import { ExperimentalTab } from './ExperimentalTab'

vi.mock('../../hooks/useConfiguration', () => ({
  useConfiguration: vi.fn(),
}))

vi.mock('../../hooks/usePermissions', async () => (await import('../../test/permissions')).allowAllPermissions())

vi.mock('../../auth/useAuth', () => ({
  useAuth: () => ({ refreshGeneralConfiguration: vi.fn() }),
}))

vi.mock('urql', async () => (await import('../../test/urql')).mockUrql({ useMutation: vi.fn() }))

describe('ExperimentalTab query states', () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  itHandlesConfigTabQueryStates(() => <ExperimentalTab />, 'failed', usePermissions, useMutation)
})
