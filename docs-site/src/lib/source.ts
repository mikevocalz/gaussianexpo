import { llms, loader } from "fumadocs-core/source";
import { docsRoute, withBase } from "./shared";
import { defineDocs } from "fumadocs-mdx/macro";
import { metaSchema, pageSchema } from "fumadocs-core/source/schema";
import { z } from "zod";

const docs = defineDocs({
  dir: "content/docs",
  docs: {
    // Written by scripts/sync-docs.mjs. `source` is the repository file a page is built from,
    // `heading` is the page's own title (`title` may be a shorter sidebar name), and `showLead`
    // is false when the lead paragraph stays in the body.
    schema: pageSchema.extend({
      source: z.string(),
      heading: z.string(),
      showLead: z.boolean().default(true),
    }),
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: {
    schema: metaSchema,
  },
});

// See https://fumadocs.dev/docs/headless/source-api for more info
export const source = loader({
  baseUrl: docsRoute,
  source: docs.toFumadocsSource(),
  plugins: [],
});

export const docsLlms = llms(source, {
  renderPage: async (page) => `# ${page.data.heading} (${withBase(page.url)})

${await page.data.getText("processed")}`,
  // link to the files under `/llms.mdx`
  renderUrl: (item) =>
    withBase(
      /^\/.*\.(md|txt)$/.test(item.url) ? `/llms.mdx${item.url}` : item.url,
    ),
});
