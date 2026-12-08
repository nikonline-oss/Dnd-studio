import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import type { CharacterDto, Intent } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { ErrorText } from '@/shared/ui/ErrorText';
import { Icon } from '@/shared/ui/Icon';
import { CharacterMetadata } from './CharacterMetadata';
import { CharacterSheetContent } from './CharacterSheetContent';
import { CharacterLifecycleButtons } from './CharacterLifecycleButtons';
import type { CharacterTransition } from './characterEditorTypes';

export function CharacterEntryEditor({
  character,
  inTab,
}: {
  character: CharacterDto;
  inTab: boolean;
}) {
  const { t } = useTranslation();
  const openCharacter = useSelection((s) => s.openCharacter);
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();

  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const isOwner = character.owner !== null && character.owner === campaign?.user_id;
  const canEdit =
    isGm || (isOwner && (character.status === 'draft' || character.status === 'active'));
  const users = useSnapshotSelect((s) => s.users) ?? [];
  const rules = useSnapshotSelect(
    (s) => s.plugins.find((p) => p.id === s.system_plugin)?.system ?? null,
  );

  const send = (intent: Intent) => {
    submit.mutate({ intent, expectedVersion: character.version });
  };

  const transitions: CharacterTransition[] = [
    {
      label: t('characters.submit'),
      intent: { kind: 'submit_character', id: character.id },
      allowed: character.status === 'draft' && (isGm || isOwner),
    },
    {
      label: t('characters.approve'),
      intent: { kind: 'approve_character', id: character.id },
      allowed: character.status === 'pending_approval' && isGm,
    },
    {
      label: t('characters.return'),
      intent: { kind: 'return_character', id: character.id },
      allowed: character.status === 'pending_approval' && isGm,
    },
    {
      label: t('characters.archive'),
      intent: { kind: 'archive_character', id: character.id },
      allowed: character.status !== 'archived' && isGm,
    },
  ];

  return (
    <section
      className={inTab ? 'character-editor character-editor-tab' : 'character-editor'}
      aria-label={t('characters.editor')}
    >
      {!inTab && (
        <button
          type="button"
          className="character-open-tab"
          onClick={() => {
            openCharacter(character.id);
          }}
        >
          <Icon name="fit" size={14} />
          {t('sheet.openTab')}
        </button>
      )}
      <CharacterMetadata
        character={character}
        canEdit={canEdit}
        isGm={isGm}
        users={users}
        send={send}
        submit={submit}
        t={t}
      />

      <CharacterSheetContent
        inTab={inTab}
        character={character}
        canEdit={canEdit}
        rules={rules}
        isGm={isGm}
        t={t}
      />

      <CharacterLifecycleButtons character={character} transitions={transitions} submit={submit} />
      <ErrorText error={submit.error} />
    </section>
  );
}
