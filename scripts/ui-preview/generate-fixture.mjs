import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// This generator uses embedded synthetic data and accepts no input files.
const output = fileURLToPath(new URL('../../src-tauri/target/ui-fixture-synthetic/', import.meta.url));
const filesDir = path.join(output, 'files');
const title = 'Synthetic Preview Theme';
const fields = [
  { name: 'title', value: title },
  { name: 'author', value: 'Preview Fixture' },
  { name: 'version', value: '1.0' },
];
const xml = Buffer.from([
  '<?xml version="1.0" encoding="utf-8"?>',
  '<MIUI-Theme>',
  ...fields.map(({ name, value }) => `  <${name}>${value}</${name}>`),
  '</MIUI-Theme>',
  '',
].join('\n'));
// A 96 × 64 PNG made from three solid colors.
const wallpaper = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAGAAAABACAIAAABqVuVZAAABKUlEQVR42u3QSRHDQAwEQMMIjAAJhLwNLX8TMCkTCIOVvYc0I01VI+jt9f5Iw6aChu/vUFBrR0HGjoKMHQUZOwoydhRk7CjI2FGQsaMgY0dBxk71IHOndNCdnbpBN3eKBt3fqRj0aKdc0NOdWkEdO4WC+naqBHXvlAga2ckfNLiTPGh8J3PQlJ20QbN2cgZN3EkYNHcnW9D0nVRBK3byBC3aSRK0bidD0NId+qDVO9xBDjvEQT47rEFuO5RBnjt8Qc47ZEH+O0xB17mH2LRDHxS4QxAUu4MeFL4DHYSwgxsEsgMahLODGAS1AxeEtoMVBLgDFIS5gxIEuwMRhLwTHwS+ExyEvxMZRLETFsSyExNEtBMQxLXjHUS34xrEuOMXRLrjFMS7c537HzJtmFlA0PsKAAAAAElFTkSuQmCC',
  'base64',
);
const resources = [
  { path: 'description.xml', bytes: xml, kind: 'xml', component: 'metadata', format: null, width: null, height: null },
  { path: 'wallpaper/default_wallpaper.png', bytes: wallpaper, kind: 'image', component: 'wallpapers', format: 'PNG', width: 96, height: 64 },
];

await mkdir(filesDir, { recursive: true });
const index = {};
const files = [];
for (const { bytes, ...resource } of resources) {
  const name = `${files.length}.bin`;
  await writeFile(path.join(filesDir, name), bytes);
  index[resource.path] = name;
  files.push({ ...resource, size: bytes.length, ninePatch: false, density: null, status: 'original', rev: 0, compression: 'stored' });
}

const snapshot = {
  slot: 'main',
  name: 'Synthetic Preview.mtz',
  title,
  sourcePath: null,
  dirty: false,
  canUndo: false,
  canRedo: false,
  undoLabel: null,
  redoLabel: null,
  files,
  containers: [],
  removed: [],
  totalBytes: files.reduce((total, file) => total + file.size, 0),
  history: [],
  importReport: null,
  attributions: [],
  components: [
    { id: 'metadata', label: 'Metadata', description: 'Package metadata', defaultRoot: '', archive: false },
    { id: 'wallpapers', label: 'Wallpapers', description: 'Home and lock screen wallpapers', defaultRoot: 'wallpaper', archive: false },
  ],
};
const metadata = {
  exists: true,
  root: 'MIUI-Theme',
  fields: fields.map((field) => ({ ...field, attributes: [], complex: false })),
  error: null,
};
const emptyStore = { title: null, hasMore: false, nextStart: 0, sections: [], fetchedAtMs: 0, durationMs: 0 };
for (const [name, value] of Object.entries({
  'snapshot.json': snapshot,
  'metadata.json': metadata,
  'index.json': index,
  'store-home.json': emptyStore,
  'store-categories.json': emptyStore,
  'store-detail.json': null,
})) {
  await writeFile(path.join(output, name), `${JSON.stringify(value, null, 2)}\n`);
}
console.log(`Wrote synthetic UI fixture to ${output}`);
