import type { TFunction } from 'i18next';
import { ItemsView } from '@/shared/items/ItemsView';
import type { SystemRulesDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import { Conditions, GiveItem } from './Conditions';
import { SystemSheet } from './SystemSheet';
import { RawCharacterSheet } from './RawCharacterSheet';
import type { CharacterSheetBodyProps } from './characterEditorTypes';

type Props = CharacterSheetBodyProps & {
  rules: SystemRulesDto | null | undefined;
  isGm: boolean;
  t: TFunction;
};

export function CharacterSheetContent({ character, inTab, canEdit, rules, isGm, t }: Props) {
  return (
    <>
      {/* Inventory and skills belong to the character, not to a rules system, so they stay
          available in campaigns without one. */}
      <details className="character-inventory">
        <summary>
          <Icon name="backpack" /> {t('items.title')}
        </summary>
        <ItemsView owner={character.id} />
      </details>
      <details className="character-inventory" open>
        <summary>
          <Icon name="sparkle" /> {t('items.skillsTitle')}
        </summary>
        <ItemsView owner={character.id} kind="skill" />
      </details>
      {rules ? (
        <>
          <Conditions character={character} rules={rules} canEdit={canEdit} />
          <SystemSheet compact={!inTab} character={character} rules={rules} canEdit={canEdit} />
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
      )}
    </>
  );
}
