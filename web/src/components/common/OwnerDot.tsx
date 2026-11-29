import clsx from 'clsx'
import { ownerBadgeClassName } from '../../utils/colors'

const sizeClass = { 16: 'h-4 w-4 text-[9px]', 18: 'h-[18px] w-[18px] text-[9px]', 20: 'h-5 w-5 text-[10px]' } as const

export function OwnerDot({ name, size = 20, title }: { name: string; size?: keyof typeof sizeClass; title?: string }) {
  return <span {...(title ? { role: 'img', 'aria-label': title, title } : { 'aria-hidden': true })} className={clsx('inline-flex shrink-0 items-center justify-center rounded-full font-bold text-white', sizeClass[size], ownerBadgeClassName(name))}>{name.charAt(0).toUpperCase()}</span>
}
