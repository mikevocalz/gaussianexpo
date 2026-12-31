# GaussianExpo documentation site

A Fumadocs site (Next.js, static export) for GaussianExpo, deployed to GitHub Pages at `https://mikevocalz.github.io/gaussianexpo/`. It shares the NYC Tron UI design and the build and check scripts with the [expo-pico docs site](https://github.com/mikevocalz/expo-pico/tree/main/docs-site).

## Run it

```sh
cd docs-site
npm ci
npm run dev      # syncs the docs, then serves http://localhost:3000
```

## Where the pages come from

The site has no copy of the docs. `scripts/sync-docs.mjs` reads `docs.config.json` and turns each listed file into a page:

- every Markdown file under `docs/`,
- `packages/*/README.md`,
- `example/README.md`,
- the root `README.md`, which is the `/docs` index.

Every Markdown file under `docs/` and every package README must be listed as a page or excluded with a reason, or `npm run sync:check` fails. The same check fails on a relative link or anchor that does not resolve. The synced output (`content/docs`, `public/synced`, `src/generated`) is not committed.

The home page reads the package version, the example's Expo, React Native and Nitro pins, and `GAUSSIAN_ABI_VERSION` at build time (`src/lib/site-data.ts`), so it cannot drift from the code.

## Checks

| Command                 | What it checks                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------- |
| `npm run sync:check`    | Every doc is a page or excluded; links and anchors resolve                          |
| `npm run lint`          | ESLint                                                                              |
| `npm run types:check`   | TypeScript, after a sync                                                            |
| `npm run build`         | The static export in `out/`                                                         |
| `npm run check:content` | Front matter, links in the built HTML, and that every internal URL is in the export |
| `npm run check:search`  | The search trigger is the same control in both layouts                              |

CI runs all of them on pull requests that touch the site or its sources (`.github/workflows/docs-site.yml`). Pushes to `main` deploy through `.github/workflows/docs-pages.yml`, which builds with `DOCS_BASE_PATH=/gaussianexpo` because Project Pages serves the site under the repository name.
