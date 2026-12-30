interface BrandMarkProps {
  className?: string;
}

/**
 * Minimal flat brand mark (Sliced Aperture) on a transparent background.
 * Uses `currentColor` for the neutral arc and focal dot so it adapts cleanly
 * across surfaces, paired with the studio amber accent arc.
 */
export function BrandMark({ className = 'w-6 h-6 text-fg-primary' }: BrandMarkProps) {
  return (
    <svg
      viewBox="0 0 256 256"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <path
        d="M128 36 A92 92 0 1 1 36 128"
        stroke="#e09225"
        strokeWidth="34"
        strokeLinecap="butt"
      />
      <path
        d="M52 72 A92 92 0 0 1 102 40"
        stroke="currentColor"
        strokeWidth="34"
        strokeLinecap="butt"
      />
      <circle cx="128" cy="128" r="24" fill="currentColor" />
    </svg>
  );
}
