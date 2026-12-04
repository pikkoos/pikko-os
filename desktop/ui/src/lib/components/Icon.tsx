// Pikko's line icons (24x24, from the design boards) and the Pikko mark.
// Decorative only: the control around an icon carries its name.

export type IconName = "control" | "bolt" | "cable" | "link" | "close" | "volume" | "muted" | "sun";

const PATHS: Record<IconName, string> = {
  control: "M4 7h10M18 7h2M4 17h4M12 17h8",
  bolt: "M13 3L5 14h6l-1 7 8-11h-6z",
  // A plug on its cable.
  cable: "M9 3v4M15 3v4M6 7h12v4a6 6 0 0 1-12 0zM12 17v4",
  // Two links: connected, by something other than Wi-Fi or a cable.
  link: "M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1",
  close: "M6 6l12 12M18 6L6 18",
  // A speaker and its sound; crossed out when muted.
  volume: "M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11",
  muted: "M4 9v6h4l5 4V5L8 9zM16.5 9.5l5 5M21.5 9.5l-5 5",
  // The sun: brightness.
  sun: "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
};

export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  return (
    <svg
      class={`icon icon-${name}`}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d={PATHS[name]} />
      {name === "control" && (
        <>
          <circle cx="16" cy="7" r="2" />
          <circle cx="10" cy="17" r="2" />
        </>
      )}
      {name === "sun" && <circle cx="12" cy="12" r="4" />}
    </svg>
  );
}

/**
 * Wi-Fi: as many arcs lit as the signal is strong (0–100); "unknown" draws
 * every arc evenly in a neutral tone (connected, strength not known);
 * "off" is crossed out (not connected).
 */
export function WifiIcon({ signal, size = 16 }: { signal: number | "unknown" | "off"; size?: number }) {
  const lit = typeof signal === "number" ? (signal >= 67 ? 3 : signal >= 34 ? 2 : 1) : 0;
  const arc = (n: number) => (signal === "unknown" ? "arc neutral" : lit >= n ? "arc" : "arc dim");
  return (
    <svg
      class="icon icon-wifi"
      data-signal={String(signal)}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <path class={arc(3)} d="M2 8.5a15 15 0 0 1 20 0" />
      <path class={arc(2)} d="M5 12a10 10 0 0 1 14 0" />
      <path class={arc(1)} d="M8.5 15.5a5 5 0 0 1 7 0" />
      <circle class={arc(1)} cx="12" cy="19" r="1" />
      {signal === "off" && <path d="M4 4l16 16" />}
    </svg>
  );
}

/** The Pikko mark: coral, with an ink eye. */
export function PikkoMark({ size = 22 }: { size?: number }) {
  return (
    <svg class="pikko-mark" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
      <polygon points="24,40 41,40 41,76 24,95" fill="var(--coral)" />
      <circle cx="56" cy="40" r="32" fill="var(--coral)" />
      <circle cx="56" cy="40" r="13" fill="#0E1B26" />
    </svg>
  );
}
