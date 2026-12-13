import type { ReactNode, Ref } from 'react'
import { RemoveButton } from '../common/RemoveButton'
import type { RuleRowKey } from './useRuleFormFields'

export const ruleHintClass = 'text-xs text-text-3'

export function RuleFieldRow({ below, children, label, remove, row }: {
  below?: ReactNode
  children: ReactNode
  label: string
  remove?: { label: string; onClick: () => void }
  row?: RuleRowKey
}) {
  return (
    <div className="grid items-center gap-x-2.5 gap-y-1.5 [grid-template-columns:104px_minmax(0,1fr)_24px]" data-rule-row={row}>
      <span aria-hidden className="text-[13px] text-text-2">{label}</span>
      <div className="min-w-0">{children}</div>
      {remove ? <RemoveButton className="justify-self-center" label={remove.label} onClick={remove.onClick} /> : null}
      {below ? <div className={`col-start-2 ${ruleHintClass}`}>{below}</div> : null}
    </div>
  )
}

export function RuleColumn({ children, className, ref, title }: { children: ReactNode; className?: string; ref?: Ref<HTMLDivElement>; title: string }) {
  return (
    <div className={className} ref={ref}>
      <h3 className="text-[11px] font-medium uppercase tracking-[0.6px] text-text-muted">{title}</h3>
      <div className="mt-3 space-y-2.5">{children}</div>
    </div>
  )
}
