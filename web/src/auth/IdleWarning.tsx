import { DialogButtonRow } from '../components/common/Button'
import { useModalLayer } from '../hooks/useModalLayer'

export function IdleWarning({ onLogout, onStay }: { onLogout: () => void; onStay: () => void }) {
  // Not dismissible, but it sits above any open Modal and must keep Escape from closing that one.
  useModalLayer()
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4">
      <section aria-modal="true" className="w-full max-w-sm rounded-2xl bg-surface p-6 shadow-2xl" role="dialog">
        <h2 className="text-lg font-bold text-text-1">Still there?</h2>
        <p className="mt-2 text-sm leading-6 text-text-2">You will be signed out in about a minute because of inactivity.</p>
        <DialogButtonRow onPrimary={onStay} onSecondary={onLogout} primaryLabel="Stay signed in" secondaryLabel="Sign out now" />
      </section>
    </div>
  )
}
