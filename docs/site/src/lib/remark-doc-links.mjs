// docs/*.md link to each other as `install.md#ports` and to the repo as `../apps/…`: on the site
// the first become /docs/install/#ports, the rest open on GitHub.
import { visit } from "unist-util-visit";

const REPO = "https://github.com/ownwing-app/ownwing/blob/main/";

export function docLinks() {
  return (tree) => {
    // GitHub's alerts (`> [!WARNING]` on the first line of a quote) become a callout, as on GitHub
    visit(tree, "blockquote", (node) => {
      const text = node.children[0]?.type === "paragraph" ? node.children[0].children[0] : null;
      const m = text?.type === "text" && text.value.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*/);
      if (!m) return;
      text.value = text.value.slice(m[0].length);
      node.data = { ...node.data, hProperties: { className: ["callout", `callout-${m[1].toLowerCase()}`] } };
    });
    visit(tree, "link", (node) => {
      const url = node.url;
      if (/^[a-z]+:|^#|^\//i.test(url)) return;
      const [path, hash] = url.split("#");
      const doc = path.match(/^(?:\.\/)?([\w-]+)\.md$/);
      if (doc) node.url = `/docs/${doc[1]}/${hash ? `#${hash}` : ""}`;
      else node.url = REPO + path.replace(/^(\.\.\/)+/, "").replace(/^\.\//, "docs/") + (hash ? `#${hash}` : "");
    });
  };
}
