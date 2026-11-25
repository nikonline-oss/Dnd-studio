import { useEffect, useRef, type RefObject } from 'react';

/** Stable scene bridge: initial noops until commit, then the current render's value. */
export function useSceneCallbackRef<T>(initial: T, value: T): RefObject<T> {
  const ref = useRef(initial);
  useEffect(() => {
    ref.current = value;
  });
  return ref;
}
