import { useTranslation } from 'react-i18next';
import { useCampaign, useSubmitIntent, useSnapshotSelect } from '@/shared/game/useGame';
import type { Library } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { ContextMenu } from '@/shared/ui/ContextMenu';
import { useMediaFolderMenu, mediaFolderMenuItems } from './useMediaFolderMenu';
import { useMediaFolderCommands } from './useMediaFolderCommands';
import { mediaFiles, mediaPlaylists, mediaDescendants, mediaFolderPath } from './mediaFolderData';
import { MediaFolderFiles } from './MediaFolderFiles';
import { MediaFolderPreview } from './MediaFolderPreview';
import { MediaCommandForm } from './MediaCommandForm';

/** A folder's files stay alongside the selected image or session music player. */
export function MediaFolderView({
  library,
  folderId,
}: {
  library: Library;
  folderId: string | null;
}) {
  const { t } = useTranslation();
  const { data: campaign } = useCampaign();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const submit = useSubmitIntent();
  const { menu, setMenu, context } = useMediaFolderMenu();
  const { edit, setEdit, name, setName, destination, setDestination, begin, save } =
    useMediaFolderCommands({ library, folderId, isGm, submit });
  const assets = useSnapshotSelect((s) => s.assets) ?? [];
  const folders = useSnapshotSelect((s) => s.library_folders ?? []) ?? [];
  const openMedia = useSelection((s) => s.openMedia);
  const key = `${library}:${folderId ?? 'root'}`;
  const selected = useSelection((s) => s.mediaSelection[key]);
  const files = mediaFiles(assets, library, folderId);
  const playlists = mediaPlaylists(
    useSnapshotSelect((s) => s.playlists ?? []) ?? [],
    library,
    folderId,
  );
  const children = folders.filter((f) => f.library === library && f.parent === folderId);
  const folder = folders.find((f) => f.id === folderId);
  const selectedPlaylist = selected?.startsWith('playlist:')
    ? playlists.find((p) => p.id === selected.slice('playlist:'.length))
    : undefined;
  const asset = selectedPlaylist ? undefined : files.find((a) => a.id === selected);

  const items = mediaFolderMenuItems({
    menu,
    library,
    folderId,
    folder,
    isGm,
    files,
    openMedia,
    begin,
    submit,
    t,
  });
  const excluded =
    edit?.target && 'folder' in edit.target
      ? mediaDescendants(folders, edit.target.folder.id)
      : new Set<string>();

  const folderPath = (id: string) => mediaFolderPath(folders, id);
  return (
    <>
      <section className="media-folder-view" aria-label={folder?.name ?? t(`${library}.title`)}>
        <MediaFolderFiles
          library={library}
          folderId={folderId}
          folder={folder}
          childFolders={children}
          playlists={playlists}
          files={files}
          selectedPlaylist={selectedPlaylist}
          asset={asset}
          context={context}
          openMedia={openMedia}
          t={t}
        />
        <MediaFolderPreview
          library={library}
          selectedPlaylist={selectedPlaylist}
          asset={asset}
          context={context}
          t={t}
        />
      </section>
      {menu && items.length > 0 && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          items={items}
          label={t('media.files')}
          onClose={() => {
            setMenu(null);
          }}
        />
      )}
      {edit && isGm && (
        <MediaCommandForm
          edit={edit}
          name={name}
          setName={setName}
          destination={destination}
          setDestination={setDestination}
          setEdit={setEdit}
          save={save}
          library={library}
          folders={folders}
          assets={assets}
          excluded={excluded}
          folderPath={folderPath}
          submit={submit}
          t={t}
        />
      )}
    </>
  );
}
