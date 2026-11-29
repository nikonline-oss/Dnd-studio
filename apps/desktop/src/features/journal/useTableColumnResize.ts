import { useRef, useState, type PointerEvent } from 'react';
import { MIN_WIDTH, resizeColumn } from './table';
import type { TableGridProps } from './tableGridTypes';

/** Pointer capture and live preview; resizeColumn owns the final width limits and rounding. */
export function useTableColumnResize({
  table,
  onChange,
}: Pick<TableGridProps, 'table' | 'onChange'>) {
  const resizing = useRef<{ col: number; startX: number; startWidth: number } | null>(null);
  const [liveWidth, setLiveWidth] = useState<{ col: number; width: number } | null>(null);

  const startResize = (e: PointerEvent<HTMLSpanElement>, col: number) => {
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    resizing.current = { col, startX: e.clientX, startWidth: table.columns[col]?.width ?? 0 };
  };
  const onResizeMove = (e: PointerEvent<HTMLSpanElement>) => {
    const r = resizing.current;
    if (!r) return;
    setLiveWidth({ col: r.col, width: Math.max(MIN_WIDTH, r.startWidth + e.clientX - r.startX) });
  };
  const endResize = () => {
    const r = resizing.current;
    resizing.current = null;
    if (r && liveWidth) onChange(resizeColumn(table, r.col, liveWidth.width));
    setLiveWidth(null);
  };
  const widthOf = (col: number) =>
    liveWidth?.col === col ? liveWidth.width : (table.columns[col]?.width ?? 0);

  return { startResize, onResizeMove, endResize, widthOf };
}

export type TableColumnResize = ReturnType<typeof useTableColumnResize>;
