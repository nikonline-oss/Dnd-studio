import type { TFunction } from 'i18next';
import type { MapListController } from './useMapListController';
import { IconButton } from '@/shared/ui/IconButton';

type Props = Pick<MapListController, 'isGm' | 'remote' | 'importMap' | 'submit' | 'addMap'> & {
  t: TFunction;
};

export function MapListToolbar({ isGm, remote, importMap, submit, addMap, t }: Props) {
  return (
    <>
      {isGm && remote === null && (
        <IconButton
          icon="image"
          label={t('maps.import')}
          disabled={importMap.isPending}
          onClick={() => {
            importMap.mutate();
          }}
        />
      )}
      {isGm && (
        <IconButton
          icon="plus"
          label={t('maps.add')}
          disabled={submit.isPending}
          onClick={addMap}
        />
      )}
    </>
  );
}
