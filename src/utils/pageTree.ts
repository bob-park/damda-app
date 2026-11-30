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
