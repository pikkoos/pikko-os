// Outside text (notification bodies, window titles, Wi-Fi names…) goes into
// the page as text nodes only. These rules ban every way of handing a string
// to the HTML parser; lint-fixtures/banned.tsx lists what must be flagged
// (checked by scripts/lint-check.mjs).
import tseslint from "typescript-eslint";

const markupProps = ["innerHTML", "outerHTML", "insertAdjacentHTML", "setHTMLUnsafe", "createContextualFragment"];
const markupRe = `/^(${markupProps.join("|")})$/`;
const message = "Insert outside text as text (textContent, text nodes or JSX children), never as markup.";

export default [
  { ignores: ["dist/**", "node_modules/**"] },
  {
    files: ["**/*.{ts,tsx,js,mjs}"],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { ecmaFeatures: { jsx: true } },
    },
    rules: {
      "no-restricted-properties": [
        "error",
        { object: "document", property: "write", message },
        { object: "document", property: "writeln", message },
        ...markupProps.map((property) => ({ property, message })),
      ],
      "no-restricted-syntax": [
        "error",
        { selector: `MemberExpression[computed=true][property.value=${markupRe}]`, message },
        { selector: `Property[key.name=${markupRe}]`, message },
        { selector: "JSXAttribute[name.name='dangerouslySetInnerHTML']", message },
        { selector: "Property[key.name='dangerouslySetInnerHTML']", message },
        { selector: "Property[key.value='dangerouslySetInnerHTML']", message },
      ],
      "no-eval": "error",
      "no-implied-eval": "error",
      "no-new-func": "error",
      "no-script-url": "error",
    },
  },
];
