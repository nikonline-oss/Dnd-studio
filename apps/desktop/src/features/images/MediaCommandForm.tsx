import type { TFunction } from 'i18next';
import type { AssetDto, Library, LibraryFolderDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { ErrorText } from '@/shared/ui/ErrorText';
import type { MediaEdit } from './mediaFolderTypes';
import type { MediaFolderCommands } from './useMediaFolderCommands';

interface Props extends Pick<
  MediaFolderCommands,
  'name' | 'setName' | 'destination' | 'setDestination' | 'setEdit' | 'save'
> {
  edit: MediaEdit;
  library: Library;
  folders: LibraryFolderDto[];
  assets: AssetDto[];
  excluded: Set<string>;
  folderPath: (id: string) => string;
  submit: Pick<ReturnType<typeof useSubmitIntent>, 'isPending' | 'error'>;
  t: TFunction;
}

export function MediaCommandForm({
  edit,
  name,
  setName,
  destination,
  setDestination,
  setEdit,
  save,
  library,
  folders,
  assets,
  excluded,
  folderPath,
  submit,
  t,
}: Props) {
  return (
    <form
      role={edit.kind === 'delete' ? 'alertdialog' : 'dialog'}
      aria-label={t('media.fileCommands', { defaultValue: 'Library commands' })}
      className="confirm-bar"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !submit.isPending) setEdit(null);
      }}
    >
      {edit.kind === 'rename' || edit.kind === 'create' || edit.kind === 'createPlaylist' ? (
        <label>
          {t('media.itemName', { defaultValue: 'Name' })}
          <input
            autoFocus
            required
            maxLength={255}
            aria-label={t('media.itemName', { defaultValue: 'Name' })}
            value={name}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </label>
      ) : edit.kind === 'move' ? (
        <label>
          {t('media.moveTo', { defaultValue: 'Move to folder…' })}
          <select
            autoFocus
            value={destination}
            onChange={(event) => {
              setDestination(event.target.value);
            }}
          >
            <option value="">{t('library.root')}</option>
            {folders
              .filter((f) => f.library === library && !excluded.has(f.id))
              .map((f) => (
                <option key={f.id} value={f.id}>
                  {folderPath(f.id)}
                </option>
              ))}
          </select>
        </label>
      ) : edit.target && 'playlist' in edit.target ? (
        <p>{t('playlists.confirmDelete', { name: edit.target.playlist.name })}</p>
      ) : edit.target && 'folder' in edit.target ? (
        <p>
          {t('library.confirmDeleteFolder', {
            name: edit.target.folder.name,
            count: assets.filter((a) => a.folder_id && excluded.has(a.folder_id)).length,
          })}
        </p>
      ) : null}
      <ErrorText error={submit.error} />
      <div className="confirm-actions">
        <button
          type="submit"
          disabled={
            submit.isPending ||
            ((edit.kind === 'create' || edit.kind === 'createPlaylist' || edit.kind === 'rename') &&
              !name.trim())
          }
        >
          {edit.kind === 'delete' ? t('journal.delete') : t('media.save', { defaultValue: 'Save' })}
        </button>
        <button
          type="button"
          autoFocus={edit.kind === 'delete'}
          disabled={submit.isPending}
          onClick={() => {
            setEdit(null);
          }}
        >
          {t('journal.cancel')}
        </button>
      </div>
    </form>
  );
}
