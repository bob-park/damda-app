import type { PageMeta } from '@/domain/pages/apis/pages.dto';

/** Mirrors `SearchHit` in src-tauri/src/domain/search/mod.rs. */
export interface SearchHit {
  page: PageMeta;
  /** Body text around the first match; empty when only the title matched. */
  snippet: string;
}

/** A tag of the workspace's database rows: a multi-select option name. Mirrors `search::RowTag`. */
export interface RowTag {
  name: string;
  /** A color name; see `src/utils/tagColors.ts`. */
  color: string;
}
