import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import type { LibraryRow } from './tree';
import { rowItem } from './libraryItems';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';

export function libraryKeyboard(
  tree: LibraryTree,
  commands: LibraryCommands,
  rows: LibraryRow[],
  currentIndex: number,
) {
  const { model, current, setSelected, toggleRow, isGm } = tree;
  const { busy, canRename, setRenaming, confirmationFor, setConfirm, openItem } = commands;
  const onKeyDown = (event: ReactKeyboardEvent<HTMLUListElement>) => {
    // Navigation belongs to the tree itself (aria-activedescendant). A key pressed in an in-row
    // control — the actions menu, a rename input, a checkbox — is that control's to handle;
    // stealing Enter there opened the *selected* row and swallowed the button's click.
    if (event.target !== event.currentTarget) return;
    const row = rows[currentIndex];
    const go = (index: number) => {
      const target = rows[index];
      const item = target ? rowItem(target) : null;
      if (item) setSelected(item);
    };
    switch (event.key) {
      case 'ArrowDown':
        go(currentIndex < 0 ? 0 : Math.min(rows.length - 1, currentIndex + 1));
        break;
      case 'ArrowUp':
        go(currentIndex < 0 ? 0 : Math.max(0, currentIndex - 1));
        break;
      case 'Home':
        go(0);
        break;
      case 'End':
        go(rows.length - 1);
        break;
      case 'ArrowRight':
        if (row?.kind !== 'journalFolder' && row?.kind !== 'libraryFolder') return;
        if (!row.expanded) toggleRow(row);
        else go(currentIndex + 1);
        break;
      case 'ArrowLeft': {
        if ((row?.kind === 'journalFolder' || row?.kind === 'libraryFolder') && row.expanded) {
          toggleRow(row);
          break;
        }
        if (row?.kind === 'journalFolder' && row.folder.parent) {
          setSelected({ kind: 'journalFolder', id: row.folder.parent });
        } else if (row?.kind === 'libraryFolder' && row.folder.parent) {
          setSelected({ kind: 'libraryFolder', id: row.folder.parent });
        } else if (row?.kind === 'entry' && row.entry.folder_id) {
          setSelected({ kind: 'journalFolder', id: row.entry.folder_id });
        } else if (row?.kind === 'asset') {
          const folder = model.assetById.get(row.asset.id)?.folder_id;
          if (folder) setSelected({ kind: 'libraryFolder', id: folder });
        }
        break;
      }
      case 'Enter':
      case ' ': {
        if (row?.kind === 'journalFolder' || row?.kind === 'libraryFolder') {
          setSelected(rowItem(row));
          toggleRow(row);
        } else {
          const item = row ? rowItem(row) : null;
          if (!item) return;
          setSelected(item);
          openItem(item);
        }
        break;
      }
      case 'F2':
        if (!current || currentIndex < 0 || !canRename(current) || busy) return;
        setRenaming(current);
        break;
      case 'Delete': {
        if (!isGm || busy || !current || currentIndex < 0) return;
        const target = confirmationFor(current);
        if (target) setConfirm(target);
        break;
      }
      default:
        return;
    }
    event.preventDefault();
  };

  return onKeyDown;
}
