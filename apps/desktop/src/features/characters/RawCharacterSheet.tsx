import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSubmitIntent } from '@/shared/game/useGame';
import { CodeEditor } from '@/shared/ui/CodeEditor';
import { ErrorText } from '@/shared/ui/ErrorText';
import { sheetProblem } from './sheetProblem';
import { characterUpdateRequest } from './characterUpdateRequest';
import type { CharacterSheetProps } from './characterEditorTypes';

/** The sheet as JSON (campaigns without a system, and GM roles under one). Keyed by version by the
 * caller, so the draft starts again from the saved sheet. */
export function RawCharacterSheet({ character, canEdit }: CharacterSheetProps) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const [sheet, setSheet] = useState(character.sheet_json);
  const problem = sheetProblem(sheet);
  return (
    <>
      <label className="sheet-label">{t('characters.sheet')}</label>
      <CodeEditor value={sheet} onChange={setSheet} label={t('characters.sheet')} language="json" />
      {problem && (
        <p role="alert" className="error-text">
          {t(`characters.sheetProblem.${problem}`)}
        </p>
      )}
      {canEdit && (
        <div className="inline actions">
          <button
            type="button"
            disabled={problem !== null || sheet === character.sheet_json || submit.isPending}
            onClick={() => {
              submit.mutate(characterUpdateRequest(character, { name: null, sheet_json: sheet }));
            }}
          >
            {t('characters.saveSheet')}
          </button>
        </div>
      )}
      <ErrorText error={submit.error} />
    </>
  );
}
