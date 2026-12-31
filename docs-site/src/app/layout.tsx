import type { Metadata } from "next";
import { Provider } from "@/components/provider";
import { mono, sans } from "./fonts";
import "./global.css";
import "./docs.css";
import "./home.css";

export const metadata: Metadata = {
  // Origin only: Open Graph URLs resolve against it. The base path is already in each URL.
  metadataBase: new URL(process.env.DOCS_SITE_URL ?? "http://localhost:3000"),
  title: { default: "GaussianExpo", template: "%s | GaussianExpo" },
  description:
    "Documentation for GaussianExpo: native Gaussian splat avatars for React Native, with a Rust engine and Nitro v1 bindings.",
};

export default function Layout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="en"
      className={`${sans.variable} ${mono.variable}`}
      suppressHydrationWarning
    >
      <body className="flex flex-col min-h-screen">
        <Provider>{children}</Provider>
      </body>
    </html>
  );
}
