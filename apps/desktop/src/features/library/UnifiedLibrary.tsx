import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { ContextMenu } from '@/shared/ui/ContextMenu';
import { ErrorText } from '@/shared/ui/ErrorText';
import { NAV_ROW_HEIGHT, VirtualList } from '@/shared/ui/VirtualList';
import type { LibraryRow as Row } from './tree';
import { rowItem, rowKey, sameItem } from './libraryItems';
import { useLibraryTree } from './useLibraryTree';
import { useLibraryCommands } from './useLibraryCommands';
import { useLibraryDragDrop } from './useLibraryDragDrop';
import { useLibraryMenu } from './useLibraryMenu';
import { useLibraryPreview } from './useLibraryPreview';
import { libraryKeyboard } from './libraryKeyboard';
import { LibraryToolbar } from './LibraryToolbar';
import { LibraryRow } from './LibraryRow';
import { LibraryDialogs } from './LibraryDialogs';

/** Compose the campaign navigator; behavior and rendering live in focused library modules. */
export function UnifiedLibrary() {
  const { t } = useTranslation();
  const tree = useLibraryTree();
  const commands = useLibraryCommands(tree);
  const drag = useLibraryDragDrop(tree, commands);
  const menus = useLibraryMenu(tree, commands);
  const preview = useLibraryPreview();
  const { model, expanded, query, current, treeId, treeRef } = tree;
  const { pending } = commands;
  const rows = useMemo(
    () => model.rows(expanded, pending, query),
    [model, expanded, pending, query],
  );
  const currentIndex = rows.findIndex((row) => sameItem(rowItem(row), current));
  const pendingIndex = rows.findIndex((row) => row.kind === 'new');
  const activeRow = currentIndex >= 0 ? rows[currentIndex] : undefined;
  const activeDescendant = activeRow ? `${treeId}-${rowKey(activeRow)}` : undefined;
  const onKeyDown = libraryKeyboard(tree, commands, rows, currentIndex);
  return (
    <section className="library-explorer" aria-label={t('library.tree')}>
      <LibraryToolbar tree={tree} commands={commands} />
      <div
        className="library-tree-root"
        data-drop={drag.dropKey === 'root'}
        onDragOver={(event) => {
          drag.onRowDragOver(event, null, 'root');
        }}
        onDragLeave={(event) => {
          drag.onDragLeave(event, 'root');
        }}
        onDrop={(event) => {
          drag.onRowDrop(event, null);
        }}
        onContextMenu={(event) => {
          if ((event.target as HTMLElement).closest('.nav-row')) return;
          menus.openMenu(event, null);
        }}
      >
        <VirtualList<Row>
          items={rows}
          rowHeight={NAV_ROW_HEIGHT}
          getKey={rowKey}
          renderRow={(row) => (
            <LibraryRow
              row={row}
              tree={tree}
              commands={commands}
              drag={drag}
              menus={menus}
              preview={preview}
            />
          )}
          scrollToIndex={pendingIndex >= 0 ? pendingIndex : currentIndex}
          label={t('library.tree')}
          listProps={{
            ref: treeRef,
            role: 'tree',
            tabIndex: 0,
            'aria-activedescendant': activeDescendant,
            onKeyDown,
          }}
        />
        {rows.length === 0 && (
          <p className="nav-empty">{query.trim() ? t('picker.nothing') : t('library.empty')}</p>
        )}
      </div>
      {menus.menu && (
        <ContextMenu
          x={menus.menu.x}
          y={menus.menu.y}
          label={menus.menu.item ? menus.menuName(menus.menu.item) : t('library.tree')}
          items={menus.menuItems(menus.menu.item)}
          onClose={() => {
            menus.setMenu(null);
          }}
        />
      )}
      <LibraryDialogs tree={tree} commands={commands} />
      <ErrorText error={commands.error} />
      {preview.ui}
    </section>
  );
}
