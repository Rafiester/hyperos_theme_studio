import { useMemo, useState } from 'react';
import { ExternalLink, FileClock, History, Redo2, Search, Undo2 } from 'lucide-react';
import { formatBytes, formatTime, plural } from '../../lib/format';
import { fileName } from '../../lib/paths';
import * as A from '../../state/actions';
import { useStore } from '../../state/store';
import { kindIcon } from '../common/icons';
import { ResourcePath } from '../common/ResourcePath';

export function MtzChanges() {
  const project = useStore((s) => s.project);
  const [search, setSearch] = useState('');
  const [selectedPath, setSelectedPath] = useState<string>('');

  const changedFiles = useMemo(
    () => (project ? project.files.filter((f) => f.status !== 'original') : []),
    [project],
  );
  const removed = project?.removed ?? [];
  const query = search.trim().toLowerCase();
  const visibleFiles = useMemo(
    () => (query ? changedFiles.filter((f) => f.path.toLowerCase().includes(query)) : changedFiles),
    [changedFiles, query],
  );
  const visibleRemoved = useMemo(
    () => (query ? removed.filter((p) => p.toLowerCase().includes(query)) : removed),
    [removed, query],
  );

  if (!project) return null;
  const history = project.history;
  const lastDone = [...history].reverse().find((h) => h.done);
  const activeFile = visibleFiles.find((f) => f.path === selectedPath) ?? visibleFiles[0];

  return (
    <section className="project-view changes-workspace" aria-label="Changes">
      <header className="project-view-header changes-header">
        <div>
          <h1>Changes</h1>
          <span className="muted">
            {plural(changedFiles.length + removed.length, 'changed entry')} · {plural(history.filter((h) => h.done).length, 'history step')}
            {project.dirty ? ' · Unsaved' : ' · Saved'}
          </span>
        </div>
        <div className="changes-header-actions">
          <button type="button" className="btn btn-sm" disabled={!project.canUndo} onClick={() => void A.undo()}>
            <Undo2 /> {project.undoLabel ? `Undo ${project.undoLabel}` : 'Undo'}
          </button>
          <button type="button" className="btn btn-sm" disabled={!project.canRedo} onClick={() => void A.redo()}>
            <Redo2 /> {project.redoLabel ? `Redo ${project.redoLabel}` : 'Redo'}
          </button>
        </div>
      </header>

      <div className="changes-workbench mtz-changes-workbench">
        <aside className="changes-explorer" aria-label="Changed package resources">
          <div className="panel-tools">
            <label className="search">
              <Search />
              <input
                className="input"
                type="search"
                aria-label="Filter modified entries"
                placeholder="Filter modified or added entries"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </label>
          </div>
          <div className="changes-tree">
            {!visibleFiles.length && !visibleRemoved.length ? (
              <p className="tree-empty">
                {changedFiles.length || removed.length
                  ? 'No changed entries match this filter.'
                  : 'No modified, added, or removed entries since opening or saving this package.'}
              </p>
            ) : (
              <>
                {visibleFiles.length > 0 && (
                  <div className="changes-group">
                    <div className="changes-group-head">
                      <span>Modified &amp; added</span>
                      <small>{visibleFiles.length}</small>
                    </div>
                    <ul className="bak-tree changes-items">
                      {visibleFiles.map((file) => {
                        const Icon = kindIcon(file.kind);
                        return (
                          <li key={file.path}>
                            <button
                              type="button"
                              className="btn btn-ghost btn-sm resource-row"
                              aria-pressed={activeFile?.path === file.path}
                              title={file.path}
                              onClick={() => setSelectedPath(file.path)}
                            >
                              <Icon />
                              <span className="grow ellipsis">{fileName(file.path)}</span>
                              <span className={`badge ${file.status === 'added' ? 'badge-ok' : 'badge-warn'}`}>{file.status}</span>
                            </button>
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                )}
                {visibleRemoved.length > 0 && (
                  <div className="changes-group">
                    <div className="changes-group-head">
                      <span>Removed since baseline</span>
                      <small>{visibleRemoved.length}</small>
                    </div>
                    <ul className="bak-tree changes-items">
                      {visibleRemoved.map((path) => (
                        <li key={path} className="removed-change-row mono ellipsis" title={path}>
                          {fileName(path)} <span className="muted">({path})</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </>
            )}
          </div>
        </aside>

        <div className="changes-canvas" aria-label="Edit history">
          <div className="changes-history-panel">
            <div className="toolbar">
              <History width={15} />
              <strong>Edit history</strong>
              <span className="muted">Select any step to jump backward or forward</span>
            </div>
            {history.length === 0 ? (
              <div className="empty" style={{ flex: 1 }}>
                <FileClock />
                <h3>No edit steps recorded yet</h3>
                <p>MTZ tracks undoable transaction steps as you edit files, images, colors, and metadata.</p>
              </div>
            ) : (
              <div className="changes-history-list">
                <button
                  type="button"
                  className={`btn btn-ghost history-step ${!lastDone ? 'is-current' : ''}`}
                  onClick={() => void A.historyGoto(null)}
                >
                  <span className={!lastDone ? 'ok' : 'faint'}>{!lastDone ? '●' : '◦'}</span>
                  <span className="grow">Opened / last saved baseline</span>
                </button>
                {history.map((h) => (
                  <button
                    type="button"
                    key={h.id}
                    className={`btn btn-ghost history-step ${h.id === lastDone?.id ? 'is-current' : ''}`}
                    style={{ opacity: h.done ? 1 : 0.55 }}
                    onClick={() => void A.historyGoto(h.id)}
                  >
                    <span className={h.id === lastDone?.id ? 'ok' : 'faint'}>{h.id === lastDone?.id ? '●' : '◦'}</span>
                    <span className="grow ellipsis">{h.label}</span>
                    <span className="muted nowrap">{plural(h.files, 'file')} · {formatTime(h.atMs)}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>

        <aside className="changes-inspector" aria-label="Selected change">
          <h2 className="panel-heading">Resource Details</h2>
          {activeFile ? (
            <div className="bak-details changes-inspector-body">
              <div className="insp-section">
                <div className="insp-title">{fileName(activeFile.path)}</div>
                <ResourcePath path={activeFile.path} />
              </div>
              <div className="insp-section">
                <h3>Properties</h3>
                <dl className="kv">
                  <dt>Component</dt>
                  <dd>{activeFile.component}</dd>
                  <dt>Status</dt>
                  <dd><span className={`badge ${activeFile.status === 'added' ? 'badge-ok' : 'badge-warn'}`}>{activeFile.status}</span></dd>
                  <dt>Format</dt>
                  <dd>{activeFile.format ?? activeFile.kind}</dd>
                  <dt>Size</dt>
                  <dd>{formatBytes(activeFile.size)}</dd>
                  {activeFile.width ? (
                    <>
                      <dt>Dimensions</dt>
                      <dd>{activeFile.width} × {activeFile.height} px</dd>
                    </>
                  ) : null}
                </dl>
              </div>
              <div className="insp-section">
                <h3>Actions</h3>
                <div className="insp-actions">
                  <button type="button" className="btn btn-sm" onClick={() => A.openFile(activeFile.path)}>
                    <ExternalLink /> Open in editor
                  </button>
                </div>
              </div>
              <p className="muted">MTZ stores snapshot transactions in undo history rather than retained pre-edit original file bytes.</p>
            </div>
          ) : (
            <div className="bak-details">
              <p className="muted">Select a modified or added entry to inspect its current properties and open it in the editor.</p>
            </div>
          )}
        </aside>
      </div>
    </section>
  );
}
