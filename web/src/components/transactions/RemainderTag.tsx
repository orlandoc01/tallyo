import { Tag } from '../common/Tag'

export function RemainderTag({ needsCategory }: { needsCategory: boolean }) {
  return <Tag className="shrink-0" tint={needsCategory ? 'amber' : 'gray'}>Remainder</Tag>
}
