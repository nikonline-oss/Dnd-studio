import type { TFunction } from 'i18next';
import type { CharacterDto } from '@/shared/ipc/client';
import type { CharacterListController } from './useCharacterListController';
import { CHARACTER_DRAG_TYPE } from '@/shared/dragTypes';

type Props = Pick<
  CharacterListController,
  'selectedId' | 'isGm' | 'selectCharacter' | 'setMenu'
> & { c: CharacterDto; t: TFunction };

export function CharacterListRow({ c, selectedId, isGm, selectCharacter, setMenu, t }: Props) {
  return (
    <li
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        selectCharacter(c.id);
        setMenu({ x: e.clientX, y: e.clientY, character: c });
      }}
      className="nav-row"
      aria-current={c.id === selectedId}
      // GM roles drag a character onto the map to place its token.
      draggable={isGm}
      title={isGm ? t('characters.dragHint') : undefined}
      onDragStart={(e) => {
        e.dataTransfer.setData(CHARACTER_DRAG_TYPE, c.id);
        e.dataTransfer.effectAllowed = 'copy';
      }}
      onClick={() => {
        selectCharacter(c.id);
      }}
    >
      <span className="avatar" data-kind={c.kind} aria-hidden="true">
        {c.name.trim().charAt(0).toUpperCase() || '?'}
      </span>
      <span className="row-name">{c.name || t('characters.hiddenName')}</span>
      <span className="badge" data-status={c.status}>
        {t(`characters.status.${c.status}`)}
      </span>
    </li>
  );
}
