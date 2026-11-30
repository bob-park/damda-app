export interface OutlineItem {
  id: string;
  level: 1 | 2 | 3;
  text: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** Plain text of BlockNote inline content: a string, or text and link runs. */
function inlineText(content: unknown): string {
  if (typeof content === 'string') {
    return content;
  }

  if (!Array.isArray(content)) {
    return '';
  }

  return content
    .map((run) => {
      if (!isRecord(run)) {
        return '';
      }

      return typeof run.text === 'string' ? run.text : inlineText(run.content);
    })
    .join('');
}

/** Heading blocks in document order, including ones nested in toggles and columns. */
export function buildOutline(blocks: unknown[]): OutlineItem[] {
  const out: OutlineItem[] = [];

  for (const block of blocks) {
    if (!isRecord(block)) {
      continue;
    }

    const level = isRecord(block.props) ? block.props.level : undefined;
    const text = inlineText(block.content).trim();

    if (
      block.type === 'heading' &&
      typeof block.id === 'string' &&
      (level === 1 || level === 2 || level === 3) &&
      text
    ) {
      out.push({ id: block.id, level, text });
    }

    if (Array.isArray(block.children)) {
      out.push(...buildOutline(block.children));
    }
  }

  return out;
}
