import { Button } from '../common/Button'

export function TaxFormActions({ error, hint, onCancel, saving, valid }: {
  error: string | null
  hint?: string
  onCancel: () => void
  saving: boolean
  valid: boolean
}) {
  const message = error ? { text: error, className: 'text-xs text-negative' } : hint ? { text: hint, className: 'text-xs text-text-muted' } : null
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button disabled={!valid || saving} size="sm" type="submit">{saving ? 'Adding…' : 'Add'}</Button>
      <Button onClick={onCancel} size="sm" variant="secondary">Cancel</Button>
      {message ? <span className={message.className}>{message.text}</span> : null}
    </div>
  )
}
