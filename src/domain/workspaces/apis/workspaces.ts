import type { Workspace } from '@/domain/workspaces/apis/workspaces.dto';
import call from '@/shared/api';

export async function listWorkspaces() {
  return call<Workspace[]>('list_workspaces');
}

export async function createWorkspace(name: string) {
  return call<Workspace>('create_workspace', { name });
}

export async function renameWorkspace({ id, name }: { id: string; name: string }) {
  return call<Workspace>('rename_workspace', { id, name });
}

export async function deleteWorkspace(id: string) {
  return call<void>('delete_workspace', { id });
}
