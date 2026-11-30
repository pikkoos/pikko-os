// The AI indicator: where the assistant is working, exactly as agentd last
// reported it (the host builds the state; nothing here guesses). The kind
// sets the colour, the label is shown and read out as it comes.
import type { IndicatorView } from "../../gen/IndicatorView";

/** Before the host says anything, the assistant is off (never a guess). */
export const INDICATOR_OFF: IndicatorView = { kind: "off", label: "Assistant off" };

export function Indicator({ state }: { state: IndicatorView }) {
  return (
    <span class="indicator" data-part="indicator" data-kind={state.kind} role="status" aria-label={state.label}>
      <span class={`indicator-dot ${state.kind}`} data-part="indicator-dot" aria-hidden="true" />
      <span class="indicator-label">{state.label}</span>
    </span>
  );
}
