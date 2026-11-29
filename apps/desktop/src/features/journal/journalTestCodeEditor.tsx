import { useImperativeHandle, useRef, type Ref } from 'react';
import type { CodeEditorHandle } from '@/shared/ui/CodeEditor';

/** Journal integration tests keep real editor callbacks/ref without CodeMirror layout. */
export function TestCodeEditor({
  value,
  onChange,
  label,
  ref,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
  ref?: Ref<CodeEditorHandle>;
}) {
  const input = useRef<HTMLTextAreaElement>(null);
  useImperativeHandle(ref, () => ({
    insert: (text: string) => {
      const node = input.current;
      if (!node) return;
      onChange(value.slice(0, node.selectionStart) + text + value.slice(node.selectionEnd));
      node.focus();
    },
  }));
  return (
    <textarea
      ref={input}
      aria-label={label}
      value={value}
      onChange={(e) => {
        onChange(e.target.value);
      }}
    />
  );
}
