import type { ReactNode } from "react";
import { CopyButton } from "./CopyButton";

interface CodeBlockProps {
  language: string | null;
  rawCode: string;
  children: ReactNode;
}

export function CodeBlock({ language, rawCode, children }: CodeBlockProps) {
  const displayLanguage = language && language.trim().length > 0 ? language.trim() : "text";
  const cleanCode = rawCode.endsWith("\n") ? rawCode.slice(0, -1) : rawCode;

  return (
    <div className="arp-code-block" data-language={displayLanguage}>
      <div className="arp-code-header">
        <span className="arp-code-lang">{displayLanguage}</span>
        <CopyButton text={cleanCode} label="Copy code" copiedLabel="Copied" />
      </div>
      <div className="arp-code-scroll">
        <pre className="arp-code-pre">
          <code className={language ? `hljs language-${language}` : "hljs"}>{children}</code>
        </pre>
      </div>
    </div>
  );
}
