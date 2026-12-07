import type { ReactNode } from 'react';

const KEYWORDS = /\b(use|async|fn|let|await|match|for|in|if|else|Ok|Err|Some|None|Result|Box|dyn)\b/g;

function renderHighlightedLine(line: string, lineIndex: number): ReactNode {
  const commentPos = line.indexOf('//');
  const codePart = commentPos >= 0 ? line.slice(0, commentPos) : line;
  const commentPart = commentPos >= 0 ? line.slice(commentPos) : '';

  const parts: ReactNode[] = [];
  let cursor = 0;
  KEYWORDS.lastIndex = 0;
  let match = KEYWORDS.exec(codePart);
  while (match) {
    if (match.index > cursor) {
      parts.push(codePart.slice(cursor, match.index));
    }
    parts.push(
      <span key={`kw-${lineIndex}-${match.index}`} className="tok-kw">
        {match[0]}
      </span>
    );
    cursor = match.index + match[0].length;
    match = KEYWORDS.exec(codePart);
  }
  if (cursor < codePart.length) {
    parts.push(codePart.slice(cursor));
  }
  if (commentPart) {
    parts.push(
      <span key={`cm-${lineIndex}`} className="tok-comment">
        {commentPart}
      </span>
    );
  }
  return parts;
}

export function renderHighlightedCode(code: string): ReactNode {
  const lines = code.split('\n');
  return lines.map((line, i) => (
    <span key={i}>
      {renderHighlightedLine(line, i)}
      {i < lines.length - 1 ? '\n' : ''}
    </span>
  ));
}
