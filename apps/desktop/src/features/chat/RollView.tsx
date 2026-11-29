import { useTranslation } from 'react-i18next';
import type { DiceRollDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';

export function RollView({ roll, typed }: { roll: DiceRollDto; typed: string }) {
  const { t } = useTranslation();
  return (
    <div className="roll" title={typed}>
      <Icon name="dice" className="roll-icon" />
      <span className="roll-expr">{roll.expression}</span>
      <span className="roll-terms">
        {roll.terms.map((term, n) => (
          <span key={n} className="roll-term">
            {term.negative ? <span className="op">−</span> : n > 0 && <span className="op">+</span>}
            {term.dice.length > 0 ? (
              term.dice.map((d, i) => (
                <span key={i} className="die" data-kept={d.kept}>
                  {d.value}
                </span>
              ))
            ) : (
              <span className="roll-const">{term.notation}</span>
            )}
          </span>
        ))}
      </span>
      <strong className="roll-total" aria-label={t('chat.total')}>
        {roll.total}
      </strong>
    </div>
  );
}
