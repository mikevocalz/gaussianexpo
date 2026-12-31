#!/usr/bin/env node
// Checks that run in CI after `next build`:
//  1. every page written by sync-docs.mjs has a title, a description and a source,
//  2. every /docs link in the pages resolves to a page,
//  3. llms.txt, the search index, the sitemap and robots.txt are in the build,
//  4. every root-relative href and src in the built HTML carries the base path and points at a
//     file in the export (a link that ignores DOCS_BASE_PATH works locally and 404s on Pages).
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const docs = join(site, 'content/docs');
const out = join(site, 'out');
const basePath = (process.env.DOCS_BASE_PATH ?? '').replace(/\/+$/, '');
const errors = [];

const walk = (dir, files = []) => {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    statSync(p).isDirectory() ? walk(p, files) : files.push(p);
  }
  return files;
};

if (!existsSync(docs)) {
  console.error('content check: content/docs is missing; run `npm run sync` first');
  process.exit(1);
}

const mdx = walk(docs).filter((f) => f.endsWith('.mdx'));
const pages = new Set();
for (const f of mdx) {
  let rel = relative(docs, f).replace(/\.mdx$/, '');
  rel = rel === 'index' ? '' : rel.replace(/\/index$/, '');
  pages.add('/docs' + (rel ? '/' + rel : ''));
}
for (const f of mdx) {
  const text = readFileSync(f, 'utf8');
  const fm = text.match(/^---\n([\s\S]*?)\n---/);
  for (const key of ['title', 'description', 'source'])
    if (!fm || !new RegExp(`^${key}: ".+"$`, 'm').test(fm[1]))
      errors.push(`missing ${key}: ${relative(site, f)}`);
  for (const m of text.matchAll(/\]\((\/docs[^)#\s]*)(#[^)]*)?\)|href="(\/docs[^"#]*)/g)) {
    const target = (m[1] ?? m[3]).replace(/\/$/, '');
    if (!pages.has(target)) errors.push(`broken link ${target} in ${relative(site, f)}`);
  }
}

let checkedLinks = 0;
if (existsSync(out)) {
  for (const need of [
    'index.html',
    'docs.html',
    'llms.txt',
    'llms-full.txt',
    'api/search',
    'sitemap.xml',
    'robots.txt',
  ])
    if (!existsSync(join(out, need))) errors.push(`missing build output: out/${need}`);
  for (const page of pages)
    if (!existsSync(join(out, `${page.slice(1)}.html`)))
      errors.push(`page ${page} is not in the build`);

  const inExport = (path) =>
    ['', '.html', '/index.html'].some((suffix) => {
      const p = join(out, path + suffix);
      return existsSync(p) && statSync(p).isFile();
    });
  for (const f of walk(out).filter((f) => f.endsWith('.html'))) {
    const html = readFileSync(f, 'utf8');
    const seen = new Set();
    for (const m of html.matchAll(/\s(?:href|src)="(\/[^"/][^"]*)"/g)) {
      const url = m[1].split(/[?#]/)[0];
      if (seen.has(url)) continue;
      seen.add(url);
      checkedLinks++;
      if (basePath && url !== basePath && !url.startsWith(basePath + '/')) {
        errors.push(`out/${relative(out, f)}: ${url} does not start with ${basePath}`);
        continue;
      }
      const path = decodeURIComponent(url.slice(basePath.length)) || '/index.html';
      if (!inExport(path)) errors.push(`out/${relative(out, f)}: ${url} is not in the export`);
    }
  }
}

if (errors.length) {
  console.error([...new Set(errors)].map((e) => `content check: ${e}`).join('\n'));
  process.exit(1);
}
console.log(
  `content ok: ${pages.size} pages` +
    (existsSync(out) ? `, build output and ${checkedLinks} internal URLs checked` : '')
);
