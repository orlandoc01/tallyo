import { ExternalLink } from 'lucide-react'
import { useRef } from 'react'
import { Button } from '../common/Button'
import { FormError, RequiredMark, TextAreaField, TextField } from '../common/FormControls'
import type { useCoinbaseKeyFields } from './useCoinbaseKeyFields'

const READ_ONLY_CLASS = '[&[readonly]]:cursor-default [&[readonly]]:text-text-muted'
const INSTRUCTIONS_URL = 'https://docs.cdp.coinbase.com/coinbase-app/introduction/get-started#creating-api-keys'

export function CoinbaseKeyFields({ fields }: { fields: ReturnType<typeof useCoinbaseKeyFields> }) {
  const fileInputRef = useRef<HTMLInputElement>(null)

  return (
    <>
      <p className="text-[13px] text-text-3">
        <a className="inline-flex items-center gap-1 font-medium text-accent hover:text-accent-hover" href={INSTRUCTIONS_URL} rel="noreferrer" target="_blank">
          Create a Coinbase API key
          <ExternalLink aria-hidden className="h-3 w-3" />
        </a>
        {' '}with View permission only. ECDSA is the signature algorithm Coinbase documents for this API; Ed25519 keys are accepted here, but Coinbase may refuse them.
      </p>

      <div>
        <div className="flex items-center gap-2">
          <Button onClick={() => fileInputRef.current?.click()} type="button" variant="secondary">Upload key file</Button>
          {fields.filledFromFile ? <Button onClick={fields.clear} type="button" variant="ghost">Clear key</Button> : null}
        </div>
        <input
          accept=".json,application/json"
          aria-label="Key file"
          className="hidden"
          onChange={(event) => {
            const file = event.target.files?.[0]
            event.target.value = ''
            if (file) void fields.loadFile(file)
          }}
          ref={fileInputRef}
          type="file"
        />
        <p className="mt-2 text-xs text-text-muted">The file is read in this browser and is never uploaded. You can also paste the two values below.</p>
      </div>

      {fields.fileError ? <FormError role="alert">{fields.fileError}</FormError> : null}

      <TextField
        autoComplete="off"
        controlClassName={READ_ONLY_CLASS}
        label="API key name"
        labelSuffix={<RequiredMark />}
        mono
        onChange={fields.setKeyName}
        placeholder="organizations/…/apiKeys/… or a key ID"
        readOnly={fields.filledFromFile}
        required
        spellCheck={false}
        type="text"
        value={fields.keyName}
      />

      <TextAreaField
        autoComplete="off"
        controlClassName={READ_ONLY_CLASS}
        label="Private key"
        labelSuffix={<RequiredMark />}
        minHeight="min-h-28"
        mono
        onChange={fields.setPrivateKey}
        placeholder="-----BEGIN EC PRIVATE KEY----- or a base64 Ed25519 key"
        readOnly={fields.filledFromFile}
        required
        spellCheck={false}
        value={fields.privateKey}
      />
    </>
  )
}
