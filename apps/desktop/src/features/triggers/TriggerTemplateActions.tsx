import type { TFunction } from 'i18next';
import type { TriggerTemplateCreation } from './useTriggerTemplateCreation';

type Props = Pick<TriggerTemplateCreation, 'complete' | 'chosen' | 'submit' | 'create'> & {
  onClose: () => void;
  t: TFunction;
};

export function TriggerTemplateActions({ complete, chosen, submit, create, onClose, t }: Props) {
  return (
    <>
      {!complete && (
        <p role="status">
          {t('triggers.templateIncomplete', {
            defaultValue: 'Choose a template and fill every parameter to create its board card.',
          })}
        </p>
      )}
      <footer className="dialog-actions">
        <button type="button" onClick={onClose}>
          {t('picker.cancel')}
        </button>
        <button
          type="button"
          className="btn-primary"
          disabled={!chosen || !complete || submit.isPending}
          onClick={() => {
            void create();
          }}
        >
          {t('triggers.createFromTemplate')}
        </button>
      </footer>
    </>
  );
}
