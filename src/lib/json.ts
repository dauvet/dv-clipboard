// Keep likely objects and arrays available for repair, even if parsing fails.
export function looksLikeJson(source: string): boolean {
  return /^\s*(?:[\[{]|"[^"\r\n]+"\s*:)/.test(source) || isJson(source);
}

export function isJson(source: string): boolean {
  if (!/^\s*[\[{"\d\-tfn]/.test(source)) return false;
  try {
    JSON.parse(source);
    return true;
  } catch {
    return false;
  }
}

// Input has already passed JSON.parse. Only rewrite whitespace between tokens.
// Re-serializing JS values would round long IDs and discard duplicate keys.
export function formatJson(source: string, spaces: number): string {
  let depth = 0;
  let previous = "";
  let result = "";
  const newline = () => spaces ? "\n" + " ".repeat(Math.min(depth, 100) * spaces) : "";
  for (const [token] of source.matchAll(/"(?:[^"\\]|\\.)*"|[{}\[\],:]|[^\s{}\[\],:"]+/g)) {
    const closing = token === "}" || token === "]";
    const opened = previous === "{" || previous === "[";
    if (closing) depth--;
    if (previous === "," || closing !== opened) result += newline();
    if (previous === ":" && spaces) result += " ";
    result += token;
    if (token === "{" || token === "[") depth++;
    previous = token;
  }
  return result;
}
