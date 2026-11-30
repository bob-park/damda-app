import type { LinkPreview } from '@/domain/bookmarks/apis/bookmarks.dto';
import call from '@/shared/api';

/** Title, description and icon of a web page. Resolves with the URL alone when it cannot be read. */
export async function fetchLinkPreview(url: string) {
  return call<LinkPreview>('fetch_link_preview', { url });
}
