import clsx from 'clsx'

// `reveal` dims the button until its `group` ancestor is hovered or the button is focused.
export function RemoveButton({ className, disabled = false, label, onClick, reveal = false }: { className?: string; disabled?: boolean; label: string; onClick: () => void; reveal?: boolean }) {
  return (
    <button aria-label={label} className={clsx('inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded text-text-muted hover:bg-raised hover:text-text-1 disabled:cursor-not-allowed disabled:opacity-50', reveal && 'opacity-55 focus-visible:opacity-100 group-hover:enabled:opacity-100', className)} disabled={disabled} onClick={onClick} type="button">×</button>
  )
}
