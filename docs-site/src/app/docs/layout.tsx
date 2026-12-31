import { source } from "@/lib/source";
import { DocsLayout } from "fumadocs-ui/layouts/notebook";
import { baseOptions, navLinks } from "@/lib/layout.shared";
import { NavLinks } from "@/components/nav-links";

export default function Layout({ children }: LayoutProps<"/docs">) {
  return (
    <DocsLayout
      tree={source.getPageTree()}
      {...baseOptions()}
      nav={{
        ...baseOptions().nav,
        mode: "top",
        children: <NavLinks links={navLinks} />,
      }}
      sidebar={{ defaultOpenLevel: 1 }}
    >
      {children}
    </DocsLayout>
  );
}
