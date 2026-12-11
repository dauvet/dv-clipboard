import ts from "typescript";
import type { Plugin } from "vite";

export const mermaidGrammarModule = "virtual:mermaid-grammar";

export function splitMermaidGrammar(): Plugin {
  const modules = new Map<string, string>();

  return {
    name: "split-mermaid-grammar",
    apply: "build",
    resolveId(id) {
      if (modules.has(id)) return `\0${id}`;
    },
    load(id) {
      if (id.startsWith(`\0${mermaidGrammarModule}`)) return modules.get(id.slice(1));
    },
    transform(code, id) {
      if (!id.includes("/@mermaid-js/parser/dist/") || !code.includes("loadGrammarFromJson")) {
        return;
      }

      // Mermaid publishes the parser and its generated grammar tables as one module.
      // Move the static tables into their own chunk without changing the parser API.
      const source = ts.createSourceFile(id, code, ts.ScriptTarget.Latest, false, ts.ScriptKind.JS);
      const tables: { name: string; literal: ts.StringLiteralLike }[] = [];
      function visit(node: ts.Node) {
        if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)
            && node.expression.text === "loadGrammarFromJson"
            && node.arguments.length === 1 && ts.isStringLiteralLike(node.arguments[0])) {
          tables.push({ name: `grammar${tables.length}`, literal: node.arguments[0] });
        }
        ts.forEachChild(node, visit);
      }
      visit(source);
      if (!tables.length) return;

      const moduleId = `${mermaidGrammarModule}:${id}`;
      // Accessors keep the minifier from inlining the large string exports back into the parser.
      modules.set(moduleId, tables.map(({ name, literal }) =>
        `export function ${name}() { return ${JSON.stringify(literal.text)}; }`
      ).join("\n"));
      const names = tables.map(({ name }) => name).join(", ");
      let parser = code;
      for (const { name, literal } of tables.reverse()) {
        parser = parser.slice(0, literal.getStart(source)) + `${name}()` + parser.slice(literal.end);
      }
      return { code: `import { ${names} } from ${JSON.stringify(moduleId)};\n${parser}`, map: null };
    },
  };
}
