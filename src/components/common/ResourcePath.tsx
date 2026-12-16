import { Copy } from 'lucide-react';
import { toast } from '../../state/store';

export function ResourcePath({ path }: { path: string }) {
  return (
    <span className="resource-path-control">
      <span className="mono ellipsis selectable" title={path}>{path}</span>
      <button className="btn btn-ghost btn-icon btn-sm" aria-label="Copy resource path" title="Copy resource path"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(path);
            toast('success', 'Resource path copied');
          } catch {
            toast('error', 'Could not copy the resource path');
          }
        }}><Copy /></button>
    </span>
  );
}
