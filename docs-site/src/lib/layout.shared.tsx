import type { BaseLayoutProps, LinkItemType } from "fumadocs-ui/layouts/shared";
import {
  SearchTriggerFull,
  SearchTriggerIcon,
} from "@/components/search-trigger";
import { appName, gitConfig } from "./shared";

export function Wordmark() {
  return (
    <span className="ep-mark" aria-label={appName}>
      <b>
        gaussian<span>expo</span>
      </b>
    </span>
  );
}

export const navLinks: LinkItemType[] = [
  { text: "Docs", url: "/docs", active: "nested-url" },
  {
    text: "Install",
    url: "/docs/getting-started/installation",
    active: "none",
  },
  { text: "Avatar Bundle", url: "/docs/avatars/avatar-bundle", active: "none" },
  {
    text: "Driving an avatar",
    url: "/docs/avatars/driving-an-avatar",
    active: "none",
  },
  { text: "API", url: "/docs/reference/api", active: "none" },
];

export function baseOptions(): BaseLayoutProps {
  return {
    nav: {
      title: <Wordmark />,
    },
    links: navLinks,
    // The same search trigger in every layout; see components/search-trigger.tsx.
    slots: {
      searchTrigger: { full: SearchTriggerFull, sm: SearchTriggerIcon },
    },
    githubUrl: `https://github.com/${gitConfig.user}/${gitConfig.repo}`,
  };
}
