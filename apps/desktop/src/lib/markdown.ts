export type MarkdownInline =
  | { type: "text"; text: string }
  | { type: "strong"; text: string }
  | { type: "code"; text: string }
  | { type: "link"; text: string; href: string };

export type MarkdownBlock =
  | { type: "heading"; level: 1 | 2 | 3 | 4; runs: MarkdownInline[] }
  | { type: "list"; ordered: boolean; items: MarkdownInline[][] }
  | { type: "hr" }
  | { type: "paragraph"; runs: MarkdownInline[] };

const INLINE_RE = /`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)\s]+)\)/g;

function sanitizeHttpsUrl(raw: string): string | null {
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "https:" ? parsed.toString() : null;
  } catch {
    return null;
  }
}

export function parseInlineMarkdown(input: string): MarkdownInline[] {
  const runs: MarkdownInline[] = [];
  let cursor = 0;
  INLINE_RE.lastIndex = 0;

  let match: RegExpExecArray | null;
  while ((match = INLINE_RE.exec(input)) !== null) {
    if (match.index > cursor) {
      runs.push({ type: "text", text: input.slice(cursor, match.index) });
    }
    if (match[1] !== undefined) {
      runs.push({ type: "code", text: match[1] });
    } else if (match[2] !== undefined) {
      runs.push({ type: "strong", text: match[2] });
    } else if (match[3] !== undefined && match[4] !== undefined) {
      const href = sanitizeHttpsUrl(match[4]);
      if (href) {
        runs.push({ type: "link", text: match[3], href });
      } else {
        runs.push({ type: "text", text: match[0] });
      }
    }
    cursor = match.index + match[0].length;
  }

  if (cursor < input.length) {
    runs.push({ type: "text", text: input.slice(cursor) });
  }
  return runs;
}

export function parseMarkdownBlocks(markdown: string): MarkdownBlock[] {
  const lines = markdown.replaceAll("\r\n", "\n").split("\n");
  const blocks: MarkdownBlock[] = [];
  let paragraphLines: string[] = [];
  let listItems: MarkdownInline[][] = [];
  let listOrdered = false;

  const flushParagraph = () => {
    if (paragraphLines.length === 0) return;
    blocks.push({
      type: "paragraph",
      runs: parseInlineMarkdown(paragraphLines.join(" "))
    });
    paragraphLines = [];
  };

  const flushList = () => {
    if (listItems.length === 0) return;
    blocks.push({ type: "list", ordered: listOrdered, items: listItems });
    listItems = [];
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      flushParagraph();
      flushList();
      continue;
    }

    if (/^(?:-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      flushParagraph();
      flushList();
      blocks.push({ type: "hr" });
      continue;
    }

    const headingMatch = /^(#{1,4})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      flushParagraph();
      flushList();
      blocks.push({
        type: "heading",
        level: headingMatch[1].length as 1 | 2 | 3 | 4,
        runs: parseInlineMarkdown(headingMatch[2])
      });
      continue;
    }

    const ulMatch = /^[-*]\s+(.+)$/.exec(trimmed);
    if (ulMatch) {
      flushParagraph();
      if (listItems.length > 0 && listOrdered) flushList();
      listOrdered = false;
      listItems.push(parseInlineMarkdown(ulMatch[1]));
      continue;
    }

    const olMatch = /^\d+\.\s+(.+)$/.exec(trimmed);
    if (olMatch) {
      flushParagraph();
      if (listItems.length > 0 && !listOrdered) flushList();
      listOrdered = true;
      listItems.push(parseInlineMarkdown(olMatch[1]));
      continue;
    }

    flushList();
    paragraphLines.push(trimmed);
  }

  flushParagraph();
  flushList();
  return blocks;
}
