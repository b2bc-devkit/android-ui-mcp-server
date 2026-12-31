/**
 * Shared Markdown renderer component with elegant styling for tables,
 * code blocks, and all GFM elements. Used by InfoSection (README.md)
 * and ToolsList (tool documentation).
 *
 * Wraps `react-markdown` + `remark-gfm` with custom component renderers
 * that add CSS classes for theme-aware styling (dark/light via
 * `data-theme` attribute on `<html>`).
 */
import { Divider, Typography } from 'antd';
import type React from 'react';
import ReactMarkdown, { type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { ScrollArea } from './ui/index.js';

interface MarkdownNode {
  type: string;
  value?: string;
  children?: MarkdownNode[];
}

const HTML_COMMENT_PATTERN = /<!--[\s\S]*?-->/g;

function stripHtmlComments(node: MarkdownNode): void {
  if (node.children) {
    for (const child of node.children) stripHtmlComments(child);
    node.children = node.children.filter(
      (child) => !(child.type === 'html' && child.value?.trim() === ''),
    );
  }
  if (node.type === 'html' && typeof node.value === 'string') {
    node.value = node.value.replace(HTML_COMMENT_PATTERN, '');
  }
}

function remarkStripHtmlComments(): (tree: MarkdownNode) => void {
  return (tree) => stripHtmlComments(tree);
}

const REMARK_PLUGINS = [remarkGfm, remarkStripHtmlComments];

/**
 * Props for the {@link MarkdownRenderer} component.
 */
export interface MarkdownRendererProps {
  /** The markdown content to render. */
  children: string;
  /** Optional CSS class name applied to the wrapper div. */
  className?: string;
}

/**
 * Custom component renderers for react-markdown.
 *
 * Each renderer adds a CSS class so the styles in `styles.css` can
 * target markdown elements precisely and theme-aware.
 */
const components: Components = {
  table: ({ children, ...props }) => (
    <ScrollArea className="md-table-wrapper">
      <table className="md-table" {...props}>
        {children}
      </table>
    </ScrollArea>
  ),
  thead: ({ children, ...props }) => (
    <thead className="md-thead" {...props}>
      {children}
    </thead>
  ),
  tbody: ({ children, ...props }) => (
    <tbody className="md-tbody" {...props}>
      {children}
    </tbody>
  ),
  tr: ({ children, ...props }) => (
    <tr className="md-tr" {...props}>
      {children}
    </tr>
  ),
  th: ({ children, ...props }) => (
    <th className="md-th" {...props}>
      {children}
    </th>
  ),
  td: ({ children, ...props }) => (
    <td className="md-td" {...props}>
      {children}
    </td>
  ),
  pre: ({ children, ...props }) => (
    <ScrollArea className="md-pre-wrapper">
      <pre className="md-pre" {...props}>
        {children}
      </pre>
    </ScrollArea>
  ),
  code: ({ children, ...props }) => (
    <code className="md-code" {...props}>
      {children}
    </code>
  ),
  a: ({ children, href }) => (
    <Typography.Link className="md-link" href={href} target="_blank" rel="noopener noreferrer">
      {children}
    </Typography.Link>
  ),
  blockquote: ({ children, ...props }) => (
    <blockquote className="md-blockquote" {...props}>
      {children}
    </blockquote>
  ),
  ul: ({ children, ...props }) => (
    <ul className="md-ul" {...props}>
      {children}
    </ul>
  ),
  ol: ({ children, ...props }) => (
    <ol className="md-ol" {...props}>
      {children}
    </ol>
  ),
  li: ({ children, ...props }) => (
    <li className="md-li" {...props}>
      {children}
    </li>
  ),
  h1: ({ children }) => (
    <Typography.Title level={1} className="md-h1">
      {children}
    </Typography.Title>
  ),
  h2: ({ children }) => (
    <Typography.Title level={2} className="md-h2">
      {children}
    </Typography.Title>
  ),
  h3: ({ children }) => (
    <Typography.Title level={3} className="md-h3">
      {children}
    </Typography.Title>
  ),
  h4: ({ children }) => (
    <Typography.Title level={4} className="md-h4">
      {children}
    </Typography.Title>
  ),
  p: ({ children }) => <Typography.Paragraph className="md-p">{children}</Typography.Paragraph>,
  hr: () => <Divider className="md-hr" />,
};

/**
 * Renders markdown content with elegant, theme-aware styling.
 *
 * @param props - The {@link MarkdownRendererProps} for the component.
 * @returns The rendered markdown JSX element.
 */
export function MarkdownRenderer({
  children,
  className,
}: MarkdownRendererProps): React.ReactElement {
  return (
    <div className={`md-renderer ${className || ''}`}>
      <ReactMarkdown remarkPlugins={REMARK_PLUGINS} components={components}>
        {children}
      </ReactMarkdown>
    </div>
  );
}
