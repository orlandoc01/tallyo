import clsx from 'clsx'
import { ChevronDown } from 'lucide-react'
import { useId } from 'react'
import type { Category } from '../../types/graphql'
import { CategoryTag } from '../common/Tag'

export function SheetCategoryTrigger({ category, className, expanded, label, onToggle, tone = 'default' }: {
  category: Category | undefined
  className?: string
  expanded: boolean
  label: string
  onToggle: () => void
  tone?: 'default' | 'warning'
}) {
  const labelId = useId()
  const valueId = useId()
  return (
    <button
      aria-expanded={expanded}
      aria-labelledby={`${labelId} ${valueId}`}
      className={clsx('flex h-10 touch-manipulation items-center justify-between gap-2 rounded-md border bg-bg px-3 text-left text-[13px]', tone === 'warning' ? 'border-[var(--tint-amber-border)]' : 'border-border-strong', className)}
      onClick={onToggle}
      type="button"
    >
      <span className="sr-only" id={labelId}>{label}</span>
      <span className="min-w-0" id={valueId}>{category ? <CategoryTag category={category} /> : <span className="text-text-faint">Choose category</span>}</span>
      <ChevronDown aria-hidden className={clsx('h-3.5 w-3.5 shrink-0 text-text-muted transition-transform', expanded && 'rotate-180')} />
    </button>
  )
}
