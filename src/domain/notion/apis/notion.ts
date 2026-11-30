import type { NotionRoot } from '@/domain/notion/apis/notion.dto';
import call from '@/shared/api';

/** The pages and databases the token can reach. The token is sent with each call, never stored. */
export async function listNotionRoots(token: string) {
  return call<NotionRoot[]>('notion_roots', { token });
}

export interface ImportRequest {
  token: string;
  workspaceId: string;
  roots: NotionRoot[];
  /** Also replace pages changed in Damda since they were imported. */
  overwriteEdited: boolean;
}

/** Starts the import. Progress and the result arrive as `import://progress` / `import://done`. */
export async function startNotionImport(request: ImportRequest) {
  return call<void>('notion_import', { ...request });
}

export async function cancelNotionImport() {
  return call<void>('notion_cancel');
}
