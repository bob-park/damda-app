import type { PageMeta } from '@/domain/pages/apis/pages.dto';

export interface TreeNode {
  page: PageMeta;
  children: TreeNode[];
  depth: number;
}

/** Ids of `id`'s ancestors, nearest first. Stops if it meets a cycle. */
export function ancestorIds(pages: PageMeta[], id: string): string[] {
  const byId = new Map(pages.map((page) => [page.id, page]));
  const out: string[] = [];

  let parentId = byId.get(id)?.parentId;

  while (parentId && parentId !== id && !out.includes(parentId) && byId.has(parentId)) {
    out.push(parentId);
    parentId = byId.get(parentId)?.parentId;
  }

  return out;
}

/**
 * Children sorted by position. A page whose parent is absent from `pages` becomes a root,
 * and so does every page on a parent cycle, so nothing ever disappears from the tree.
 * The rows of a database (its child pages, and whatever is under them) are left out.
 */
export function buildTree(pages: PageMeta[]): TreeNode[] {
  const byId = new Map(pages.map((page) => [page.id, page]));
  const childrenOf = new Map<string, PageMeta[]>();
  const roots: PageMeta[] = [];

  const isOnCycle = (page: PageMeta) => {
    const seen = new Set<string>();
    let parentId = page.parentId;

    while (parentId && byId.has(parentId) && !seen.has(parentId)) {
      if (parentId === page.id) {
        return true;
      }

      seen.add(parentId);
      parentId = byId.get(parentId)?.parentId;
    }

    return false;
  };

  for (const page of pages) {
    // A database's children are its rows: they are opened from its views, not from the tree.
    if (page.parentId && byId.get(page.parentId)?.kind === 'database') {
      continue;
    }

    if (!page.parentId || !byId.has(page.parentId) || isOnCycle(page)) {
      roots.push(page);
    } else {
      childrenOf.set(page.parentId, [...(childrenOf.get(page.parentId) ?? []), page]);
    }
  }

  const toNodes = (list: PageMeta[], depth: number): TreeNode[] =>
    [...list]
      .sort((a, b) => a.position - b.position)
      .map((page) => ({ page, depth, children: toNodes(childrenOf.get(page.id) ?? [], depth + 1) }));

  return toNodes(roots, 0);
}

export function displayTitle(title: string, untitled: string): string {
  return title.trim() ? title : untitled;
}

/** The rows a tree shows: every node whose ancestors are all expanded, in display order. */
export function visibleRows(tree: TreeNode[], expanded: Set<string>): TreeNode[] {
  return tree.flatMap((node) => [node, ...(expanded.has(node.page.id) ? visibleRows(node.children, expanded) : [])]);
}

export type MoveAction = 'up' | 'down' | 'indent' | 'outdent';
export type DropZone = 'before' | 'after' | 'inside';

/** Arguments of `move_page`: the new parent (none = top level) and the sibling to sit before (none = last). */
export interface MoveTarget {
  parentId?: string;
  beforeId?: string;
}

interface Level {
  siblings: TreeNode[];
  index: number;
}

/** The sibling lists from the top level down to `id`, as displayed (an orphan counts as top level). */
function findPath(nodes: TreeNode[], id: string): Level[] | undefined {
  for (const [index, node] of nodes.entries()) {
    if (node.page.id === id) {
      return [{ siblings: nodes, index }];
    }

    const rest = findPath(node.children, id);

    if (rest) {
      return [{ siblings: nodes, index }, ...rest];
    }
  }

  return undefined;
}

const idAt = (level: Level | undefined, offset = 0) => level?.siblings[level.index + offset]?.page.id;

/** Where a keyboard move puts `id`, or undefined when the move is impossible. */
export function moveTarget(pages: PageMeta[], id: string, action: MoveAction): MoveTarget | undefined {
  const path = findPath(buildTree(pages), id);
  const level = path?.at(-1);

  if (!path || !level) {
    return undefined;
  }

  const parent = path.at(-2);
  const isFirst = level.index === 0;
  const isLast = level.index === level.siblings.length - 1;

  switch (action) {
    case 'up':
      return isFirst ? undefined : { parentId: idAt(parent), beforeId: idAt(level, -1) };
    case 'down':
      return isLast ? undefined : { parentId: idAt(parent), beforeId: idAt(level, 2) };
    case 'indent':
      // Under a database a page becomes one of its rows and leaves the tree: not a move.
      return isFirst || level.siblings[level.index - 1].page.kind === 'database'
        ? undefined
        : { parentId: idAt(level, -1), beforeId: undefined };
    case 'outdent':
      return parent ? { parentId: idAt(path.at(-3)), beforeId: idAt(parent, 1) } : undefined;
  }
}

/** Where dropping `draggedId` on a zone of the `targetId` row puts it. */
export function dropTarget(
  pages: PageMeta[],
  draggedId: string,
  targetId: string,
  zone: DropZone,
): MoveTarget | undefined {
  const path = findPath(buildTree(pages), targetId);
  const level = path?.at(-1);

  if (!path || !level || draggedId === targetId) {
    return undefined;
  }

  if (zone === 'inside') {
    // See `moveTarget`: a database takes rows, not pages from the tree.
    return level.siblings[level.index].page.kind === 'database'
      ? undefined
      : { parentId: targetId, beforeId: undefined };
  }

  const parentId = idAt(path.at(-2));

  if (zone === 'before') {
    return { parentId, beforeId: targetId };
  }

  // The server drops the dragged page from the sibling list first, so it can't be the anchor.
  const next = level.siblings.slice(level.index + 1).find((node) => node.page.id !== draggedId);

  return { parentId, beforeId: next?.page.id };
}
