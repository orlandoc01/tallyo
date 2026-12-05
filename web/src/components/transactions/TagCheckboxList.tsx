import type { Tag } from '../../types/graphql'
import { checkboxClass } from '../common/FormControls'

export function TagCheckboxList({ onChange, selectedIds, tags }: { onChange: (tagIds: string[]) => void; selectedIds: string[]; tags: Tag[] }) {
  function toggleTag(tagId: string) {
    onChange(selectedIds.includes(tagId) ? selectedIds.filter((id) => id !== tagId) : [...selectedIds, tagId])
  }

  return (
    <div className="mt-1 max-h-36 overflow-auto rounded-md border border-border p-1.5">
      {tags.length ? tags.map((tag) => (
        <label className="flex h-8 cursor-pointer items-center gap-2 rounded-[5px] px-2 text-[13px] text-text-1 hover:bg-raised" key={tag.id}>
          <input checked={selectedIds.includes(tag.id)} className={`${checkboxClass} h-4 w-4`} onChange={() => toggleTag(tag.id)} type="checkbox" />
          <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: tag.color }} />
          {tag.name}
        </label>
      )) : <div className="px-2 py-1 text-[13px] text-text-muted">No tags yet.</div>}
    </div>
  )
}
