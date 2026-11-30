/**
 * Mongsil, Damda's mascot: a round friend peeking out of the bowl from the app icon, a note on
 * its head. Decorative (the text beside it says what to do), drawn in theme colors only.
 * `accent-subtle` is translucent, so a `base-100` layer goes under every shape filled with it.
 */
export default function Mascot({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 160 140" aria-hidden="true" focusable="false" className={className}>
      <ellipse cx="80" cy="132" rx="40" ry="4" className="fill-base-content" opacity=".06" />
      <path d="M34 34l2 6 6 2-6 2-2 6-2-6-6-2 6-2z" className="fill-primary" opacity=".45" />
      {/* body */}
      <ellipse cx="80" cy="74" rx="31" ry="29" className="fill-base-100" />
      <ellipse cx="80" cy="74" rx="31" ry="29" strokeWidth="3" className="fill-accent-subtle stroke-primary" />
      {/* the note on its head */}
      <g transform="rotate(12 96 40)">
        <rect x="85" y="26" width="22" height="27" rx="4" strokeWidth="2.5" className="fill-base-100 stroke-primary" />
        <rect x="90" y="33" width="12" height="3.5" rx="1.75" className="fill-primary" />
      </g>
      {/* face */}
      <circle cx="71" cy="66" r="3.8" className="fill-base-content" />
      <circle cx="89" cy="66" r="3.8" className="fill-base-content" />
      <circle cx="72.3" cy="64.6" r="1.2" className="fill-base-100" />
      <circle cx="90.3" cy="64.6" r="1.2" className="fill-base-100" />
      <ellipse cx="80" cy="75" rx="3" ry="2.2" className="fill-base-content" opacity=".75" />
      {/* the bowl, and the hands holding its rim */}
      <path d="M24 82h112a56 56 0 0 1-112 0z" className="fill-primary" />
      {[57, 103].map((cx) => (
        <g key={cx}>
          <ellipse cx={cx} cy="82" rx="8" ry="5.5" className="fill-base-100" />
          <ellipse cx={cx} cy="82" rx="8" ry="5.5" strokeWidth="2.5" className="fill-accent-subtle stroke-primary" />
        </g>
      ))}
    </svg>
  );
}
