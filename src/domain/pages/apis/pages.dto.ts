/** Mirrors the serde output of `src-tauri/src/domain/pages/model.rs`. Rust `None` is an absent key. */
/** A newer app version may write a kind this one does not know; it arrives as is. */
export type PageKind = 'page' | 'database' | (string & {});

export interface PageMeta {
  id: string;
  workspaceId: string;
  parentId?: string;
  title: string;
  icon?: string;
  kind: PageKind;
  position: number;
  createdAt: number;
  updatedAt: number;
  trashedAt?: number;
  /** File name of one of this page's attachments. */
  cover?: string;
  /** Tag ids, in the order they were added. */
  tags: string[];
  /** A row's property values (property id → value); empty for other pages. */
  properties: Record<string, unknown>;
}

export interface Page extends PageMeta {
  content: unknown[];
  /** Only on a database page: its definition, read with `readDatabase` (src/utils/database.ts). */
  database?: unknown;
}
