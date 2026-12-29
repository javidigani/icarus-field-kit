// Shows Markdown, such as release notes, as formatted text. The marked library only reads it here:
// every piece goes into the page through el(), so nothing from outside ever runs as HTML.
// "&amp;" and the like stand for one character each.
const plain = text => text.replace(/&(#\d+|#x[\da-f]+|\w+);/gi, one => new DOMParser().parseFromString(one, "text/html").body.textContent);
const withoutTags = html => plain(html.replace(/<!--[\s\S]*?-->|<\/?[a-z][^>]*>/gi, ""));

function link(href, title, ...content) {
  if (!/^https:\/\//i.test(href)) return el("span", {}, ...content);
  return el("a", { href, title: title || href, onclick: e => { e.preventDefault(); openLink(href); } }, ...content);
}

const nodes = tokens => (tokens ?? []).flatMap(node);

function node(t) {
  const inside = () => t.tokens ? nodes(t.tokens) : [plain(t.text)];
  switch (t.type) {
    case "space": case "def": return [];
    case "paragraph": return [el("p", {}, ...inside())];
    case "heading": return [el("h" + Math.min(t.depth + 2, 6), {}, ...inside())]; // below the dialog's own title
    case "code": return [el("pre", {}, el("code", {}, t.text))];
    case "codespan": return [el("code", {}, t.text)];
    case "blockquote": return [el("blockquote", {}, ...inside())];
    case "hr": return [el("hr")];
    case "br": return [el("br")];
    case "strong": case "em": case "del": return [el(t.type, {}, ...inside())];
    case "link": return [link(t.href, t.title, ...inside())];
    case "image": return [link(t.href, t.title, plain(t.text) || "Picture")]; // the window loads nothing from outside
    case "list": return [el(t.ordered ? "ol" : "ul", t.ordered ? { start: t.start } : {}, ...t.items.map(i =>
      el("li", {}, i.task && !i.tokens.some(x => x.type === "checkbox" || x.tokens?.[0]?.type === "checkbox") && box(i.checked), ...nodes(i.tokens))))];
    case "checkbox": return [box(t.checked)];
    case "table": {
      const line = (tag, cells) => el("tr", {}, ...cells.map((c, i) => {
        const cell = el(tag, {}, ...nodes(c.tokens));
        if (t.align[i]) cell.className = t.align[i];
        return cell;
      }));
      return [el("table", {}, el("thead", {}, line("th", t.header)), el("tbody", {}, ...t.rows.map(r => line("td", r))))];
    }
    case "html": {
      if (/^<br\s*\/?>$/i.test(t.text.trim())) return [el("br")];
      const text = withoutTags(t.text).trim();
      return text ? [t.block ? el("p", {}, text) : text] : [];
    }
    case "text": case "escape": return inside();
    default: return [t.raw];
  }
}
const box = checked => el("input", { type: "checkbox", checked: !!checked, disabled: true });

// A single new line stays a new line, as in GitHub's own release notes.
const markdown = text => el("div", { className: "markdown" }, ...nodes(marked.lexer(text, { gfm: true, breaks: true })));
