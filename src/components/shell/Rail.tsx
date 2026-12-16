// Left rail: the places a theme author works in.
import { useRef, useState, type ReactNode } from 'react';
import { BookOpen, Bot, CircleUserRound, ExternalLink, FileClock, FolderTree, Keyboard, Library, Loader2, MonitorSmartphone, MoreHorizontal, LogOut, Palette, PackageCheck, Send, Settings, ShoppingBag, Smartphone, UserCheck, type LucideIcon } from 'lucide-react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { projectId, signIn, signOut, startPublishing, usePublish } from '../../state/publish';
import { MenuPopup, openContextMenu, type MenuItem } from '../common/Menu';
import { goTo } from '../../state/actions';
import { setState, useStore, type Section } from '../../state/store';

export type ProjectDestination = "library" | "files" | "preview" | "changes";

const destinations = [
  { id: "library", label: "Theme Library", short: "Library", icon: Library },
  { id: "files", label: "Resources", short: "Resources", icon: FolderTree },
  { id: "preview", label: "Preview", short: "Preview", icon: MonitorSmartphone },
  { id: "changes", label: "Changes", short: "Changes", icon: FileClock },
] as const;

function ActivityItem({ label, short = label, icon: Icon, active, disabled, onSelect }: {
  label: string; short?: string; icon: LucideIcon; active?: boolean; disabled?: boolean; onSelect: () => void;
}) {
  return (
    <button className={"rail-item" + (active ? " is-active" : "")} onClick={onSelect} disabled={disabled} aria-current={active ? "page" : undefined} aria-label={label} title={label}>
      <span className="rail-icon"><Icon /></span>
      <span className="rail-label">{short}</span>
    </button>
  );
}

export function ProjectRail({ active, onSelect, hasProject = true, children }: {
  active: Section; onSelect: (id: ProjectDestination) => void; hasProject?: boolean; children?: ReactNode;
}) {
  return (
    <nav className="rail project-rail" aria-label="Workspaces">
      {destinations.map(({ id, label, short, icon }) => (
        <ActivityItem key={id} label={label} short={short} icon={icon} active={active === id} disabled={!hasProject && id !== "library"} onSelect={() => onSelect(id)} />
      ))}
      {children}
      <span className="grow" />
      <ActivityItem label="Settings" icon={Settings} onSelect={() => setState({ dialog: { type: "settings" } })} />
    </nav>
  );
}
/** Design Station account: a sign-in placeholder when signed out, the avatar when signed in. */
function DesignerAccount() {
  const designer = useStore((s) => s.designer);
  const project = useStore((s) => s.project);
  const signingIn = usePublish((s) => s.signingIn);
  const [broken, setBroken] = useState(false);
  if (!designer) return null; // still checking the saved session
  if (!designer.signedIn) {
    return (
      <button
        className="rail-item rail-small rail-account is-signed-out"
        title="Sign in to the Xiaomi Theme Design Station to publish themes"
        onClick={() => void signIn()}
      >
        <span className="rail-icon">{signingIn ? <Loader2 className="spin" /> : <CircleUserRound />}</span>
        <span className="rail-label">{signingIn ? 'Signing in' : 'Sign in'}</span>
      </button>
    );
  }
  const name = designer.nickname ?? 'designer';
  return (
    <button
      className="rail-item rail-small rail-account"
      title={`Xiaomi Theme Design Station: signed in as ${name}`}
      aria-label={`Xiaomi Theme Design Station account (${name})`}
      onClick={(e) => {
        const rect = e.currentTarget.getBoundingClientRect();
        openContextMenu({ clientX: rect.right + 6, clientY: rect.top, preventDefault: () => e.preventDefault() }, [
          { heading: `Signed in as ${name}` },
          { label: 'Publish this theme…', icon: Send, disabled: !project, onSelect: () => startPublishing() },
          { label: 'Open Design Station', icon: ExternalLink, onSelect: () => void openUrl('https://zhuti.designer.intl.xiaomi.com/') },
          'separator',
          { label: 'Sign out', icon: LogOut, onSelect: () => void signOut() },
        ]);
      }}
    >
      <span className="rail-icon">
        {designer.profilePic && !broken ? (
          <img className="rail-avatar" src={designer.profilePic} alt="" onError={() => setBroken(true)} />
        ) : (
          <UserCheck />
        )}
        <span className="rail-dot dot-ok" />
      </span>
    </button>
  );
}

export function Rail() {
  const project = useStore((s) => s.project);
  const section = useStore((s) => s.section);
  const publishing = usePublish((s) => s.active && s.projectId === projectId(project));
  const [more, setMore] = useState(false);
  const moreButton = useRef<HTMLButtonElement>(null);
  const anchor = more ? moreButton.current?.getBoundingClientRect() : undefined;
  const other: MenuItem[] = [
    { label: "Store", icon: ShoppingBag, onSelect: () => goTo("store") },
    { label: "Phone", icon: Smartphone, onSelect: () => goTo("phone") },
    { label: publishing ? "Publish" : "Export", icon: publishing ? Send : PackageCheck, disabled: !project, onSelect: () => goTo("check") },
    { label: "Guide", icon: BookOpen, onSelect: () => goTo("guide") },
    { label: "Assistant", icon: Bot, onSelect: () => goTo("assistant") },
    "separator",
    { label: "Keyboard shortcuts", icon: Keyboard, onSelect: () => setState({ dialog: { type: "shortcuts" } }) },
  ];
  const otherActive = ["store", "phone", "check", "guide", "assistant"].includes(section);
  return (
    <ProjectRail active={section} onSelect={goTo} hasProject={!!project}>
      <ActivityItem label={project ? "Design" : "Welcome"} icon={Palette} active={section === "design"} onSelect={() => goTo("design")} />
      <button ref={moreButton} className={"rail-item" + (otherActive ? " is-active" : "")} aria-label="More workspaces" title="More workspaces" aria-haspopup="menu" aria-expanded={more} onClick={() => setMore(!more)}>
        <span className="rail-icon"><MoreHorizontal /></span>
        <span className="rail-label">More</span>
      </button>
      {anchor && <MenuPopup items={other} x={anchor.right + 4} y={anchor.top} anchor={moreButton.current} label="More workspaces" onClose={() => setMore(false)} />}
      <DesignerAccount />
    </ProjectRail>
  );
}
