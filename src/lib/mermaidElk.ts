import ELK, { type ELK as LayoutEngine } from "elkjs/lib/elk-api.js";
import workerUrl from "elkjs/lib/elk-worker.min.js?url&no-inline";

let engine: LayoutEngine | undefined;

// Mermaid creates an ELK instance per diagram. Reuse the preview window's worker.
export default class MermaidElk {
  layout: LayoutEngine["layout"] = (graph, options) => {
    engine ??= new ELK({ workerUrl });
    // Mermaid includes render-time callbacks on the graph. ELK takes JSON data.
    const graphData: typeof graph = JSON.parse(JSON.stringify(graph));
    return engine.layout(graphData, options);
  };
}
