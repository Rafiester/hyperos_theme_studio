import { Download, FileArchive, FilePlus2, FolderOpen, LifeBuoy, ShoppingBag, Smartphone, X } from 'lucide-react';
import { openStoreTab } from '../../state/storeTab';
import { useStore } from '../../state/store';
import * as A from '../../state/actions';
import { formatBytes, formatDateTime, relativeTime } from '../../lib/format';
import { BrandMark } from '../common/BrandMark';

export function Welcome() {
  const settings = useStore((s) => s.settings);
  const recovery = useStore((s) => s.recoveryOffer);

  return (
    <div className="view" data-drop-folder="">
      <div className="start">
        <div className="start-hero">
          <div className="start-brand">
            <BrandMark size={22} />
            <span>HyperOS Theme Studio</span>
            <span className="muted">· Independent theme toolkit</span>
          </div>
          <h1>Open a project</h1>
          <p>Open a HyperOS theme backup (.bak), theme package (.mtz), or saved draft (.mtsdraft). You can also drop a package here.</p>
        </div>

        {recovery && (
          <div className="banner banner-accent start-recovery" role="alert">
            <LifeBuoy />
            <div className="grow">
              <strong>Unsaved work from {formatDateTime(recovery.savedAtMs)}</strong>
              <div className="muted">
                {recovery.name} · {formatBytes(recovery.bytes)} recovery copy from a session that ended without saving.
              </div>
            </div>
            <div className="actions">
              <button className="btn btn-sm btn-primary" onClick={() => void A.restoreRecovery()}>
                Restore
              </button>
              <button className="btn btn-sm" onClick={() => void A.discardRecovery()}>
                Discard
              </button>
            </div>
          </div>
        )}

        <div className="start-project-actions" aria-label="Open project">
          <button className="btn btn-primary" onClick={() => void A.openPackage(undefined, "bak")}><FileArchive /> Open BAK Backup</button>
          <button className="btn" onClick={() => void A.openPackage(undefined, "mtz")}><FolderOpen /> Open MTZ Theme</button>
          <button className="btn" onClick={() => void A.openBackupDraft()}><Download /> Open Saved Draft</button>
        </div>

        <div className="start-columns">
          <div>
            <div className="section-head">
              <h2>Recent Projects</h2>
            </div>
            {settings?.recent.length ? (
              <div className="surface start-recent">
                {settings.recent.map((item) => (
                  <div key={item.path} className="recent-row">
                    <button className="recent-open grow" title={item.path} onClick={() => void A.openPackage(item.path)}>
                      <FileArchive />
                      <span className="grow">
                        <span className="ellipsis recent-name">{item.name}</span>
                        <span className="path ellipsis recent-name">{item.path}</span>
                      </span>
                      <span className="faint nowrap">{relativeTime(item.openedAtMs)}</span>
                    </button>
                    <button className="btn btn-ghost btn-icon btn-sm" aria-label={'Remove ' + item.name + ' from recent'} title="Remove from list" onClick={() => void A.removeRecent(item.path)}>
                      <X />
                    </button>
                  </div>
                ))}
              </div>
            ) : (
              <p className="muted">Themes you open or save appear here.</p>
            )}
          </div>
          <div>
            <div className="section-head">
              <h2>Other ways to start</h2>
            </div>
            <div className="start-secondary">
              <button className="btn btn-ghost" onClick={() => void A.newProject()}><FilePlus2 /> New Theme</button>
              <button className="btn btn-ghost" onClick={() => A.goTo("store")}><ShoppingBag /> Store</button>
              <button className="btn btn-ghost" onClick={() => openStoreTab("device")}><Smartphone /> Open from phone</button>
              <button className="btn btn-ghost" onClick={() => openStoreTab("downloads")}><Download /> Downloaded themes</button>
              <button className="btn btn-ghost" onClick={() => A.goTo("phone")}><Smartphone /> Phone tools</button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
