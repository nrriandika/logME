// A small Markdown renderer for previews. Notes are untrusted input to this window, so
// everything is escaped first and only the tags written below can appear in the output.

const escape = (text: string) =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function inline(text: string): string {
  // Code is taken out first so that nothing inside it is formatted.
  const code: string[] = [];
  let out = escape(text).replace(/(`+)(.+?)\1/g, (_, __, body: string) => `\u0000${code.push(body) - 1}\u0000`);
  out = out
    .replace(/\\([\\`*_{}[\]()#+\-.!|~&])/g, (_, c: string) => `&#${c.charCodeAt(0)};`)
    .replace(/!?\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, target: string, label?: string) =>
      /^\d{4}-\d{2}-\d{2}$/.test(target)
        ? `<a href="#logs/${target}">${label ?? target}</a>`
        : `<span class="wikilink">${label ?? target}</span>`,
    )
    // Web links are shown but not followed: the app has no reason to go online.
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, '<span class="wikilink" title="$2">$1</span>')
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^\w*])\*([^*\s](?:[^*]*[^*\s])?)\*(?![\w*])/g, "$1<em>$2</em>")
    .replace(/(^|[^\w])_([^_\s](?:[^_]*[^_\s])?)_(?!\w)/g, "$1<em>$2</em>")
    .replace(/~~(.+?)~~/g, "<del>$1</del>")
    .replace(/(^|[\s(])#([\p{L}\d_/-]*[\p{L}_/-][\p{L}\d_/-]*)/gu, '$1<span class="tag">#$2</span>');
  return out.replace(/\u0000(\d+)\u0000/g, (_, i: string) => `<code>${code[Number(i)] ?? ""}</code>`);
}

const LIST = /^(\s*)(?:[-*+]|(\d+)[.)])\s+(.*)$/;
const FENCE = /^ {0,3}(`{3,}|~{3,})/;
const HEADING = /^ {0,3}(#{1,6})\s+(.*?)\s*#*$/;

const splitRow = (line: string) =>
  line.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((c) => c.trim());

/** `shift` lowers headings so that they fit below the page's own. */
export function render(markdown: string, shift = 0): string {
  const lines = markdown
    .replace(/^\uFEFF/, "")
    .replace(/\u0000/g, "")
    .replace(/\r\n?/g, "\n")
    .replace(/^---\n[\s\S]*?\n---(?:\n|$)/, "")
    .split("\n");
  const html: string[] = [];
  let i = 0;
  const at = (n: number) => lines[n] ?? "";
  const startsBlock = (line: string) =>
    !line.trim() || HEADING.test(line) || FENCE.test(line) || LIST.test(line) || /^\s*(>|<!--|\|)/.test(line);

  while (i < lines.length) {
    const line = at(i);
    const fence = FENCE.exec(line)?.[1];
    const heading = HEADING.exec(line);
    if (!line.trim()) {
      i++;
    } else if (/^\s*<!--/.test(line)) {
      while (i < lines.length && !at(i).includes("-->")) i++;
      i++;
    } else if (fence) {
      const body: string[] = [];
      for (i++; i < lines.length && !at(i).trim().startsWith(fence); i++) body.push(at(i));
      i++;
      html.push(`<pre><code>${escape(body.join("\n"))}</code></pre>`);
    } else if (heading) {
      const level = Math.min(6, heading[1]!.length + shift);
      html.push(`<h${level}>${inline(heading[2]!)}</h${level}>`);
      i++;
    } else if (/^\s*([-*_])(?:\s*\1){2,}\s*$/.test(line)) {
      html.push("<hr>");
      i++;
    } else if (/^\s*>/.test(line)) {
      const body: string[] = [];
      for (; i < lines.length && /^\s*>/.test(at(i)); i++) body.push(at(i).replace(/^\s*> ?/, ""));
      html.push(`<blockquote>${render(body.join("\n"), shift)}</blockquote>`);
    } else if (/^\s*\|/.test(line) && /^\s*\|?[\s:|-]+$/.test(at(i + 1)) && at(i + 1).includes("-")) {
      const right = splitRow(at(i + 1)).map((c) => c.endsWith(":"));
      const row = (cells: string[], tag: string) =>
        `<tr>${cells.map((c, n) => `<${tag}${right[n] ? ' class="number"' : ""}>${inline(c)}</${tag}>`).join("")}</tr>`;
      const head = row(splitRow(line), "th");
      const body: string[] = [];
      for (i += 2; i < lines.length && /^\s*\|/.test(at(i)); i++) body.push(row(splitRow(at(i)), "td"));
      html.push(`<table><thead>${head}</thead><tbody>${body.join("")}</tbody></table>`);
    } else if (LIST.test(line)) {
      const block: string[] = [];
      for (; i < lines.length && at(i).trim() && (LIST.test(at(i)) || /^\s/.test(at(i))); i++) block.push(at(i));
      html.push(list(block));
    } else {
      const body = [line];
      for (i++; i < lines.length && !startsBlock(at(i)); i++) body.push(at(i));
      html.push(`<p>${body.map(inline).join("<br>")}</p>`);
    }
  }
  return html.join("\n");
}

const width = (space: string) => space.replace(/\t/g, "    ").length;

function list(lines: string[]): string {
  const first = LIST.exec(lines[0]!)!;
  const base = width(first[1]!);
  const tag = first[2] ? "ol" : "ul";
  const items: { text: string; children: string[] }[] = [];
  for (const line of lines) {
    const match = LIST.exec(line);
    const current = items.at(-1);
    if (match && (width(match[1]!) <= base || !current)) items.push({ text: match[3]!, children: [] });
    else if (match || current!.children.length) current!.children.push(line);
    else current!.text += ` ${line.trim()}`;
  }
  const body = items.map(({ text, children }) => {
    const task = /^\[(.)\]\s+(.*)$/.exec(text);
    const nested = children.length ? list(children) : "";
    if (!task) return `<li>${inline(text)}${nested}</li>`;
    const [mark, label] = { " ": ["", "Open"], ">": ["&gt;", "Moved"], "-": ["-", "Cancelled"] }[task[1]!] ?? ["x", "Done"];
    return `<li class="check"><span class="box" role="img" aria-label="${label}">${mark}</span>${inline(task[2]!)}${nested}</li>`;
  });
  return `<${tag}>${body.join("")}</${tag}>`;
}
