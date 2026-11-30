import type { TFunction } from 'i18next';
import { characterLifecycleRequest } from './characterLifecycleRequest';
import type { CharacterListController } from './useCharacterListController';
import type { MenuItem } from '@/shared/ui/Menu';
import { useSelection } from '@/shared/state/selection';

type Props = Pick<
  CharacterListController,
  'campaign' | 'canCreate' | 'isGm' | 'submit' | 'create' | 'setDeleting'
> & { menu: NonNullable<CharacterListController['menu']>; t: TFunction };

/** Build from the captured menu DTO and this render's role/pending state. */
export function characterListMenuItems({
  menu,
  campaign,
  canCreate,
  isGm,
  submit,
  create,
  setDeleting,
  t,
}: Props): MenuItem[] {
  return [
    ...(menu.character
      ? [
          {
            label: t('characters.openSheet'),
            onSelect: () => {
              if (menu.character) useSelection.getState().openCharacter(menu.character.id);
            },
          },
        ]
      : []),
    ...(canCreate
      ? [
          {
            label: t('characters.addPc'),
            disabled: submit.isPending,
            onSelect: () => {
              create('pc');
            },
          },
        ]
      : []),
    ...(isGm
      ? [
          {
            label: t('characters.addNpc'),
            disabled: submit.isPending,
            onSelect: () => {
              create('npc');
            },
          },
        ]
      : []),
    ...(isGm && menu.character
      ? [
          ...(menu.character.status === 'pending_approval'
            ? (['approve_character', 'return_character'] as const)
            : []),
          ...(menu.character.status !== 'archived' ? (['archive_character'] as const) : []),
        ].map((kind) => ({
          label: t(
            `characters.${kind === 'approve_character' ? 'approve' : kind === 'return_character' ? 'return' : 'archive'}`,
          ),
          disabled: submit.isPending,
          onSelect: () => {
            if (menu.character) submit.mutate(characterLifecycleRequest(menu.character, kind));
          },
        }))
      : []),
    ...(canCreate &&
    menu.character?.status === 'draft' &&
    (isGm || menu.character.owner === campaign?.user_id)
      ? [
          {
            label: t('characters.submit'),
            disabled: submit.isPending,
            onSelect: () => {
              if (menu.character)
                submit.mutate(characterLifecycleRequest(menu.character, 'submit_character'));
            },
          },
        ]
      : []),
    ...(isGm && menu.character
      ? [
          {
            label: t('characters.delete'),
            disabled: submit.isPending,
            onSelect: () => {
              setDeleting(menu.character);
            },
          },
        ]
      : []),
  ];
}
