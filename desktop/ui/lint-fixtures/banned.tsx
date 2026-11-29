// Lint fixture: every line marked `banned` must be flagged by eslint.config.js,
// and nothing else in this file. Checked by scripts/lint-check.mjs; never built.
const el = document.createElement("div");
const text = "<img src=x onerror=alert(1)>";

el.innerHTML = text; // banned
el.outerHTML = text; // banned
el.insertAdjacentHTML("beforeend", text); // banned
document.write(text); // banned
document.writeln(text); // banned
el["innerHTML"] = text; // banned
const { innerHTML } = el; // banned
el.setHTMLUnsafe(text); // banned
document.createRange().createContextualFragment(text); // banned
export const a = <div dangerouslySetInnerHTML={{ __html: text }} />; // banned
export const b = { dangerouslySetInnerHTML: { __html: text } }; // banned

// Allowed: text goes in as text.
el.textContent = text;
el.append(document.createTextNode(text));
export const c = <p>{text}</p>;
export { innerHTML };
