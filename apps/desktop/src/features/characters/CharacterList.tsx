import { useTranslation } from 'react-i18next';
import { useCharacterListController } from './useCharacterListController';
import { characterListMenuItems } from './characterListMenuItems';
import { CharacterListToolbar } from './CharacterListToolbar';
import { CharacterListRow } from './CharacterListRow';
import { CharacterDeleteDialog } from './CharacterDeleteDialog';
import { CreateCharacterDialog } from './CreateCharacterDialog';
import { ContextMenu } from '@/shared/ui/ContextMenu';
import { ErrorText } from '@/shared/ui/ErrorText';
import { NavSection } from '@/shared/ui/NavSection';
import { NAV_ROW_HEIGHT, VirtualList } from '@/shared/ui/VirtualList';

/** Navigator: characters with their status. GM roles create PCs and NPCs, players their own PC. */
export function CharacterList() {
  const { t } = useTranslation();
  const {
    menu,
    setMenu,
    deleting,
    setDeleting,
    creating,
    setCreating,
    campaign,
    submit,
    selectedId,
    selectCharacter,
    characters,
    isGm,
    canCreate,
    create,
  } = useCharacterListController();

  return (
    <div
      onContextMenu={(e) => {
        e.preventDefault();
        setMenu({ x: e.clientX, y: e.clientY, character: null });
      }}
    >
      <NavSection
        icon="users"
        title={t('characters.title')}
        count={characters.length}
        actions={
          canCreate && <CharacterListToolbar isGm={isGm} submit={submit} create={create} t={t} />
        }
      >
        {characters.length === 0 && <p className="nav-empty">{t('characters.empty')}</p>}
        <VirtualList
          items={characters}
          rowHeight={NAV_ROW_HEIGHT}
          getKey={(c) => c.id}
          label={t('characters.title')}
          renderRow={(c) => (
            <CharacterListRow
              key={c.id}
              c={c}
              selectedId={selectedId}
              isGm={isGm}
              selectCharacter={selectCharacter}
              setMenu={setMenu}
              t={t}
            />
          )}
        />
        <ErrorText error={submit.error} />
      </NavSection>
      {menu && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={t('characters.title')}
          onClose={() => {
            setMenu(null);
          }}
          items={characterListMenuItems({
            menu,
            campaign,
            canCreate,
            isGm,
            submit,
            create,
            setDeleting,
            t,
          })}
        />
      )}
      {creating && (
        <CreateCharacterDialog
          kind={creating}
          canChooseKind={isGm}
          onClose={() => {
            setCreating(null);
          }}
          onCreated={selectCharacter}
        />
      )}
      {deleting && (
        <CharacterDeleteDialog
          deleting={deleting}
          submit={submit}
          setDeleting={setDeleting}
          t={t}
        />
      )}
    </div>
  );
}
