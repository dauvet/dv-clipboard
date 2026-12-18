import { Compartment, EditorState, type Range } from "@codemirror/state";
import { Decoration, EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, ViewPlugin } from "@codemirror/view";
import { bracketMatching, foldGutter, foldKeymap, HighlightStyle, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { json } from "@codemirror/lang-json";
import { search, searchKeymap } from "@codemirror/search";
import { tags } from "@lezer/highlight";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { lintGutter } from "@codemirror/lint";

const colors = HighlightStyle.define([
  { tag: tags.propertyName, color: "var(--key)" },
  { tag: tags.string, color: "var(--string)" },
  { tag: tags.number, color: "var(--number)" },
  { tag: tags.bool, color: "var(--bool)" },
  { tag: tags.null, color: "var(--null)", fontStyle: "italic" },
]);

// Only decorate visible syntax nodes. Brackets inside strings are never matched.
function rainbow(view: EditorView) {
  const marks: Range<Decoration>[] = [];
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(view.state).iterate({
      from, to,
      enter(node) {
        if (!/^[{}[\]]$/.test(node.name) || node.from < from || node.from >= to) return;
        let depth = 0;
        for (let p = node.node.parent; p; p = p.parent) {
          if (p.name === "Object" || p.name === "Array") depth++;
        }
        marks.push(Decoration.mark({ class: "json-depth-" + (depth % 6) }).range(node.from, node.to));
      },
    });
  }
  return Decoration.set(marks);
}

const brackets = ViewPlugin.fromClass(class {
  decorations;
  constructor(view: EditorView) { this.decorations = rainbow(view); }
  update(update: import("@codemirror/view").ViewUpdate) {
    if (update.viewportChanged || syntaxTree(update.state) !== syntaxTree(update.startState)) {
      this.decorations = rainbow(update.view);
    }
  }
}, { decorations: plugin => plugin.decorations });

export const wrapping = new Compartment();

export function createJsonEditor(parent: HTMLElement, doc: string, onEdit?: (value: string) => void) {
  return new EditorView({
    parent, doc,
    extensions: [
      EditorState.readOnly.of(!onEdit), EditorView.editable.of(!!onEdit),
      onEdit ? [
        history(), keymap.of([...historyKeymap, ...defaultKeymap]),
        EditorView.updateListener.of(update => {
          if (update.docChanged) onEdit(update.state.doc.toString());
        }),
      ] : [],
      EditorView.contentAttributes.of({ tabindex: "0", "aria-label": "JSON content" }),
      json(), syntaxHighlighting(colors), brackets, bracketMatching(),
      lineNumbers(), lintGutter(), highlightActiveLine(), highlightActiveLineGutter(),
      foldGutter({
        markerDOM(open) {
          const marker = document.createElement("span");
          marker.textContent = open ? "−" : "+";
          marker.title = open ? "Collapse" : "Expand";
          return marker;
        },
      }),
      search({ top: true }), keymap.of([...searchKeymap, ...foldKeymap]),
      wrapping.of([]),
    ],
  });
}
