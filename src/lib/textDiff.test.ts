import { describe, expect, it } from 'vitest';
import { computeTextDiff, formatUnifiedDiff } from './textDiff';

describe('computeTextDiff', () => {
  it('detects identical text with CRLF normalization', () => {
    const result = computeTextDiff('<a/>\r\n<b/>\r\n', '<a/>\n<b/>\n');
    expect(result.identical).toBe(true);
    expect(result.counts).toEqual({ added: 0, removed: 0, modified: 0, context: 3 });
    expect(formatUnifiedDiff(result)).toBe('No text differences.');
  });

  it('pairs modified lines and preserves added/removed lines with accurate line numbers', () => {
    const before = ['<Lockscreen>', '  <Text text="old"/>', '  <Image src="a.png"/>', '</Lockscreen>'].join('\n');
    const after = ['<Lockscreen>', '  <Text text="new"/>', '  <Image src="a.png"/>', '  <Var name="x"/>', '</Lockscreen>'].join('\n');
    const result = computeTextDiff(before, after);
    expect(result.identical).toBe(false);
    expect(result.counts).toEqual({ added: 1, removed: 0, modified: 1, context: 3 });
    expect(result.rows[1]).toEqual({
      kind: 'modified',
      oldLine: 2,
      newLine: 2,
      oldText: '  <Text text="old"/>',
      newText: '  <Text text="new"/>',
    });
    expect(result.rows[3]).toEqual({
      kind: 'added',
      oldLine: null,
      newLine: 4,
      oldText: '',
      newText: '  <Var name="x"/>',
    });
  });

  it('handles huge inputs via bounded diff fallback without exceeding limits', () => {
    const a = Array.from({ length: 1200 }, (_, i) => `old-${i}`).join('\n');
    const b = Array.from({ length: 1200 }, (_, i) => `new-${i}`).join('\n');
    const result = computeTextDiff(a, b);
    expect(result.identical).toBe(false);
    expect(result.counts.modified).toBe(1200);
  });
});
