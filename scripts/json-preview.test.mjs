// node --experimental-strip-types --test scripts/json-preview.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { formatJson, isJson, looksLikeJson } from "../src/lib/json.ts";
import { firstJsonProblem } from "../src/lib/jsonValidation.ts";

test("offers preview for incomplete JSON without accepting it as valid", () => {
  for (const text of ['  {"title":', '[1,]', '"title": "S"}', '{a:1}', '{"x":/*comment*/2}']) {
    assert.ok(looksLikeJson(text));
    assert.ok(firstJsonProblem(text));
  }
  for (const text of ["", "plain text", "https://example.com", "function test() {}"]) {
    assert.equal(looksLikeJson(text), false);
  }
});

test("points to the next key when a comma is missing and clears after repair", () => {
  const text = '{\n  "glossary": {\n    "title": "example glossary"\n\t\t"GlossDiv": {}\n  }\n}';
  const issue = firstJsonProblem(text);
  assert.equal(issue.from, text.indexOf('"GlossDiv"'));
  assert.match(issue.message, /comma/);
  assert.equal(firstJsonProblem(text.slice(0, issue.from) + "," + text.slice(issue.from)), null);
});

test("locates trailing commas and missing closing delimiters", () => {
  for (const text of ['{"id":1,\n}', '[1, ]']) {
    const issue = firstJsonProblem(text);
    assert.equal(text.slice(issue.from, issue.to), ",");
    assert.match(issue.message, /trailing comma/);
  }
  for (const text of ['{"id":1', '[1']) {
    assert.equal(firstJsonProblem(text).from, text.length);
  }
});

test("recognizes complete JSON only", () => {
  for (const value of ['{"x":[]}', ' [1] ', 'null', 'false', '0', '"a"']) assert.ok(isJson(value));
  for (const value of ["", "text", "{x:1}", "[1,]", "true false"]) assert.ok(!isJson(value));
});

test("whitespace formatting preserves keys, escapes and number tokens", () => {
  const input = String.raw`{"id":90071992547409931234,"id":-0.10e+6,"s":" \",:{} [] \\ ","nested":[{},[]]}`
  for (const indent of [2, 4]) {
    const pretty = formatJson(input, indent);
    assert.deepEqual(JSON.parse(pretty), JSON.parse(input));
    assert.equal(formatJson(pretty, 0), input);
    assert.equal(formatJson(pretty, indent), pretty);
  }
});

test("indents arrays and keeps empty containers inline", () => {
  assert.equal(formatJson('[1,{"k":[]}]', 2), '[\n  1,\n  {\n    "k": []\n  }\n]');
});
