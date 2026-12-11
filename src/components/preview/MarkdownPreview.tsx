import { useEffect, useMemo, useRef } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";

const MERMAID_HEADERS = new Set([
  "flowchart", "flowchart-elk", "graph", "sequencediagram", "classdiagram",
  "classdiagram-v2", "statediagram", "statediagram-v2", "erdiagram", "gantt",
  "pie", "journey", "gitgraph", "mindmap", "timeline", "quadrantchart",
  "requirement", "requirementdiagram", "c4context", "c4container", "c4component",
  "c4dynamic", "c4deployment", "sankey", "sankey-beta", "xychart", "xychart-beta",
  "block", "block-beta", "packet", "packet-beta", "kanban", "architecture-beta",
  "radar-beta", "treemap", "treeview-beta", "ishikawa", "ishikawa-beta",
  "venn-beta", "wardley-beta", "cynefin-beta", "usecase-beta", "eventmodeling",
  "railroad-beta", "railroad-ebnf-beta", "railroad-abnf-beta", "railroad-peg-beta",
  "agentflow", "agentflow-beta", "swimlane-beta",
]);

function hasMermaidHeader(source: string) {
  // Skip Mermaid configuration and comments before checking the diagram declaration.
  const body = source.trimStart()
    .replace(/^---[ \t]*\r?\n(?:[^\n]*\n)*?---[ \t]*(?:\r?\n|$)/, "")
    .trimStart()
    .replace(/^(?:%%(?:\{[\s\S]*?\}%%|[^\r\n]*)\s*)+/, "");
  const header = /^[\w-]+(?=[\s;:]|$)/.exec(body)?.[0];
  return header !== undefined && MERMAID_HEADERS.has(header.toLowerCase());
}

function initializeMermaid() {
  return import("mermaid").then(({ default: mermaid }) => {
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      suppressErrorRendering: true,
      htmlLabels: false,
    });
    return mermaid;
  });
}

let mermaidLoader: ReturnType<typeof initializeMermaid> | undefined;
let nextDiagramId = 0;

async function renderDiagram(source: string) {
  const mermaid = await (mermaidLoader ??= initializeMermaid());
  const staging = document.createElement("div");
  staging.className = "mermaid-staging";
  staging.setAttribute("aria-hidden", "true");
  document.body.append(staging);

  try {
    const { svg } = await mermaid.render(
      `dv-mermaid-${++nextDiagramId}`,
      source,
      staging,
    );

    // SVG image mode isolates diagram markup and styles from the preview document.
    const image = document.createElement("img");
    image.className = "mermaid-diagram";
    const diagram = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
    image.alt = diagram.querySelector("title")?.textContent || "Mermaid diagram";
    const width = Number(diagram.getAttribute("viewBox")?.trim().split(/\s+/)[2]);
    if (width > 0) image.width = Math.ceil(width);
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    await image.decode();
    return image;
  } finally {
    staging.remove();
  }
}

export function MarkdownPreview({ source }: { source: string }) {
  const body = useRef<HTMLDivElement>(null);
  const markup = useMemo(
    () => ({ __html: DOMPurify.sanitize(marked.parse(source, { async: false })) }),
    [source],
  );

  useEffect(() => {
    const container = body.current;
    if (!container) return;
    const blocks = container.querySelectorAll<HTMLElement>(
      'pre > code[class~="language-mermaid" i]',
    );
    const standalone = blocks.length === 0 && hasMermaidHeader(source);
    if (!standalone && blocks.length === 0) return;

    let active = true;
    void (async () => {
      if (standalone) {
        try {
          const image = await renderDiagram(source.trim());
          if (active) container.replaceChildren(image);
        } catch {
          // A matching header can also be ordinary Markdown. Keep its preview.
        }
        return;
      }

      for (const code of blocks) {
        const block = code.parentElement;
        if (!active || !block) return;

        try {
          const image = await renderDiagram(code.textContent ?? "");
          if (active) block.replaceWith(image);
        } catch {
          if (active) {
            const message = document.createElement("p");
            message.textContent = "Could not render this Mermaid diagram. The source is shown below.";
            block.before(message);
          }
        }
      }
    })();

    return () => { active = false; };
  }, [markup, source]);

  return (
    <div
      ref={body}
      className="markdown-body p-6 max-w-3xl mx-auto select-text"
      dangerouslySetInnerHTML={markup}
    />
  );
}
