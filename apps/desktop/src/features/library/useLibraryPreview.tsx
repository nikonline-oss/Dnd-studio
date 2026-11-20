import { useEffect, useRef, useState, type MouseEvent } from 'react';
import { createPortal } from 'react-dom';
import { assetUrl, type AssetDto } from '@/shared/ipc/client';

/** A thumbnail preview owns its timer and portal, independent of tree navigation/commands. */
export function useLibraryPreview() {
  const [preview, setPreview] = useState<{
    asset: AssetDto;
    left: number;
    top: number;
  } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const cancel = () => {
    if (timer.current) clearTimeout(timer.current);
  };
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );
  const show = (asset: AssetDto, event: MouseEvent<HTMLImageElement>) => {
    cancel();
    const rect = event.currentTarget.getBoundingClientRect();
    const width = Math.min(320, window.innerWidth - 16);
    setPreview({
      asset,
      left: Math.max(8, Math.min(rect.left, window.innerWidth - width - 8)),
      top: Math.max(8, Math.min(rect.bottom + 6, window.innerHeight - 260)),
    });
  };
  const leave = () => {
    timer.current = setTimeout(() => {
      setPreview(null);
    }, 180);
  };
  const ui =
    preview &&
    createPortal(
      <div
        className="library-image-hover-preview"
        role="tooltip"
        style={{ left: preview.left, top: preview.top }}
        onMouseEnter={cancel}
        onMouseLeave={() => {
          setPreview(null);
        }}
      >
        <img
          src={assetUrl(preview.asset.display_sha256 ?? preview.asset.thumbnail_sha256)}
          alt={preview.asset.original_name ?? ''}
        />
      </div>,
      document.body,
    );
  return { show, leave, ui };
}
export type LibraryPreview = ReturnType<typeof useLibraryPreview>;
