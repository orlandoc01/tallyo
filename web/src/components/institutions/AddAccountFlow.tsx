import { useState } from 'react'
import { Link } from 'react-router'
import { usePlaidCredentials } from '../../hooks/useEntityQueries'
import { Button } from '../common/Button'
import { ErrorState } from '../common/ErrorState'
import { FormError } from '../common/FormControls'
import { CenteredSpinner, LoadingSpinner } from '../common/LoadingSpinner'
import { CredentialPicker } from './CredentialPicker'
import { OwnerSelectField } from './OwnerSelectField'
import { useLinkOwners } from './useLinkOwners'

export function PlaidConnectionForm({
  isLinking,
  linkError,
  onClose,
  onStartLink,
}: {
  isLinking: boolean
  linkError: string | null
  onClose: () => void
  onStartLink: (credentialId: number, ownerId: string) => void
}) {
  const { credentials, fetching: credentialsFetching, error: credentialsError } = usePlaidCredentials()
  const { owners, ownersFetching, ownersError, canCreateOwner, selectedOwner, setSelectedOwner, handleOwnerCreated } = useLinkOwners()
  const [selectedCredentialId, setSelectedCredentialId] = useState<number | null>(null)
  const selectedCredential = credentials.length === 1
    ? credentials[0]
    : credentials.find((credential) => credential.id === selectedCredentialId) ?? null

  const isFetching = credentialsFetching || ownersFetching
  const error = credentialsError || ownersError
  const canStart = selectedCredential && selectedOwner && !isLinking
  const noPlaidCredentials = !credentialsFetching && !credentialsError && credentials.length === 0
  const noOwnersReadOnly = !isFetching && !error && owners.length === 0 && !canCreateOwner

  return (
    <>
      {isLinking ? (
        <CenteredSpinner />
      ) : noPlaidCredentials ? (
        <div className="mt-6 rounded-2xl border border-border bg-surface-2 px-4 py-3 text-sm text-text-2">
          Please configure a Plaid Credential in{' '}
          <Link className="font-semibold text-brand-600 hover:text-brand-800" to="/settings/connections?provider=plaid">
            settings
          </Link>
          .
        </div>
      ) : (
        <div className="mt-6 space-y-5">
          {isFetching ? <LoadingSpinner label="Loading link options" /> : null}
          {error ? <ErrorState message="Could not load Plaid credentials or owners." /> : null}
          {noOwnersReadOnly ? <ErrorState message="No owners exist. An admin must create an owner before linking an account." /> : null}

          {!isFetching && !error && credentials.length > 1 ? (
            <CredentialPicker credentials={credentials} onSelect={(credential) => setSelectedCredentialId(credential.id)} selectedId={selectedCredential?.id} />
          ) : null}

          {!isFetching && !error && credentials.length === 1 ? (
            <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3 text-sm text-text-2">
              Using {credentials[0].label || credentials[0].clientId} for this connection.
            </div>
          ) : null}

          {!credentialsFetching && !credentialsError ? (
            <OwnerSelectField
              canCreateOwner={canCreateOwner}
              owners={owners}
              ownersError={ownersError}
              ownersFetching={ownersFetching}
              selectedOwner={selectedOwner}
              setSelectedOwner={setSelectedOwner}
              onOwnerCreated={handleOwnerCreated}
            />
          ) : null}

          {linkError ? <FormError role="alert">{linkError}</FormError> : null}
        </div>
      )}

      <div className="mt-6 flex justify-end gap-3">
        <Button onClick={onClose} type="button" variant="secondary">Cancel</Button>
        {noPlaidCredentials ? null : (
          <Button disabled={!canStart || noOwnersReadOnly} onClick={() => selectedCredential && onStartLink(selectedCredential.id, selectedOwner)} type="button">
            {isLinking ? 'Opening Plaid...' : 'Continue to Plaid'}
          </Button>
        )}
      </div>
    </>
  )
}
