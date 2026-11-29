import clsx from 'clsx'

const dotSizeClass = { sm: 'h-2 w-2', md: 'h-2.5 w-2.5' } as const

// Decorative: the enclosing link or button carries the attentionLabel.
export function AttentionBadge({ className, title }: { className?: string; title: string }) {
  return (
    <span
      aria-hidden
      className={clsx('inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[var(--tint-amber-text)] text-[11px] font-bold leading-none text-surface', className)}
      title={title}
    >
      !
    </span>
  )
}

export function AttentionDot({ className, size = 'sm' }: { className?: string; size?: keyof typeof dotSizeClass }) {
  return <span aria-hidden className={clsx('rounded-full bg-[var(--tint-amber-text)] ring-2 ring-surface', dotSizeClass[size], className)} data-testid="attention-dot" />
}
