import type { TFunction } from 'i18next';
import type { ZoneListController } from './useZoneListController';

type Props = Pick<ZoneListController, 'drawing' | 'draw'> & { t: TFunction };

export function ZoneDrawingNotice({ drawing, draw, t }: Props) {
  return (
    <p className="notice" role="status">
      {drawing.mode === 'replace' ? t('zones.drawReplace') : t('zones.drawAdd')}{' '}
      <button
        type="button"
        onClick={() => {
          draw({ mode: 'new' });
        }}
      >
        {t('picker.cancel')}
      </button>
    </p>
  );
}
