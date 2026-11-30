/** Mirrors `Tag` in src-tauri/src/domain/tags/model.rs. */
export interface Tag {
  id: string;
  name: string;
  /** A color name; see `src/utils/tagColors.ts`. */
  color: string;
  position: number;
}
