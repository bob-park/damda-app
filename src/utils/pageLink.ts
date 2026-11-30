const UUID = '[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}';
const PAGE_LINK = new RegExp(`^damda://page/(${UUID})$`);
const EXTERNAL = /^(https?:\/\/|mailto:)/i;

/** A link to another page of the app, as stored in page content. */
export const pageLink = (id: string) => `damda://page/${id}`;

/** The page id of a page link, or undefined. */
export function parsePageLink(href: string): string | undefined {
  return PAGE_LINK.exec(href)?.[1];
}

export type LinkTarget = { kind: 'page'; id: string } | { kind: 'external'; url: string } | { kind: 'blocked' };

/**
 * What clicking a link may do. Only web and mail links leave the app; everything else
 * (file:, javascript:, data:, other apps' schemes) is ignored.
 */
export function linkTarget(href: string): LinkTarget {
  const id = parsePageLink(href);

  if (id) {
    return { kind: 'page', id };
  }

  return EXTERNAL.test(href) ? { kind: 'external', url: href } : { kind: 'blocked' };
}
