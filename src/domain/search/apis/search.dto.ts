import type { PageMeta } from '@/domain/pages/apis/pages.dto';

/** Mirrors `SearchHit` in src-tauri/src/domain/search/mod.rs. */
export interface SearchHit {
  page: PageMeta;
  /** Body text around the first match; empty when only the title matched. */
  snippet: string;
}
