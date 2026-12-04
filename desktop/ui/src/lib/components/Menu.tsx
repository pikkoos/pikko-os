// A menu that drops from a button (WAI-ARIA menu button pattern): opens with
// focus on its first (or last) item; Up/Down move and wrap, Home/End jump,
// Escape or Tab close it and give focus back to the button.
import { useLayoutEffect, useRef } from "preact/hooks";

export interface MenuItem {
  label: string;
  onSelect(): void;
}

interface Props {
  id: string;
  label: string;
  items: MenuItem[];
  /** Which item has focus when it opens. */
  start: "first" | "last";
  /** Closes the menu (with the key that closed it); the caller returns
   * focus to its button. */
  onClose(key?: "Escape" | "Tab"): void;
}

export function Menu({ id, label, items, start, onClose }: Props) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);

  const focusAt = (i: number) => {
    const n = items.length;
    refs.current[((i % n) + n) % n]?.focus();
  };

  // Focus moves in as soon as it is drawn (a key pressed right after the
  // click already lands in the menu).
  useLayoutEffect(() => {
    // Only when it opens.
    focusAt(start === "first" ? 0 : items.length - 1);
  }, []);

  const onKeyDown = (e: KeyboardEvent) => {
    const at = refs.current.findIndex((r) => r === document.activeElement);
    switch (e.key) {
      case "ArrowDown":
        focusAt(at + 1);
        break;
      case "ArrowUp":
        focusAt(at < 0 ? -1 : at - 1);
        break;
      case "Home":
        focusAt(0);
        break;
      case "End":
        focusAt(items.length - 1);
        break;
      case "Escape":
      case "Tab":
        onClose(e.key);
        break;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <div class="menu" role="menu" id={id} aria-label={label} onKeyDown={onKeyDown}>
      {items.map((item, i) => (
        <button
          key={item.label}
          type="button"
          role="menuitem"
          class="menu-item"
          tabIndex={-1}
          ref={(el) => {
            refs.current[i] = el;
          }}
          onClick={() => item.onSelect()}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}
