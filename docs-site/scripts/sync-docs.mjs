#!/usr/bin/env node
// Builds the site's pages from the repository's own Markdown, so the site has no second copy
// to keep in step. docs.config.json maps each source file (docs/**/*.md, packages/*/README.md,
// example/README.md) to a page. A page's `title` replaces the file's H1 as the page heading; `nav`
// is a shorter name for the sidebar and leaves the heading alone.
//
//   node scripts/sync-docs.mjs          write content/docs, public/synced and src/generated
//   node scripts/sync-docs.mjs --check  write nothing; fail on an unmapped doc, a missing
//                                       source, a page with no title or lead, or a relative
//                                       link or anchor that does not resolve
//
// The output is not committed (see .gitignore). `npm run dev`, `npm run build` and
// `npm run types:check` run the sync first.
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repo = resolve(site, '..');
const check = process.argv.includes('--check');
const config = JSON.parse(readFileSync(join(site, 'docs.config.json'), 'utf8'));
const blob = `https://github.com/${config.repo}/blob/${config.branch}/`;
const tree = `https://github.com/${config.repo}/tree/${config.branch}/`;

const errors = [];
const fail = (msg) => errors.push(msg);
const read = (rel) => readFileSync(join(repo, rel), 'utf8');
const isFile = (rel) => existsSync(join(repo, rel)) && statSync(join(repo, rel)).isFile();
const isDir = (rel) => existsSync(join(repo, rel)) && statSync(join(repo, rel)).isDirectory();

// ---- page map ------------------------------------------------------------------------------

/** source path -> { url, section, slug, title, nav } */
const pages = new Map();
pages.set(config.index, { url: '/docs', section: null, slug: 'index' });
for (const section of config.sections) {
  for (const page of section.pages) {
    if (!isFile(page.source)) {
      if (!page.optional) fail(`docs.config.json: ${page.source} does not exist`);
      continue;
    }
    if (pages.has(page.source)) fail(`docs.config.json: ${page.source} is listed twice`);
    pages.set(page.source, {
      url: `/docs/${section.slug}/${page.slug}`,
      section,
      slug: page.slug,
      title: page.title,
      nav: page.nav,
    });
  }
}
const excluded = new Map(config.excluded.map((e) => [e.source, e.reason]));

// Every Markdown file under docs/ and every package README is either a page or excluded by name.
const walk = (rel, out = []) => {
  for (const name of readdirSync(join(repo, rel)).sort()) {
    const p = posix.join(rel, name);
    if (isDir(p)) walk(p, out);
    else if (name.endsWith('.md')) out.push(p);
  }
  return out;
};
const packageReadmes = (isDir('packages') ? readdirSync(join(repo, 'packages')) : [])
  .sort()
  .map((name) => `packages/${name}/README.md`)
  .filter(isFile);
for (const file of [...walk('docs'), ...packageReadmes]) {
  if (!pages.has(file) && !excluded.has(file))
    fail(`${file} is neither a page nor excluded in docs-site/docs.config.json`);
}
for (const file of excluded.keys())
  if (!isFile(file)) fail(`docs.config.json excludes ${file}, which does not exist`);

// ---- Markdown helpers ----------------------------------------------------------------------

/** Calls fn(line, inFence) for each line; fenced code blocks are reported with inFence=true. */
function eachLine(text, fn) {
  let fence = null;
  return text.split('\n').map((line) => {
    const m = line.match(/^\s{0,3}(`{3,}|~{3,})/);
    if (fence) {
      if (m && m[1][0] === fence[0] && m[1].length >= fence.length && /^\s*[`~]+\s*$/.test(line))
        fence = null;
      return fn(line, true);
    }
    if (m) {
      fence = m[1];
      return fn(line, true);
    }
    return fn(line, false);
  });
}

/** Applies fn to the parts of a line that are not inside `code spans`. */
function outsideCode(line, fn) {
  return line
    .split(/(`+[^`]*`+)/g)
    .map((part, i) => (i % 2 ? part : fn(part)))
    .join('');
}

const plain = (md) =>
  md
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/<[^>]+>/g, '')
    .replace(/`([^`]*)`/g, '$1')
    .replace(/(\*\*|__)(.*?)\1/g, '$2')
    .replace(/\s+/g, ' ')
    .trim();

/** The anchor GitHub and rehype-slug give a heading. */
function slugger() {
  const seen = new Map();
  return (heading) => {
    const base = plain(heading)
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s_-]/gu, '')
      .replace(/\s/g, '-');
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n ? `${base}-${n}` : base;
  };
}

const anchorCache = new Map();
function anchorsOf(rel) {
  if (!anchorCache.has(rel)) {
    const slug = slugger();
    const set = new Set();
    eachLine(read(rel), (line, inFence) => {
      const h = !inFence && line.match(/^#{1,6}\s+(.*?)\s*#*\s*$/);
      if (h) set.add(slug(h[1]));
      for (const m of line.matchAll(/<a\s+(?:name|id)="([^"]+)"/g)) set.add(m[1]);
    });
    anchorCache.set(rel, set);
  }
  return anchorCache.get(rel);
}

function h1SlugOf(rel) {
  let title = null;
  eachLine(read(rel), (line, inFence) => {
    const h = !inFence && !title && line.match(/^#\s+(.*?)\s*$/);
    if (h) title = h[1];
  });
  return title ? slugger()(title) : null;
}

// ---- links ---------------------------------------------------------------------------------

const assets = new Map(); // repo path -> public path

/** Rewrites one link or image target found in `from`. Returns the new target. */
function rewrite(target, from, { image = false } = {}) {
  if (/^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(target)) return target; // absolute URL, mailto:
  const [pathPart, hash = ''] = target.split('#');
  if (!pathPart) {
    if (hash && !anchorsOf(from).has(decodeURIComponent(hash)))
      fail(`${from}: no heading for #${hash}`);
    // The H1 becomes the page title, so a link to it goes to the top of the page.
    return h1SlugOf(from) === hash ? '#' : target;
  }
  const rel = pathPart.startsWith('/')
    ? pathPart.slice(1)
    : posix.normalize(posix.join(posix.dirname(from), decodeURIComponent(pathPart)));
  const clean = rel.replace(/\/$/, '');
  if (clean.startsWith('..') || (!isFile(clean) && !isDir(clean))) {
    fail(`${from}: broken link ${target}`);
    return target;
  }
  if (image) {
    if (!assets.has(clean)) assets.set(clean, `/synced/${clean}`);
    return assets.get(clean);
  }
  const file = isDir(clean) && isFile(`${clean}/README.md`) ? `${clean}/README.md` : clean;
  if (hash && file.endsWith('.md') && !anchorsOf(file).has(decodeURIComponent(hash)))
    fail(`${from}: ${pathPart} has no heading for #${hash}`);
  const page = pages.get(file);
  if (page) return page.url + (hash && h1SlugOf(file) !== hash ? `#${hash}` : '');
  return (isDir(clean) ? tree : blob) + encodeURI(clean) + (hash ? `#${hash}` : '');
}

const linkPattern = /(!?)\[((?:[^\][]|\[[^\]]*\])*)\]\(\s*<?([^)\s>]+)>?(\s+"[^"]*")?\s*\)/g;
const rewriteLinks = (line, from) =>
  outsideCode(line, (part) =>
    part
      .replace(
        linkPattern,
        (_, bang, text, target, title = '') =>
          `${bang}[${text}](${rewrite(target, from, { image: Boolean(bang) })}${title})`
      )
      .replace(
        /(<(?:img|source)\b[^>]*?\s(?:src|srcset)=")([^"]+)(")/g,
        (_, a, target, c) => a + rewrite(target, from, { image: true }) + c
      )
      .replace(
        /(<a\b[^>]*?\shref=")([^"]+)(")/g,
        (_, a, target, c) => a + rewrite(target, from) + c
      )
  );

// ---- Markdown -> MDX -----------------------------------------------------------------------

// HTML that GitHub renders and MDX can take as JSX. Anything else that starts with "<" is text.
const tags =
  'a|b|br|code|dd|details|div|dl|dt|em|h[1-6]|hr|i|img|kbd|li|ol|p|picture|pre|source|span|strong|sub|summary|sup|table|tbody|td|th|thead|tr|ul';
const tagStart = new RegExp(`^<\\/?(?:${tags})(?=[\\s/>])`, 'i');
const voidTag = /<(br|hr|img|source)\b([^>]*?)\s*\/?>/gi;
const callouts = {
  NOTE: 'info',
  TIP: 'info',
  IMPORTANT: 'info',
  WARNING: 'warn',
  CAUTION: 'error',
};

function toMdx(text, from) {
  const body = text.replace(/<!--[\s\S]*?-->/g, '');
  const lines = eachLine(body, (line, inFence) => {
    // The highlighter has no grammar under these names; without the alias the build fails.
    if (inFence) return line.replace(/^(\s{0,3}(?:`{3,}|~{3,}))gradle\b/, '$1groovy');
    if (/^(import|export)\s/.test(line))
      fail(`${from}: a line starts with "${line.split(' ')[0]} ", which MDX reads as JavaScript`);
    return outsideCode(rewriteLinks(line, from), (part) =>
      part
        .replace(/<(https?:\/\/[^>\s]+)>/g, '[$1]($1)')
        .replace(voidTag, (_, tag, attrs) => `<${tag}${attrs} />`)
        .replace(/\sclass=/g, ' className=')
        .replace(/\s(?:style|align|valign)="[^"]*"/g, '')
        .replace(/[{}]/g, (c) => `\\${c}`)
        .replace(/</g, (c, i, s) => (tagStart.test(s.slice(i)) ? c : '\\<'))
    );
  });

  // GitHub alerts (> [!NOTE]) become callouts.
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^>\s*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*$/);
    if (!m) {
      out.push(lines[i]);
      continue;
    }
    const inner = [];
    while (i + 1 < lines.length && /^>/.test(lines[i + 1]))
      inner.push(lines[++i].replace(/^>\s?/, ''));
    out.push(`<Callout type="${callouts[m[1]]}">`, '', ...inner, '', '</Callout>');
  }
  return out.join('\n');
}

/** Splits a source file into title, lead paragraph and the rest. */
function split(rel) {
  const lines = read(rel).replace(/\r\n/g, '\n').split('\n');
  let i = 0;
  const skipBlank = () => {
    while (i < lines.length && !lines[i].trim()) i++;
  };
  skipBlank();
  const h1 = lines[i]?.match(/^#\s+(.*?)\s*$/);
  if (!h1) {
    fail(`${rel}: the first line must be an H1 (# Title)`);
    return null;
  }
  i++;
  // Badge rows under the H1 (package READMEs) stay at the top of the body.
  const badge = /^(?:\s*\[?!\[[^\]]*\]\([^)]*\)(?:\]\([^)]*\))?)+\s*$/;
  const badges = [];
  for (skipBlank(); i < lines.length && badge.test(lines[i]); skipBlank()) badges.push(lines[i++]);
  const start = i;
  const lead = [];
  while (
    i < lines.length &&
    lines[i].trim() &&
    !/^(#|```|~~~|\||[-*+]\s|\d+\.\s|>|<|!\[|\[!\[)/.test(lines[i])
  )
    lead.push(lines[i++]);
  if (!lead.length) {
    fail(`${rel}: the H1 must be followed by a lead paragraph`);
    return null;
  }
  const leadMd = lead.join(' ');
  // A lead with links, code or emphasis stays in the body, where it keeps them.
  const rich = /[`[\]<]|\*\*/.test(leadMd);
  return {
    title: plain(h1[1]),
    description: plain(leadMd),
    showLead: !rich,
    body: [...badges, '', ...lines.slice(rich ? start : i)].join('\n'),
  };
}

const frontMatter = (fields) =>
  ['---', ...Object.entries(fields).map(([k, v]) => `${k}: ${JSON.stringify(v)}`), '---', ''].join(
    '\n'
  );

// ---- build ---------------------------------------------------------------------------------

const files = new Map(); // output path under docs-site -> content

for (const [source, page] of pages) {
  const parts = split(source);
  if (!parts) continue;
  const mdx =
    frontMatter({
      // `title` names the page in the sidebar and in search; `heading` is what the page shows.
      title: page.nav ?? page.title ?? parts.title,
      heading: page.title ?? parts.title,
      description: parts.description,
      source,
      showLead: parts.showLead,
    }) +
    '\n' +
    toMdx(parts.body, source).replace(/^\n+/, '').replace(/\n*$/, '\n');
  const out = page.section ? `${page.section.slug}/${page.slug}.mdx` : 'index.mdx';
  files.set(`content/docs/${out}`, mdx);
}

const json = (value) => JSON.stringify(value, null, 2) + '\n';
files.set(
  'content/docs/meta.json',
  json({
    title: config.title,
    pages: ['index', ...config.sections.flatMap((s) => [`---${s.title}---`, `...${s.slug}`])],
  })
);
for (const section of config.sections)
  files.set(
    `content/docs/${section.slug}/meta.json`,
    json({
      title: section.title,
      pages: section.pages.filter((p) => pages.has(p.source)).map((p) => p.slug),
    })
  );

// The root README is not a page, but its links and anchors are checked with the rest.
if (isFile('README.md')) {
  const before = new Set(assets.keys());
  eachLine(read('README.md'), (line, inFence) =>
    inFence ? line : rewriteLinks(line, 'README.md')
  );
  for (const key of [...assets.keys()]) if (!before.has(key)) assets.delete(key);
}

if (errors.length) {
  console.error(errors.map((e) => `sync: ${e}`).join('\n'));
  process.exit(1);
}

if (check) {
  console.log(`sync ok: ${pages.size} pages, ${excluded.size} excluded, links and anchors resolve`);
  process.exit(0);
}

for (const dir of ['content/docs', 'public/synced', 'src/generated'])
  rmSync(join(site, dir), { recursive: true, force: true });
for (const [out, content] of files) {
  mkdirSync(dirname(join(site, out)), { recursive: true });
  writeFileSync(join(site, out), content);
}
for (const [from, to] of assets) {
  const dest = join(site, 'public', to);
  mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(join(repo, from), dest);
}
console.log(`sync: wrote ${pages.size} pages and ${assets.size} assets`);
