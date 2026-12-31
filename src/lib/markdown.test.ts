import { describe, expect, test } from "vitest";
import { inline, render } from "./markdown";

describe("untrusted content", () => {
  test.each([
    "<img src=x onerror=alert(1)>",
    "[[<script>alert(1)</script>]]",
    '[x](javascript:alert(1)"onmouseover="alert(1))',
    '[[a"onclick="x|b]]',
    "`<b>`",
    "| <i>a</i> |\n| --- |\n| <u>b</u> |",
    "```html\n<iframe src=x></iframe>\n```",
    "# <svg onload=x>",
  ])("%s produces no foreign tags or attributes", (source) => {
    const html = render(source);
    expect(html).not.toMatch(/<(img|script|b|i|u|iframe|svg)\b/);
    expect(html).not.toMatch(/<[^>]*\s(on\w+|href="(?!#logs\/))/);
  });
});

test("wiki links to days are navigable, others are not", () => {
  expect(inline("[[2027-01-04]] [[GIS|the map]]")).toBe(
    '<a href="#logs/2027-01-04">2027-01-04</a> <span class="wikilink">the map</span>',
  );
});

test("inline formatting leaves code, identifiers and escapes alone", () => {
  expect(inline("**a** `**b**` snake_case_name 2*3*4 \\# x")).toBe(
    "<strong>a</strong> <code>**b**</code> snake_case_name 2*3*4 &#35; x",
  );
  expect(inline("#win at #2027 a#b")).toBe('<span class="tag">#win</span> at #2027 a#b');
});

test("blocks", () => {
  expect(render("---\na: b\n---\n\n# T\n\none\ntwo\n\n<!-- hidden\nstill -->\nafter", 1)).toBe(
    "<h2>T</h2>\n<p>one<br>two</p>\n<p>after</p>",
  );
  expect(render("- a\n\t- b\n- [x] c\n- [>] d")).toBe(
    '<ul><li>a<ul><li>b</li></ul></li><li class="check"><span class="box" role="img" aria-label="Done">x</span>c</li>' +
      '<li class="check"><span class="box" role="img" aria-label="Moved">&gt;</span>d</li></ul>',
  );
  expect(render("| A | N |\n| --- | ---: |\n| x \\| y | 2 |")).toContain('<td>x &#124; y</td><td class="number">2</td>');
});

test("unfinished syntax terminates", () => {
  for (const source of ["```\nopen", "<!-- open", "| a", "- ", "> ", "[[", "**"]) expect(typeof render(source)).toBe("string");
});
