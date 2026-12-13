import clsx from 'clsx'
import type { ButtonHTMLAttributes } from 'react'

export function ActionMenuItem({ children, className, destructive = false, hint, type = 'button', ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { destructive?: boolean; hint?: string }) {
  return (
    <button {...props} className={clsx('flex w-full rounded-[5px] px-2 text-left text-[13px] hover:bg-hover', hint ? 'flex-col py-1.5' : 'h-[34px] items-center', destructive ? 'text-negative' : 'text-text-1', className)} type={type}>
      {children}
      {hint ? <span className="text-xs text-text-muted">{hint}</span> : null}
    </button>
  )
}
