export function BrandMark({ size = 20, className = 'brand-mark' }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 512 512"
      className={className}
      aria-hidden="true"
    >
      <rect x="32" y="32" width="448" height="448" rx="104" fill="var(--bg-2)" stroke="var(--line-strong)" strokeWidth="16" />
      <path d="M128 336V144c0-17.673 14.327-32 32-32h192v48H176v176h-48z" fill="var(--faint)" />
      <path d="M192 208c0-17.673 14.327-32 32-32h64v48h-48v128h128v-48h48v64c0 17.673-14.327 32-32 32H224c-17.673 0-32-14.327-32-32V208z" fill="var(--text)" />
      <rect x="304" y="160" width="96" height="96" rx="20" fill="var(--accent)" />
    </svg>
  );
}
