import { invalidateRoot, invalidateRoots, invalidateRootVariants, TAX_ROOTS, type MutationUpdater, type MutationUpdaters } from './shared'

const adminMutationRoots = {
  createOwner: 'owners',
  addUser: 'users',
  removeUser: 'users',
  updateUser: 'users',
} as const

const invalidatesRoot = (fieldName: string): MutationUpdater => (_result, _args, cache) => invalidateRoot(cache, fieldName)

export const adminMutationUpdaters: MutationUpdaters = {
  ...Object.fromEntries(Object.entries(adminMutationRoots).map(([mutationName, fieldName]) => [mutationName, invalidatesRoot(fieldName)])),
  // The server un-pairs the deleted owner's filing partner, but deleteOwner returns only a Boolean.
  updateConfiguration: (_result, _args, cache) => invalidateRoots(cache, 'configuration', 'llmCategorizationStatus'),
  deleteOwner: (_result, _args, cache) => {
    invalidateRoot(cache, 'owners')
    invalidateRootVariants(cache, ...TAX_ROOTS)
  },
}
