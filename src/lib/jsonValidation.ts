import { printParseErrorCode, visit } from "jsonc-parser";

const messages: Record<string, string> = {
  InvalidSymbol: "Unexpected token. Use double quotes for keys and strings.",
  InvalidNumberFormat: "Invalid JSON number.",
  PropertyNameExpected: "Expected a property name in double quotes.",
  ValueExpected: "Expected a JSON value.",
  ColonExpected: "Insert a colon after the property name.",
  CommaExpected: "Insert a comma before this token.",
  CloseBraceExpected: "Missing closing brace }.",
  CloseBracketExpected: "Missing closing bracket ].",
  EndOfFileExpected: "Unexpected text after the JSON value.",
  InvalidCommentToken: "Remove the comment. JSON does not support comments.",
  UnexpectedEndOfString: "Missing closing double quote.",
  UnexpectedEndOfNumber: "Incomplete number.",
  InvalidUnicode: "Invalid Unicode escape.",
  InvalidEscapeCharacter: "Invalid escape sequence.",
  InvalidCharacter: "Unexpected character in string.",
};

export interface JsonProblem {
  from: number;
  to: number;
  message: string;
}

// Offsets are in the editor's LF-normalized text. Stop at the first error to
// avoid reporting cascades caused by one missing delimiter.
export function firstJsonProblem(text: string): JsonProblem | null {
  try {
    JSON.parse(text);
    return null;
  } catch (error) {
    const stop = {};
    let issue: JsonProblem | undefined;
    try {
      visit(text, {
        onError(code, offset, length) {
          let from = offset;
          let message = messages[printParseErrorCode(code)] ?? "Invalid JSON syntax.";
          if (text[offset] === "}" || text[offset] === "]") {
            let prev = offset - 1;
            while (prev >= 0 && /\s/.test(text[prev])) prev--;
            if (text[prev] === ",") {
              from = prev;
              length = 1;
              message = "Remove the trailing comma.";
            }
          }
          issue = { from, to: from + length, message };
          throw stop;
        },
      }, { disallowComments: true, allowTrailingComma: false });
    } catch (cause) {
      if (cause !== stop && !(cause instanceof RangeError)) throw cause;
    }
    if (issue) return issue;
    const message = error instanceof Error ? error.message : "Invalid JSON.";
    const from = Math.min(text.length, Number(/position (\d+)/.exec(message)?.[1] ?? 0));
    return { from, to: Math.min(from + 1, text.length), message };
  }
}
