export type DiffRowKind = 'context' | 'added' | 'removed' | 'modified';

export interface DiffRow {
  kind: DiffRowKind;
  oldLine: number | null;
  newLine: number | null;
  oldText: string;
  newText: string;
}

export interface TextDiffResult {
  rows: DiffRow[];
  counts: { added: number; removed: number; modified: number; context: number };
  truncated: boolean;
  identical: boolean;
}

const MAX_LCS_CELLS = 450_000;
const MAX_DISPLAY_ROWS = 4000;

function splitLines(text: string): string[] {
  return text.split(/\r?\n/);
}

/** Pair adjacent removed + added runs into `modified` rows where both sides exist. */
function pairEdits(
  ops: Array<{ op: 'eq' | 'del' | 'add'; oldIdx?: number; newIdx?: number }>,
  before: string[],
  after: string[],
): DiffRow[] {
  const rows: DiffRow[] = [];
  let i = 0;
  while (i < ops.length) {
    if (ops[i].op === 'eq') {
      const oi = ops[i].oldIdx!;
      const ni = ops[i].newIdx!;
      rows.push({ kind: 'context', oldLine: oi + 1, newLine: ni + 1, oldText: before[oi], newText: after[ni] });
      i++;
      continue;
    }
    const dels: number[] = [];
    const adds: number[] = [];
    while (i < ops.length && ops[i].op !== 'eq') {
      if (ops[i].op === 'del') dels.push(ops[i].oldIdx!);
      else adds.push(ops[i].newIdx!);
      i++;
    }
    const paired = Math.min(dels.length, adds.length);
    for (let k = 0; k < paired; k++) {
      rows.push({
        kind: 'modified',
        oldLine: dels[k] + 1,
        newLine: adds[k] + 1,
        oldText: before[dels[k]],
        newText: after[adds[k]],
      });
    }
    for (let k = paired; k < dels.length; k++) {
      rows.push({ kind: 'removed', oldLine: dels[k] + 1, newLine: null, oldText: before[dels[k]], newText: '' });
    }
    for (let k = paired; k < adds.length; k++) {
      rows.push({ kind: 'added', oldLine: null, newLine: adds[k] + 1, oldText: '', newText: after[adds[k]] });
    }
  }
  return rows;
}

/**
 * Compute bounded line-level comparison rows between `before` and `after`.
 * Preserves exact line numbering and avoids quadratic memory spikes on huge files.
 */
export function computeTextDiff(before: string, after: string): TextDiffResult {
  const a = splitLines(before);
  const b = splitLines(after);

  let prefix = 0;
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++;

  let suffixA = a.length - 1;
  let suffixB = b.length - 1;
  while (suffixA >= prefix && suffixB >= prefix && a[suffixA] === b[suffixB]) {
    suffixA--;
    suffixB--;
  }

  const identical = prefix === a.length && prefix === b.length;
  const ops: Array<{ op: 'eq' | 'del' | 'add'; oldIdx?: number; newIdx?: number }> = [];

  for (let i = 0; i < prefix; i++) ops.push({ op: 'eq', oldIdx: i, newIdx: i });

  const midA = Math.max(0, suffixA - prefix + 1);
  const midB = Math.max(0, suffixB - prefix + 1);

  if (midA > 0 && midB > 0 && midA * midB <= MAX_LCS_CELLS) {
    // Classic LCS table over the trimmed differing middle slice.
    const width = midB + 1;
    const dp = new Uint32Array((midA + 1) * width);
    for (let i = midA - 1; i >= 0; i--) {
      const rowOffset = i * width;
      const nextOffset = (i + 1) * width;
      const lineA = a[prefix + i];
      for (let j = midB - 1; j >= 0; j--) {
        if (lineA === b[prefix + j]) dp[rowOffset + j] = dp[nextOffset + j + 1] + 1;
        else dp[rowOffset + j] = Math.max(dp[nextOffset + j], dp[rowOffset + j + 1]);
      }
    }
    let i = 0;
    let j = 0;
    while (i < midA && j < midB) {
      if (a[prefix + i] === b[prefix + j]) {
        ops.push({ op: 'eq', oldIdx: prefix + i, newIdx: prefix + j });
        i++;
        j++;
      } else if (dp[(i + 1) * width + j] >= dp[i * width + j + 1]) {
        ops.push({ op: 'del', oldIdx: prefix + i });
        i++;
      } else {
        ops.push({ op: 'add', newIdx: prefix + j });
        j++;
      }
    }
    while (i < midA) { ops.push({ op: 'del', oldIdx: prefix + i }); i++; }
    while (j < midB) { ops.push({ op: 'add', newIdx: prefix + j }); j++; }
  } else {
    for (let i = prefix; i <= suffixA; i++) ops.push({ op: 'del', oldIdx: i });
    for (let j = prefix; j <= suffixB; j++) ops.push({ op: 'add', newIdx: j });
  }

  for (let i = suffixA + 1, j = suffixB + 1; i < a.length && j < b.length; i++, j++) {
    ops.push({ op: 'eq', oldIdx: i, newIdx: j });
  }

  const allRows = pairEdits(ops, a, b);
  const truncated = allRows.length > MAX_DISPLAY_ROWS;
  const rows = truncated ? allRows.slice(0, MAX_DISPLAY_ROWS) : allRows;

  const counts = { added: 0, removed: 0, modified: 0, context: 0 };
  for (const row of allRows) counts[row.kind]++;

  return { rows, counts, truncated, identical };
}

/** Serialize computed diff rows to a readable unified patch summary for clipboard copy. */
export function formatUnifiedDiff(result: TextDiffResult): string {
  if (result.identical) return 'No text differences.';
  const lines: string[] = [];
  for (const row of result.rows) {
    if (row.kind === 'context') lines.push(`  ${row.oldText}`);
    else if (row.kind === 'removed') lines.push(`- ${row.oldText}`);
    else if (row.kind === 'added') lines.push(`+ ${row.newText}`);
    else {
      lines.push(`- ${row.oldText}`);
      lines.push(`+ ${row.newText}`);
    }
  }
  if (result.truncated) lines.push('… truncated for display');
  return lines.join('\n');
}
