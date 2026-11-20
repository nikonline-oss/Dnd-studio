import { useTranslation } from 'react-i18next';
import { IconButton } from '@/shared/ui/IconButton';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';

export function LibraryToolbar({
  tree,
  commands,
}: {
  tree: LibraryTree;
  commands: LibraryCommands;
}) {
  const { t } = useTranslation();
  const { query, setQuery, isGm, canImport, journalTarget, libraryTarget, collapseAll } = tree;
  const {
    busy,
    pending,
    importing,
    startCreate,
    startLibraryFolder,
    startPlaylist,
    importImages,
    importAudio,
  } = commands;
  return (
    <div className="library-explorer-toolbar">
      <input
        type="search"
        aria-label={t('picker.search')}
        placeholder={t('picker.search')}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
        }}
      />
      {isGm && (
        <>
          <IconButton
            icon="filePlus"
            label={t('journal.add')}
            onClick={() => {
              startCreate('entry', journalTarget);
            }}
            disabled={busy}
          />
          <IconButton
            icon="table"
            label={t('journal.addTable')}
            onClick={() => {
              startCreate('table', journalTarget);
            }}
            disabled={busy}
          />
          <IconButton
            icon="folderPlus"
            label={t('journal.addFolder')}
            onClick={() => {
              startCreate('journalFolder', journalTarget);
            }}
            disabled={busy}
          />
          <IconButton
            icon="folderPlus"
            label={t('library.addFolder')}
            onClick={() => {
              startLibraryFolder(libraryTarget.library, libraryTarget.parent);
            }}
            disabled={busy}
          />
          <IconButton
            icon="playlist"
            label={t('playlists.new')}
            onClick={startPlaylist}
            disabled={busy || pending !== null}
          />
        </>
      )}
      {canImport && (
        <>
          <IconButton
            icon="image"
            label={t('images.import')}
            onClick={() => {
              importImages.mutate();
            }}
            disabled={importing}
          />
          <IconButton
            icon="music"
            label={t('audio.import')}
            onClick={() => {
              importAudio.mutate();
            }}
            disabled={importing}
          />
        </>
      )}
      <IconButton icon="collapse" label={t('journal.collapseAll')} onClick={collapseAll} />
    </div>
  );
}
