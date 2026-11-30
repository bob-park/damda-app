/** Mirrors `Workspace` in src-tauri/src/domain/workspaces/model.rs. Rust `None` is an absent key. */
export interface Workspace {
  id: string;
  name: string;
  icon?: string;
  position: number;
  createdAt: number;
}
