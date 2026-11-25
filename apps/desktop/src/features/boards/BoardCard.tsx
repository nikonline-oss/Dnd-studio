import type { PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { BoardNodeDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import { Markdown } from '@/shared/ui/Markdown';
import { NoteEditor } from './NoteEditor';
import { LinkCard } from './LinkCard';
import { ImageCard } from './ImageCard';
import { TriggerCard } from './TriggerCard';

export function BoardCard({
  node,
  x,
  y,
  width,
  height,
  selected,
  isGm,
  editing,
  onPointerDown,
  onResizeDown,
  onEdit,
  onSave,
}: {
  node: BoardNodeDto;
  x: number;
  y: number;
  width: number;
  height: number;
  onResizeDown: (e: PointerEvent<HTMLDivElement>) => void;
  selected: boolean;
  isGm: boolean;
  editing: boolean;
  onPointerDown: (e: PointerEvent<HTMLDivElement>) => void;
  onEdit: () => void;
  onSave: (markdown: string) => void;
}) {
  const { t } = useTranslation();
  const content = node.content;
  return (
    <div
      className={`board-card board-card-${content.type}`}
      data-node-id={node.id}
      data-selected={selected}
      data-hidden={node.visibility === 'gm'}
      role="group"
      aria-label={cardTitle(node, t)}
      style={{ left: x, top: y, width, height }}
      onPointerDown={onPointerDown}
      onDoubleClick={onEdit}
    >
      {isGm && (
        // A strip to grab the card by: links and pictures are clickable all over.
        <div className="board-card-handle" title={t('boards.dragHandle')} aria-hidden="true">
          <Icon name="grip" size={14} />
          {node.visibility === 'gm' && (
            <span className="board-card-badge" title={t('boards.gmOnly')}>
              <Icon name="eyeOff" size={12} />
            </span>
          )}
        </div>
      )}
      {content.type === 'note' ? (
        editing ? (
          <NoteEditor initial={content.markdown} onSave={onSave} />
        ) : (
          <Markdown source={content.markdown} />
        )
      ) : content.type === 'link' ? (
        <LinkCard target={content.target} />
      ) : content.type === 'image' ? (
        <ImageCard assetId={content.asset_id} />
      ) : (
        <TriggerCard triggerId={content.id} />
      )}
      {isGm && (
        <div
          className="board-card-resize"
          title={t('boards.resize')}
          aria-hidden="true"
          onPointerDown={onResizeDown}
        />
      )}
    </div>
  );
}

function cardTitle(node: BoardNodeDto, t: (key: string) => string): string {
  switch (node.content.type) {
    case 'note':
      return t('boards.note');
    case 'link':
      return t('boards.link');
    case 'image':
      return t('boards.image');
    case 'trigger':
      return t('boards.trigger');
  }
}
