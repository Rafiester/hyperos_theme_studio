import { useDeferredValue, useMemo, useRef, useState } from 'react';
import { Archive, Folder, MoreHorizontal, Search } from 'lucide-react';
import { buildTree, type TreeNode } from '../../lib/tree';
import { fileName, splitNested } from '../../lib/paths';
import type { BackupSnapshot, FileInfo } from '../../lib/types';
import { kindIcon } from '../common/icons';
import { MenuPopup, openContextMenu, type MenuItem } from '../common/Menu';
import { backupThemeName } from './BakLibrary';

const PAGE_SIZE = 100;
const FILTERS = [['image', 'Images'], ['xml', 'XML'], ['modified', 'Modified'], ['problems', 'Problems']] as const;
type Filter = typeof FILTERS[number][0];
type Module = BackupSnapshot['modules'][number];
const moduleHasProblem = (module: Module) => module.sha1Matches === false || module.sizeMatches === false;

function ResourceRows({ files, alias, flat, selected, openFile, fileMenu }: {
  files: FileInfo[];
  alias?: string;
  flat: boolean;
  selected?: string;
  openFile: (path: string) => void;
  fileMenu: (file: FileInfo) => MenuItem[];
}) {
  const nodes = useMemo(() => {
    if (flat) {
      const paths = files.map((file) => splitNested(file.path)[1] ?? file.path);
      const counts = new Map<string, number>();
      for (const path of paths) { const name = fileName(path); counts.set(name, (counts.get(name) ?? 0) + 1); }
      return files.map((file, index): TreeNode => {
        const path = paths[index];
        const name = fileName(path);
        return {
          key: file.path, folder: '', name: counts.get(name) === 1 ? name : path, type: 'file',
          file, children: [], fileCount: 1, bytes: file.size, changed: file.status !== 'original',
        };
      });
    }
    const tree = buildTree(files, []);
    return tree.length === 1 && tree[0].type === 'container' && tree[0].key === alias ? tree[0].children : tree;
  }, [files, alias, flat]);
  return <ResourceTree nodes={nodes} selected={selected} openFile={openFile} fileMenu={fileMenu} />;
}

function ResourceTree({ nodes, selected, openFile, fileMenu }: {
  nodes: TreeNode[];
  selected?: string;
  openFile: (path: string) => void;
  fileMenu: (file: FileInfo) => MenuItem[];
}) {
  const [page, setPage] = useState(() => selected ? Math.max(0, Math.floor(nodes.findIndex((node) => containsSelection(node, selected)) / PAGE_SIZE)) : 0);
  const last = Math.max(0, Math.ceil(nodes.length / PAGE_SIZE) - 1);
  const activePage = Math.min(page, last);
  return (
    <ul className="bak-tree resource-rows">
      {nodes.slice(activePage * PAGE_SIZE, (activePage + 1) * PAGE_SIZE).map((node) => {
        const file = node.file;
        if (!file) return <li key={node.key}><ResourceFolder node={node} selected={selected} openFile={openFile} fileMenu={fileMenu} /></li>;
        const Icon = kindIcon(file.kind);
        return (
          <li key={file.path}>
            <button type="button" className="btn btn-ghost btn-sm resource-row" aria-pressed={file.path === selected} title={file.path}
              onClick={() => openFile(file.path)}
              onContextMenu={(event) => openContextMenu(event, fileMenu(file))}
              onKeyDown={(event) => {
                if (event.key !== 'ContextMenu' && !(event.shiftKey && event.key === 'F10')) return;
                const rect = event.currentTarget.getBoundingClientRect();
                openContextMenu({ clientX: rect.left, clientY: rect.bottom, preventDefault: () => event.preventDefault() }, fileMenu(file));
              }}>
              <Icon /> <span className="grow ellipsis">{node.name}</span>
              {file.density && <span className="muted nowrap">{file.density}</span>}
              {node.changed && <span className="status-modified">Modified</span>}
            </button>
          </li>
        );
      })}
      {last > 0 && <li className="bak-pages resource-pagination">
        <button className="btn btn-sm" disabled={activePage === 0} onClick={() => setPage(activePage - 1)}>Previous</button>
        <span>{activePage + 1} / {last + 1}</span>
        <button className="btn btn-sm" disabled={activePage === last} onClick={() => setPage(activePage + 1)}>Next</button>
      </li>}
    </ul>
  );
}

function containsSelection(node: TreeNode, path: string) {
  if (node.type === 'file') return node.key === path;
  return path.startsWith(node.folder.endsWith('!/') ? node.folder : node.folder + '/');
}

function ResourceFolder({ node, selected, ...props }: Omit<Parameters<typeof ResourceTree>[0], 'nodes'> & { node: TreeNode }) {
  const [open, setOpen] = useState(() => !!selected && containsSelection(node, selected));
  return (
    <details open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary title={node.key}><Folder /> <span className="grow ellipsis">{node.name}</span> <small>{node.fileCount}</small></summary>
      {open && <ResourceTree {...props} selected={selected} nodes={node.children} />}
    </details>
  );
}

function ExplorerMenu({ label, items }: { label: string; items: MenuItem[] | (() => MenuItem[]) }) {
  const anchor = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const rect = open ? anchor.current?.getBoundingClientRect() : undefined;
  return (
    <>
      <button className="tb-icon" ref={anchor} type="button" title={label} aria-label={label} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        <MoreHorizontal />
      </button>
      {rect && <MenuPopup items={typeof items === 'function' ? items() : items} x={rect.left} y={rect.bottom} anchor={anchor.current} label={label} onClose={() => setOpen(false)} />}
    </>
  );
}

function ComponentGroup({ module, files, label, actions, ...props }: Omit<Parameters<typeof ResourceRows>[0], 'files' | 'alias'> & {
  module?: Module;
  files: FileInfo[];
  label?: string;
  actions?: () => MenuItem[];
}) {
  const [open, setOpen] = useState(() => !!props.selected && files.some((file) => file.path === props.selected));
  return (
    <div className="resource-group">
      <details open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
        <summary title={module?.alias}>
          <Archive /> <span className="grow ellipsis">{label ?? 'Other resources'}</span>
          {module && module.owners > 1 && <span className="status-shared">Shared</span>}
          {module && moduleHasProblem(module) && <span className="warn" title="Component integrity check found a mismatch">Issue</span>}
          <small>{module && props.flat ? files.length + '/' + module.files.length : files.length}</small>
        </summary>
        {open && <ResourceRows {...props} files={files} alias={module?.alias} />}
      </details>
      {actions && <ExplorerMenu label={`${module?.resourceCode || 'Component'} actions`} items={actions} />}
    </div>
  );
}

export function BakExplorer({ backup, files, fileIndex, selected, busy, onTheme, openFile, componentMenu, fileMenu, themeMenu }: {
  backup: BackupSnapshot;
  files: FileInfo[];
  fileIndex: Map<string, FileInfo>;
  selected?: string;
  busy: boolean;
  onTheme: (index: number) => void;
  openFile: (path: string) => void;
  componentMenu: (module: Module, index: number) => MenuItem[];
  fileMenu: (file: FileInfo) => MenuItem[];
  themeMenu: MenuItem[];
}) {
  const [search, setSearch] = useState('');
  const query = useDeferredValue(search.trim().toLowerCase());
  const [filter, setFilter] = useState<Filter>();
  const hasIntegrityProblem = backup.modules.some(moduleHasProblem);
  const groups = useMemo(() => {
    const matches = (file: FileInfo) => file.path.toLowerCase().includes(query) &&
      (!filter || filter === 'problems' || (filter === 'modified' ? file.status !== 'original' : file.kind === filter));
    const accounted = new Set<string>();
    const codes = new Map<string, number>();
    for (const module of backup.modules) codes.set(module.resourceCode, (codes.get(module.resourceCode) ?? 0) + 1);
    const components = backup.modules.map((module, index) => {
      const members: FileInfo[] = [];
      for (const path of module.files) {
        accounted.add(path);
        const file = fileIndex.get(path);
        if (file && matches(file) && (filter !== 'problems' || moduleHasProblem(module))) members.push(file);
      }
      const label = (codes.get(module.resourceCode) ?? 0) > 1 ? module.alias : module.resourceCode || module.alias;
      return { module, index, members, label };
    });
    const others = filter === 'problems' ? [] : files.filter((file) => !accounted.has(file.path) && matches(file));
    return { components, others };
  }, [backup.modules, files, fileIndex, filter, query]);
  const active = Boolean(query || filter);
  const visible = active ? groups.components.filter(({ members }) => members.length > 0) : groups.components;

  return (
    <section className="bak-explorer panel" aria-label="Backup resources">
      <div className="explorer-scope">
        <select className="select grow" aria-label="Active theme" disabled={busy} value={backup.activeTheme}
          onChange={(event) => onTheme(Number(event.currentTarget.value))}>
          {backup.themes.map((theme, index) => <option key={theme.localId} value={index}>{backupThemeName(theme, index)}</option>)}
        </select>
        <ExplorerMenu label="Theme resource actions" items={themeMenu} />
      </div>
      <div className="panel-tools">
        <label className="search"><Search /><input className="input" type="search" aria-label="Search resources" placeholder="Filter files" value={search} onChange={(event) => setSearch(event.target.value)} /></label>
        <div className="chips" role="group" aria-label="File filters">
          {FILTERS.filter(([value]) => value !== 'problems' || hasIntegrityProblem || filter === value).map(([value, label]) => <button className="chip" key={value} aria-pressed={filter === value}
            onClick={() => setFilter(filter === value ? undefined : value)}>{label}</button>)}
        </div>
      </div>
      <div className="bak-resource-tree" aria-label="Component resources">
        {visible.map(({ module, index, members, label }) => <ComponentGroup key={JSON.stringify([module.resourceCode, module.localId, module.alias])}
          module={module} files={members} label={label} actions={() => componentMenu(module, index)} selected={selected} openFile={openFile} fileMenu={fileMenu} flat={active} />)}
        {groups.others.length > 0 && <ComponentGroup files={groups.others} selected={selected} openFile={openFile} fileMenu={fileMenu} flat={active} />}
        {!visible.length && !groups.others.length && <p className="tree-empty">{active ? 'No resources match these filters.' : 'No resources in this theme.'}</p>}
      </div>
    </section>
  );
}
