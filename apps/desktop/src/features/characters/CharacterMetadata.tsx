import type { TFunction } from 'i18next';
import type { Intent, Snapshot } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { InlineEdit } from '@/shared/ui/InlineEdit';
import { characterUpdateRequest } from './characterUpdateRequest';
import type { CharacterSheetProps } from './characterEditorTypes';

type Props = CharacterSheetProps & {
  isGm: boolean;
  users: Snapshot['users'];
  send: (intent: Intent) => void;
  submit: ReturnType<typeof useSubmitIntent>;
  t: TFunction;
};

export function CharacterMetadata({ character, canEdit, isGm, users, send, submit, t }: Props) {
  return (
    <dl className="properties">
      <dt>{t('inspector.name')}</dt>
      <dd>
        {canEdit ? (
          <InlineEdit
            value={character.name}
            label={t('maps.rename')}
            onCommit={(name) => {
              submit.mutate(characterUpdateRequest(character, { name, sheet_json: null }));
            }}
          />
        ) : (
          character.name || t('characters.hiddenName')
        )}
      </dd>
      <dt>{t('characters.kind')}</dt>
      <dd>{t(`characters.kinds.${character.kind}`)}</dd>
      <dt>{t('characters.statusLabel')}</dt>
      <dd>{t(`characters.status.${character.status}`)}</dd>
      <dt>{t('characters.owner')}</dt>
      <dd>
        {isGm ? (
          <select
            aria-label={t('characters.owner')}
            value={character.owner ?? ''}
            onChange={(e) => {
              send({
                kind: 'assign_character_owner',
                id: character.id,
                owner: e.target.value === '' ? null : e.target.value,
              });
            }}
          >
            <option value="">{t('characters.noOwner')}</option>
            {users.map((u) => (
              <option key={u.id} value={u.id}>
                {u.name}
              </option>
            ))}
          </select>
        ) : (
          (users.find((u) => u.id === character.owner)?.name ?? t('characters.noOwner'))
        )}
      </dd>
    </dl>
  );
}
