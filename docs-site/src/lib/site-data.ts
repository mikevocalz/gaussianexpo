import { readFileSync } from "node:fs";
import { join } from "node:path";

// Read at build time (static export). Paths are relative to docs-site/, so every version the
// home page prints comes from the files the build itself uses.
const repo = join(process.cwd(), "..");
const text = (path: string) => readFileSync(join(repo, path), "utf8");
const json = (path: string) =>
  JSON.parse(text(path)) as Record<string, Record<string, string>>;

const first = (source: string, pattern: RegExp, what: string) => {
  const match = source.match(pattern);
  if (!match) throw new Error(`site-data: ${what} not found`);
  return match[1];
};

export interface Pins {
  version: string;
  expoSdk: string;
  reactNative: string;
  nitro: string;
  abi: string;
}

export function pins(): Pins {
  const pkg = JSON.parse(text("package.json")) as { version: string };
  const example = json("example/package.json").dependencies;
  return {
    version: pkg.version,
    expoSdk: example.expo.replace(/^[~^]/, "").split(".")[0],
    reactNative: example["react-native"].replace(/^[~^]/, ""),
    nitro: example["react-native-nitro-modules"],
    abi: first(
      text("crates/gaussian-engine/src/ffi.rs"),
      /GAUSSIAN_ABI_VERSION: u32 = (\d+)/,
      "C ABI version",
    ),
  };
}
