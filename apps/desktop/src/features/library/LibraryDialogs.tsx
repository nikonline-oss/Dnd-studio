import { useTranslation } from 'react-i18next';
import type { FolderTarget } from './tree';
import type { Confirmation } from './libraryItems';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';

export function LibraryDialogs({
  tree,
  commands,
}: {
  tree: LibraryTree;
  commands: LibraryCommands;
}) {
  const { t } = useTranslation();
  const { model, treeRef } = tree;
  const {
    confirm,
    setConfirm,
    busy,
    remove,
    moving,
    setMoving,
    moveFolder,
    setMoveFolder,
    moveItem,
  } = commands;
  const confirmMessage = (target: Confirmation): string => {
    if (target.kind === 'libraryFolder') {
      return t('library.confirmDeleteFolder', {
        name: target.folder.name,
        count: model.libraryContents(target.folder.id).assets,
      });
    }
    if (target.kind === 'playlist') {
      return t('playlists.confirmDelete', { name: target.playlist.name });
    }
    const { item } = target;
    if (item.kind === 'entry') {
      return t('journal.confirmDeleteEntry', {
        title: model.entryById.get(item.id)?.title ?? '',
      });
    }
    const name = model.journalFolders.get(item.id)?.name ?? '';
    const { entries, folders } = model.journalContents(item.id);
    return entries === 0 && folders === 0
      ? t('journal.confirmDeleteEmptyFolder', { name })
      : t('journal.confirmDeleteFolder', { name, entries, folders });
  };

  const confirmDetails = (target: Confirmation): string | null => {
    if (target.kind !== 'libraryFolder') return null;
    const { folders } = model.libraryContents(target.folder.id);
    return folders > 0 ? t('library.confirmDeleteFolderDetails', { folders }) : null;
  };

  const details = confirm ? confirmDetails(confirm) : null;
  return (
    <>
      {confirm && (
        <div
          className="confirm-bar"
          role="alertdialog"
          aria-label={t('journal.delete')}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              setConfirm(null);
              treeRef.current?.focus();
            }
          }}
        >
          <p>{confirmMessage(confirm)}</p>
          {details !== null && <p>{details}</p>}
          <div className="confirm-actions">
            <button
              type="button"
              className="confirm-delete"
              disabled={busy}
              autoFocus
              onClick={() => {
                remove(confirm);
              }}
            >
              {t('journal.delete')}
            </button>
            <button
              type="button"
              onClick={() => {
                setConfirm(null);
                treeRef.current?.focus();
              }}
            >
              {t('journal.cancel')}
            </button>
          </div>
        </div>
      )}
      {moving && (
        <form
          className="confirm-bar"
          role="dialog"
          aria-label={t('context.moveTo')}
          onKeyDown={(event) => {
            if (event.key === 'Escape') setMoving(null);
          }}
          onSubmit={(event) => {
            event.preventDefault();
            if (!busy) {
              const target: FolderTarget | null = moveFolder
                ? { kind: 'journal', id: moveFolder }
                : null;
              moveItem(moving, target);
              setMoving(null);
            }
          }}
        >
          <label>
            {t('journal.destination')}
            <select
              value={moveFolder}
              onChange={(event) => {
                setMoveFolder(event.target.value);
              }}
              disabled={busy}
            >
              <option value="">{t('journal.root')}</option>
              {[...model.journalFolders.values()]
                .filter(
                  (folder) =>
                    moving.kind !== 'journalFolder' || !model.isInsideJournal(folder.id, moving.id),
                )
                .map((folder) => (
                  <option key={folder.id} value={folder.id}>
                    {model
                      .journalPath(folder.id)
                      .map((id) => model.journalFolders.get(id)?.name)
                      .join(' / ')}
                  </option>
                ))}
            </select>
          </label>
          <button type="submit" disabled={busy}>
            {t('context.move')}
          </button>
          <button
            type="button"
            onClick={() => {
              setMoving(null);
            }}
          >
            {t('journal.cancel')}
          </button>
        </form>
      )}
    </>
  );
}
