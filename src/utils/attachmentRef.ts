const UUID = '[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}';
const REF = new RegExp(`^attachment://(${UUID})/(${UUID}\\.[a-z0-9]{1,8})$`);

/**
 * What page content stores for an attached file: the page it belongs to and the stored file
 * name. Never an absolute path, so the notes folder can move (to iCloud, to another Mac).
 */
export const toRef = (pageId: string, file: string) => `attachment://${pageId}/${file}`;

/** The parts of an attachment reference, or undefined for any other URL. */
export function parseRef(url: string): { pageId: string; file: string } | undefined {
  const match = REF.exec(url);

  return match ? { pageId: match[1], file: match[2] } : undefined;
}
