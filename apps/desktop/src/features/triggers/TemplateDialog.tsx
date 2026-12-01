import { useTranslation } from 'react-i18next';
import { Dialog } from '@/shared/ui/Dialog';
import { ErrorText } from '@/shared/ui/ErrorText';
import { useTriggerTemplateCreation } from './useTriggerTemplateCreation';
import { TriggerTemplateList } from './TriggerTemplateList';
import { TriggerTemplateActions } from './TriggerTemplateActions';
import { TriggerTemplateParamField } from './TriggerTemplateParamField';
import type { TriggerTemplateDialogProps } from './triggerTemplateTypes';

export { fillTemplate } from './fillTemplate';

/**
 * Trigger templates of the installed plugins (ADR-0024): pick one, fill in its blanks, and a
 * trigger is created from it. The core checks it like any other.
 */
export function TemplateDialog({
  onClose,
  boardId,
  position = { x: 0, y: 0 },
}: TriggerTemplateDialogProps) {
  const { t, i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  const {
    submit,
    boardExists,
    isGm,
    templates,
    chosen,
    setChosen,
    values,
    setValues,
    complete,
    create,
  } = useTriggerTemplateCreation({ onClose, boardId, position });
  if (!isGm || !boardExists) return null;
  return (
    <Dialog title={t('triggers.fromTemplate')} closeLabel={t('picker.cancel')} onClose={onClose}>
      {templates.length === 0 && <p className="muted">{t('triggers.noTemplates')}</p>}
      <TriggerTemplateList
        templates={templates}
        chosen={chosen}
        setChosen={setChosen}
        setValues={setValues}
        t={t}
        lang={lang}
      />
      {chosen && (
        <div className="template-params">
          {chosen.params.map((param) => (
            <TriggerTemplateParamField
              key={param.id}
              param={param}
              value={values[param.id] ?? ''}
              onChange={(value) => {
                setValues((v) => ({ ...v, [param.id]: value }));
              }}
            />
          ))}
        </div>
      )}
      <TriggerTemplateActions
        complete={complete}
        chosen={chosen}
        submit={submit}
        create={create}
        onClose={onClose}
        t={t}
      />
      <ErrorText error={submit.error} />
    </Dialog>
  );
}
