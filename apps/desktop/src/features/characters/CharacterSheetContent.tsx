import type { TFunction } from 'i18next';
import type { SystemRulesDto } from '@/shared/ipc/client';
import { Conditions, GiveItem } from './Conditions';
import { SystemSheet } from './SystemSheet';
import { RawCharacterSheet } from './RawCharacterSheet';
import type { CharacterSheetProps } from './characterEditorTypes';

type Props = CharacterSheetProps & {
  rules: SystemRulesDto | null | undefined;
  isGm: boolean;
  t: TFunction;
};

export function CharacterSheetContent({ character, canEdit, rules, isGm, t }: Props) {
  return rules ? (
    <>
      <Conditions character={character} rules={rules} canEdit={canEdit} />
      <SystemSheet character={character} rules={rules} canEdit={canEdit} />
      {isGm && rules.inventory && <GiveItem character={character} />}
      {isGm && (
        <details className="raw-sheet">
          <summary>{t('characters.rawSheet')}</summary>
          <RawCharacterSheet key={character.version} character={character} canEdit={canEdit} />
        </details>
      )}
    </>
  ) : (
    <RawCharacterSheet key={character.version} character={character} canEdit={canEdit} />
  );
}
