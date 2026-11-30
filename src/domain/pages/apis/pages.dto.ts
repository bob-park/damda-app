/** Mirrors the serde output of `src-tauri/src/domain/pages/model.rs`. Rust `None` is an absent key. */
/** A newer app version may write a kind this one does not know; it arrives as is. */
export type PageKind = 'page' | 'database' | (string & {});

export interface PageMeta {
  id: string;
  parentId?: string;
  title: string;
  icon?: string;
  kind: PageKind;
  position: number;
  createdAt: number;
  updatedAt: number;
  trashedAt?: number;
}

export interface Page extends PageMeta {
  content: unknown[];
}
