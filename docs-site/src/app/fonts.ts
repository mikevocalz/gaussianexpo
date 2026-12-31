import { Inter, JetBrains_Mono } from "next/font/google";

// The NYC Tron UI type: Inter for everything people read, a mono for commands and labels.
export const sans = Inter({
  subsets: ["latin"],
  display: "swap",
  variable: "--font-inter",
  fallback: ["Segoe UI", "Helvetica Neue", "Arial", "system-ui", "sans-serif"],
});

export const mono = JetBrains_Mono({
  subsets: ["latin"],
  display: "swap",
  variable: "--font-jetbrains",
  fallback: [
    "ui-monospace",
    "SF Mono",
    "Menlo",
    "Consolas",
    "Liberation Mono",
    "monospace",
  ],
});
