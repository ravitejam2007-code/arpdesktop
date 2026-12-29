import { isValidElement, type ReactNode } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import rehypeHighlight from "rehype-highlight";
import remarkGfm from "remark-gfm";
import { common } from "lowlight";
import { CodeBlock } from "./CodeBlock";
import { safeUrlTransform } from "./urlSafety";

interface MarkdownRendererProps {
  content: string;
}

function extractTextContent(node: ReactNode): string {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(extractTextContent).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) {
    return extractTextContent(node.props.children);
  }
  return "";
}

function extractLanguage(className?: string): string | null {
  if (!className) return null;
  const match = /language-([a-zA-Z0-9_+-]+)/.exec(className);
  return match?.[1] ?? null;
}

const markdownComponents: Components = {
  pre({ children }) {
    if (isValidElement<{ className?: string; children?: ReactNode }>(children)) {
      const language = extractLanguage(children.props.className);
      const rawCode = extractTextContent(children.props.children);
      return (
        <CodeBlock language={language} rawCode={rawCode}>
          {children.props.children}
        </CodeBlock>
      );
    }
    return (
      <CodeBlock language={null} rawCode={extractTextContent(children)}>
        {children}
      </CodeBlock>
    );
  },
  code({ className, children, ...props }) {
    // Inline code stays a compact pill; fenced blocks are handled by `pre`.
    return (
      <code className={className ? `arp-inline-code ${className}` : "arp-inline-code"} {...props}>
        {children}
      </code>
    );
  },
  a({ href, children }) {
    const safe = href ? safeUrlTransform(href) : "";
    if (!safe) {
      return <span className="arp-blocked-link">{children}</span>;
    }
    return (
      <a href={safe} target="_blank" rel="noopener noreferrer" className="arp-md-link">
        {children}
      </a>
    );
  },
  img({ alt }) {
    // Security policy: never auto-load remote images from untrusted model output.
    return (
      <span className="arp-blocked-image" role="note">
        [External image blocked for privacy{alt ? `: ${alt}` : ""}]
      </span>
    );
  },
  table({ children }) {
    return (
      <div className="arp-md-table-wrap">
        <table className="arp-md-table">{children}</table>
      </div>
    );
  },
};

export function MarkdownRenderer({ content }: MarkdownRendererProps) {
  return (
    <div className="arp-markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[
          [rehypeHighlight, { languages: common, detect: false, ignoreMissing: true }],
        ]}
        urlTransform={safeUrlTransform}
        skipHtml
        components={markdownComponents}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
