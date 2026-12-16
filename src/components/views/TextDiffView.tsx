import { useMemo, useRef, useState } from 'react';
import { Check, Columns2, Copy, ExternalLink, List } from 'lucide-react';
import { computeTextDiff, formatUnifiedDiff } from '../../lib/textDiff';
import { toast } from '../../state/store';

export interface TextDiffViewProps {
  before: string;
  after: string;
  originalLabel?: string;
  effectiveLabel?: string;
  onOpenEditor?: () => void;
  compact?: boolean;
}

async function copyText(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast('success', `${what} copied`);
  } catch {
    toast('error', `Could not copy ${what.toLowerCase()}`);
  }
}

export function TextDiffView({
  before,
  after,
  originalLabel = 'Original',
  effectiveLabel = 'Effective draft',
  onOpenEditor,
  compact = false,
}: TextDiffViewProps) {
  const [layout, setLayout] = useState<'split' | 'unified'>('split');
  const [onlyChanged, setOnlyChanged] = useState(false);
  const [copied, setCopied] = useState<'orig' | 'eff' | 'diff' | null>(null);
  const leftRef = useRef<HTMLDivElement>(null);
  const rightRef = useRef<HTMLDivElement>(null);
  const syncing = useRef<'left' | 'right' | null>(null);

  const diff = useMemo(() => computeTextDiff(before, after), [before, after]);
  const rows = useMemo(
    () => (onlyChanged ? diff.rows.filter((r) => r.kind !== 'context') : diff.rows),
    [diff.rows, onlyChanged],
  );

  const syncScroll = (source: 'left' | 'right') => {
    if (syncing.current && syncing.current !== source) return;
    const from = source === 'left' ? leftRef.current : rightRef.current;
    const to = source === 'left' ? rightRef.current : leftRef.current;
    if (!from || !to) return;
    syncing.current = source;
    to.scrollTop = from.scrollTop;
    to.scrollLeft = from.scrollLeft;
    requestAnimationFrame(() => {
      if (syncing.current === source) syncing.current = null;
    });
  };

  const triggerCopy = async (kind: 'orig' | 'eff' | 'diff') => {
    const content = kind === 'orig' ? before : kind === 'eff' ? after : formatUnifiedDiff(diff);
    const label = kind === 'orig' ? originalLabel : kind === 'eff' ? effectiveLabel : 'Diff';
    await copyText(content, label);
    setCopied(kind);
    window.setTimeout(() => setCopied((c) => (c === kind ? null : c)), 1400);
  };

  return (
    <div className={`text-diff ${compact ? 'is-compact' : ''}`} aria-label="Text comparison">
      <div className="toolbar text-diff-toolbar">
        <div className="segmented" role="group" aria-label="Diff layout">
          <button type="button" aria-pressed={layout === 'split'} onClick={() => setLayout('split')}>
            <Columns2 /> Side-by-side
          </button>
          <button type="button" aria-pressed={layout === 'unified'} onClick={() => setLayout('unified')}>
            <List /> Unified
          </button>
        </div>
        <button type="button" className="btn btn-sm" aria-pressed={onlyChanged} onClick={() => setOnlyChanged(!onlyChanged)}>
          Changes only
        </button>
        <span className="diff-stats muted">
          {diff.identical ? (
            'No text differences'
          ) : (
            <>
              {diff.counts.added > 0 && <span className="diff-stat-add">+{diff.counts.added}</span>}
              {diff.counts.removed > 0 && <span className="diff-stat-del">-{diff.counts.removed}</span>}
              {diff.counts.modified > 0 && <span className="diff-stat-mod">~{diff.counts.modified}</span>}
              {diff.truncated && ' · truncated'}
            </>
          )}
        </span>
        <span className="grow" />
        <button type="button" className="btn btn-sm" onClick={() => void triggerCopy('orig')} title={`Copy ${originalLabel.toLowerCase()} text`}>
          {copied === 'orig' ? <Check /> : <Copy />} Copy {originalLabel.toLowerCase()}
        </button>
        <button type="button" className="btn btn-sm" onClick={() => void triggerCopy('eff')} title={`Copy ${effectiveLabel.toLowerCase()} text`}>
          {copied === 'eff' ? <Check /> : <Copy />} Copy effective
        </button>
        <button type="button" className="btn btn-sm" onClick={() => void triggerCopy('diff')} title="Copy unified diff">
          {copied === 'diff' ? <Check /> : <Copy />} Copy diff
        </button>
        {onOpenEditor && (
          <button type="button" className="btn btn-sm" onClick={onOpenEditor}>
            <ExternalLink /> Open in editor
          </button>
        )}
      </div>

      {rows.length === 0 ? (
        <p className="muted view-pad">No changed lines to display.</p>
      ) : layout === 'split' ? (
        <div className="diff-split" role="region" aria-label="Side-by-side text diff">
          <div className="diff-pane">
            <div className="diff-pane-head">{originalLabel}</div>
            <div className="diff-pane-scroll mono" ref={leftRef} onScroll={() => syncScroll('left')} tabIndex={0}>
              {rows.map((row, idx) => {
                const cls = row.kind === 'removed' ? 'is-del' : row.kind === 'modified' ? 'is-mod-old' : row.kind === 'added' ? 'is-pad' : '';
                return (
                  <div className={`diff-line ${cls}`} key={idx}>
                    <span className="diff-ln" aria-hidden>{row.oldLine ?? ''}</span>
                    <span className="diff-code">{row.kind === 'added' ? '' : row.oldText || ' '}</span>
                  </div>
                );
              })}
            </div>
          </div>
          <div className="diff-pane">
            <div className="diff-pane-head">{effectiveLabel}</div>
            <div className="diff-pane-scroll mono" ref={rightRef} onScroll={() => syncScroll('right')} tabIndex={0}>
              {rows.map((row, idx) => {
                const cls = row.kind === 'added' ? 'is-add' : row.kind === 'modified' ? 'is-mod-new' : row.kind === 'removed' ? 'is-pad' : '';
                return (
                  <div className={`diff-line ${cls}`} key={idx}>
                    <span className="diff-ln" aria-hidden>{row.newLine ?? ''}</span>
                    <span className="diff-code">{row.kind === 'removed' ? '' : row.newText || ' '}</span>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      ) : (
        <div className="diff-unified mono" role="region" aria-label="Unified text diff" tabIndex={0}>
          {rows.map((row, idx) => {
            if (row.kind === 'modified') {
              return (
                <div key={idx}>
                  <div className="diff-line is-del">
                    <span className="diff-ln" aria-hidden>{row.oldLine ?? ''}</span>
                    <span className="diff-ln" aria-hidden />
                    <span className="diff-sigil">-</span>
                    <span className="diff-code">{row.oldText || ' '}</span>
                  </div>
                  <div className="diff-line is-add">
                    <span className="diff-ln" aria-hidden />
                    <span className="diff-ln" aria-hidden>{row.newLine ?? ''}</span>
                    <span className="diff-sigil">+</span>
                    <span className="diff-code">{row.newText || ' '}</span>
                  </div>
                </div>
              );
            }
            const cls = row.kind === 'added' ? 'is-add' : row.kind === 'removed' ? 'is-del' : '';
            const sigil = row.kind === 'added' ? '+' : row.kind === 'removed' ? '-' : ' ';
            const text = row.kind === 'added' ? row.newText : row.oldText;
            return (
              <div className={`diff-line ${cls}`} key={idx}>
                <span className="diff-ln" aria-hidden>{row.oldLine ?? ''}</span>
                <span className="diff-ln" aria-hidden>{row.newLine ?? ''}</span>
                <span className="diff-sigil">{sigil}</span>
                <span className="diff-code">{text || ' '}</span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
