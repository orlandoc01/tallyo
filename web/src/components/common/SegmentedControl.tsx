import clsx from 'clsx'
import type { ReactNode } from 'react'

const SEGMENT_HEIGHT_CLASS = { sm: 'h-7 text-xs', md: 'h-9 text-[13px] lg:h-8', lg: 'h-10 text-[13px]' } as const

interface SegmentedControlOption<T extends string> {
  ariaLabel?: string
  iconOnly?: boolean
  label: ReactNode
  title?: string
  value: T
}

export function SegmentedControl<T extends string>({
  ariaLabel,
  busy = false,
  disabled = false,
  fullWidth = false,
  options,
  semantics = 'radio',
  size = 'md',
  value,
  onChange,
}: {
  ariaLabel: string
  /** Looks disabled and ignores clicks, but stays focusable so keyboard focus survives a save. */
  busy?: boolean
  disabled?: boolean
  fullWidth?: boolean | 'always'
  options: ReadonlyArray<SegmentedControlOption<T>>
  semantics?: 'radio' | 'tab'
  size?: keyof typeof SEGMENT_HEIGHT_CLASS
  value: T
  onChange: (value: T) => void
}) {
  const tabs = semantics === 'tab'
  return (
    <div aria-label={ariaLabel} className={clsx('inline-flex shrink-0 overflow-hidden rounded-md border border-border-strong', fullWidth === 'always' ? 'w-full' : fullWidth && 'w-full lg:w-auto')} role={tabs ? 'tablist' : 'radiogroup'}>
      {options.map((option) => (
        <button
          aria-checked={tabs ? undefined : value === option.value}
          aria-disabled={busy || undefined}
          aria-label={option.ariaLabel}
          aria-selected={tabs ? value === option.value : undefined}
          className={clsx(
            'inline-flex flex-1 items-center justify-center gap-2 border-l border-border-strong font-medium transition first:border-l-0 disabled:cursor-not-allowed disabled:opacity-50 aria-disabled:cursor-not-allowed aria-disabled:opacity-50',
            fullWidth !== 'always' && 'lg:flex-none',
            SEGMENT_HEIGHT_CLASS[size],
            option.iconOnly ? (size === 'sm' ? 'w-7 px-0' : 'w-10 px-0 lg:w-8') : size === 'sm' ? 'px-2.5' : 'px-3',
            value === option.value ? 'bg-border-strong text-text-1' : 'bg-raised text-text-muted hover:text-text-1',
          )}
          disabled={disabled}
          key={option.value}
          onClick={() => { if (!busy) onChange(option.value) }}
          role={tabs ? 'tab' : 'radio'}
          title={option.title}
          type="button"
        >
          {option.label}
        </button>
      ))}
    </div>
  )
}
