import { createDatabase, createPage } from '@/domain/pages/apis/pages';
import type { DamdaEditor } from '@/domain/pages/components/editorSchema';
import type { AppError } from '@/shared/api/common.dto';
import Icon from '@/shared/components/icon/Icon';
import type { Dict } from '@/shared/i18n';
import { defaultDatabase } from '@/utils/database';

import { insertOrUpdateBlockForSlashMenu } from '@blocknote/core';
import type { DefaultReactSuggestionItem } from '@blocknote/react';

interface SlashContext {
  editor: DamdaEditor;
  t: Dict;
  /** The page being edited: new subpages are created under it. */
  page: { id: string; workspaceId: string };
  /** A subpage was created; the caller refreshes the page list. */
  onPageCreated: () => void;
  /** Something a slash item started failed. */
  onError: (error: AppError) => void;
}

/** Slash-menu entries for the blocks this app adds to BlockNote's own. */
export function damdaSlashItems({
  editor,
  t,
  page,
  onPageCreated,
  onError,
}: SlashContext): DefaultReactSuggestionItem[] {
  const group = t.editor.blocksGroup;

  return [
    {
      title: t.editor.callout,
      aliases: ['callout', 'note', '콜아웃', '강조'],
      group,
      icon: <Icon name="callout" size={18} />,
      onItemClick: () => insertOrUpdateBlockForSlashMenu(editor, { type: 'callout' }),
    },
    {
      title: t.editor.toc,
      aliases: ['toc', 'contents', 'outline', '목차'],
      group,
      icon: <Icon name="outline" size={18} />,
      onItemClick: () => insertOrUpdateBlockForSlashMenu(editor, { type: 'toc' }),
    },
    {
      title: t.editor.subPage,
      aliases: ['page', 'subpage', '페이지', '하위'],
      group,
      icon: <Icon name="page" size={18} />,
      onItemClick: () => {
        void createPage({ workspaceId: page.workspaceId, parentId: page.id })
          .then((child) => {
            insertOrUpdateBlockForSlashMenu(editor, { type: 'subPage', props: { pageId: child.id } });
            onPageCreated();
          })
          .catch(onError);
      },
    },
    {
      title: t.database.new,
      aliases: ['database', 'table', 'board', 'db', '데이터베이스', '표', '보드'],
      group,
      icon: <Icon name="database" size={18} />,
      onItemClick: () => {
        void createDatabase({
          workspaceId: page.workspaceId,
          parentId: page.id,
          database: defaultDatabase(
            { title: t.database.titleProperty, tags: t.database.tagsProperty, view: t.database.views.table },
            () => crypto.randomUUID(),
          ),
        })
          .then((database) => {
            insertOrUpdateBlockForSlashMenu(editor, { type: 'database', props: { pageId: database.id } });
            onPageCreated();
          })
          .catch(onError);
      },
    },
    {
      title: t.editor.bookmark,
      aliases: ['bookmark', 'link', 'url', '북마크', '링크'],
      group,
      icon: <Icon name="link" size={18} />,
      onItemClick: () => insertOrUpdateBlockForSlashMenu(editor, { type: 'bookmark' }),
    },
  ];
}
