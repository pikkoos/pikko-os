// A reply or approval card: one root element (a protected surface's
// rectangle for computer control), a where-tag ("on this device" in sky,
// "in the cloud" in coral) when agentd named one, a heading that takes
// focus when the card arrives, then its body and buttons. Every string in
// it is agentd's or the shell's text, shown as text nodes only.
import type { ComponentChildren, Ref } from "preact";
import { useId } from "preact/hooks";
import type { Where } from "../../gen/Where";

export const WHERE_TAG: Record<Where, string> = {
  device: "on this device",
  cloud: "in the cloud",
};

type Props = {
  kind: string;
  place?: Where | null;
  heading: string;
  headingRef?: Ref<HTMLHeadingElement>;
  children?: ComponentChildren;
  actions?: ComponentChildren;
  /** Its buttons take clicks (a new card waits a moment). */
  armed?: boolean;
  /** A press started on this card. */
  onDown?: () => void;
};

export function Card({ kind, place, heading, headingRef, children, actions, armed, onDown }: Props) {
  const id = useId();
  return (
    <section
      class="card"
      data-part="card"
      data-kind={kind}
      data-armed={armed ? "true" : "false"}
      aria-labelledby={id}
      onPointerDown={onDown}
    >
      {place && (
        <span class={`where ${place}`} data-part="where">
          {WHERE_TAG[place]}
        </span>
      )}
      <h2 class="card-heading" id={id} ref={headingRef} tabIndex={-1} dir="auto">
        {heading}
      </h2>
      {children}
      {actions && <div class="card-actions">{actions}</div>}
    </section>
  );
}
