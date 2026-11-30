/** Mirrors the serde output of `src-tauri/src/domain/pages/model.rs`. Rust `None` is an absent key. */
export type PageKind = 'page' | 'database';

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
