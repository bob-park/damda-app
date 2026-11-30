import type { Tag } from '@/domain/tags/apis/tags.dto';
import { tagStyle } from '@/utils/tagColors';

/** A tag as a small colored pill. Renders a button when `onClick` is given. */
export default function TagChip({ tag, onClick, label }: { tag: Tag; onClick?: () => void; label?: string }) {
  const className = 'inline-flex h-[22px] max-w-40 shrink-0 items-center rounded-md px-1.5 text-[12px]';
  const text = <span className="truncate">{tag.name}</span>;

  return onClick ? (
    <button
      type="button"
      aria-label={label}
      title={label ?? tag.name}
      style={tagStyle(tag.color)}
      className={`${className} cursor-pointer`}
      onClick={onClick}
    >
      {text}
    </button>
  ) : (
    <span title={tag.name} style={tagStyle(tag.color)} className={className}>
      {text}
    </span>
  );
}
