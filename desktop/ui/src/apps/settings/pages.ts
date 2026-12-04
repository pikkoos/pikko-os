// The pages of Settings, in the order the sidebar shows them. A page with
// `ready: false` is not shown; each page's task turns its own flag on. The ids
// are the same closed list as the host's SETTINGS_PAGES.
export type PageId =
  | "wifi"
  | "bluetooth"
  | "displays"
  | "sound"
  | "power"
  | "printers"
  | "appearance"
  | "notifications"
  | "ai"
  | "accounts"
  | "language"
  | "accessibility"
  | "input"
  | "apps"
  | "storage"
  | "updates"
  | "security"
  | "time"
  | "about"
  | "developers";

export interface PageInfo {
  id: PageId;
  label: string;
  icon: string;
  ready: boolean;
}

/** The lock screen's clock style row on Appearance. Off until the lock screen
 *  reads `lock-clock-style` (cross-plan request 1, ruling 18). */
export const LOCK_OPTIONS = false;

export const PAGES: PageInfo[] = [
  { id: "wifi", label: "Wi-Fi & network", icon: "wifi", ready: true },
  { id: "bluetooth", label: "Bluetooth", icon: "bluetooth", ready: false },
  { id: "displays", label: "Displays", icon: "display", ready: true },
  { id: "sound", label: "Sound", icon: "sound", ready: true },
  { id: "power", label: "Power & battery", icon: "battery", ready: true },
  { id: "printers", label: "Printers & scanners", icon: "printer", ready: false },
  { id: "appearance", label: "Appearance", icon: "palette", ready: true },
  { id: "notifications", label: "Notifications & Focus", icon: "bell", ready: false },
  { id: "ai", label: "AI & privacy", icon: "sparkle", ready: false },
  { id: "accounts", label: "Accounts & family", icon: "people", ready: false },
  { id: "language", label: "Language & region", icon: "globe", ready: false },
  { id: "accessibility", label: "Accessibility", icon: "access", ready: false },
  { id: "input", label: "Keyboard, mouse & touchpad", icon: "keyboard", ready: false },
  { id: "apps", label: "Apps", icon: "apps", ready: false },
  { id: "storage", label: "Storage & Bin", icon: "drive", ready: false },
  { id: "updates", label: "Updates & recovery", icon: "update", ready: false },
  { id: "security", label: "Security", icon: "lock", ready: false },
  { id: "time", label: "Date & time", icon: "clock", ready: false },
  { id: "about", label: "About", icon: "info", ready: false },
  { id: "developers", label: "For developers", icon: "code", ready: false },
];
