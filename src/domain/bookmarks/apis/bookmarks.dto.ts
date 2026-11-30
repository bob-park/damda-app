/** Mirrors `LinkPreview` in src-tauri/src/domain/bookmarks/mod.rs. Missing parts are absent keys. */
export interface LinkPreview {
  url: string;
  title?: string;
  description?: string;
  icon?: string;
}
