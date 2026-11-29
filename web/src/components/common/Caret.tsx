import clsx from 'clsx'

export function Caret({ open }: { open: boolean }) {
  return <span aria-hidden className={clsx('inline-block w-2.5 shrink-0 text-[10px] leading-none text-text-muted transition-transform duration-150', open && 'rotate-90')}>▶</span>
}
