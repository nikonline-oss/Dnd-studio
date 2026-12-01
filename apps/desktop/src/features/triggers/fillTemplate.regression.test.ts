import { describe, expect, it } from 'vitest';
import { fillTemplate } from './TemplateDialog';
describe('public fillTemplate compatibility', () => {
  it.each([
    ['3', 3],
    [' 2.5 ', 2.5],
    ['1e2', 100],
    ['0', 0],
    ['Infinity', 'Infinity'],
    ['many', 'many'],
    ['', ''],
    [' ', ' '],
  ])('keeps whole numeric substitution %j', (value, expected) => {
    expect(fillTemplate('{{n}}', { n: value }, [{ id: 'n', kind: 'number' }])).toBe(expected);
  });
  it('preserves recursion, keys, primitives, unresolved blanks and legacy string kinds', () => {
    expect(
      fillTemplate({ '{{n}}': ['{{n}}', 'n={{n}}', null, true, 7, '{{missing}}'] }, { n: '3' }, [
        { id: 'n', kind: 'number' },
      ]),
    ).toEqual({ '{{n}}': [3, 'n=3', null, true, 7, '{{missing}}'] });
    expect(fillTemplate('{{n}}', { n: '3' })).toBe('3');
    expect(fillTemplate('{{n}}', { n: '3' }, [{ id: 'n', kind: 'future' }])).toBe('3');
  });
  it('preserves ordered substitutions rather than treating inserted blanks as literal text', () => {
    expect(fillTemplate('{{a}}', { a: '{{b}}', b: 'done' })).toBe('done');
    expect(fillTemplate('{{a}}', { b: 'done', a: '{{b}}' })).toBe('{{b}}');
  });
});
