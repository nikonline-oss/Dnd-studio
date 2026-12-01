import type { TFunction } from 'i18next';
import { labelText } from '@/shared/i18n/label';
import type { TriggerTemplateCreation } from './useTriggerTemplateCreation';

type Props = Pick<TriggerTemplateCreation, 'templates' | 'chosen' | 'setChosen' | 'setValues'> & {
  t: TFunction;
  lang: string;
};

export function TriggerTemplateList({ templates, chosen, setChosen, setValues, t, lang }: Props) {
  return (
    <ul className="picker-list template-list" role="listbox" aria-label={t('triggers.templates')}>
      {templates.map(({ plugin, tpl }) => (
        <li
          key={`${plugin}:${tpl.id}`}
          role="option"
          aria-selected={chosen === tpl}
          onClick={() => {
            setChosen(tpl);
            setValues({});
          }}
        >
          <span className="picker-name">{labelText(tpl.name, lang)}</span>
          <span className="picker-detail muted">
            {tpl.description ? labelText(tpl.description, lang) : plugin}
          </span>
        </li>
      ))}
    </ul>
  );
}
