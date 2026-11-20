import { escapeHtml } from './dom.js';

function inline(text) {
  return escapeHtml(text)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/(^|[^*])\*([^*]+)\*/g, '$1<em>$2</em>')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_m, label, href) => {
      const safe = /^(https?:|#|\.{0,2}\/)/.test(href) ? href : '#';
      return `<a href="${safe}" target="_blank" rel="noreferrer">${label}</a>`;
    });
}

/**
 * Nested lists: an item owns the indented lines below it, and a deeper marker starts a sub-list.
 * Continuation lines are joined into the item's text, which is what the docs actually use.
 */
function parseList(lines, start) {
  const baseIndent = lines[start].search(/\S/);
  const ordered = /^\s*\d+\.\s+/.test(lines[start]);
  const items = [];
  let index = start;
  while (index < lines.length) {
    const match = lines[index].match(/^(\s*)([-*+]|\d+\.)\s+(.*)$/);
    if (!match) {
      // A blank line ends the list; an indented non-marker line continues the last item.
      if (lines[index].trim() === '') break;
      if (/^\s+\S/.test(lines[index]) && items.length) {
        items[items.length - 1].text += ` ${lines[index].trim()}`;
        index += 1;
        continue;
      }
      break;
    }
    const indent = match[1].length;
    if (indent < baseIndent) break;
    if (indent > baseIndent) {
      const nested = parseList(lines, index);
      if (items.length) items[items.length - 1].children.push(nested.html);
      index = nested.next;
      continue;
    }
    items.push({ text: match[3], children: [] });
    index += 1;
  }
  const tag = ordered ? 'ol' : 'ul';
  const html = `<${tag}>${items
    .map((item) => `<li>${inline(item.text)}${item.children.join('')}</li>`)
    .join('')}</${tag}>`;
  return { html, next: index };
}

/** Minimal markdown: headings, lists, code fences, tables, quotes, rules, paragraphs. */
export function markdown(source) {
  const lines = source.replaceAll('\r\n', '\n').split('\n');
  const out = [];
  let index = 0;
  let paragraph = [];

  const flushParagraph = () => {
    if (paragraph.length) {
      out.push(`<p>${inline(paragraph.join(' '))}</p>`);
      paragraph = [];
    }
  };

  while (index < lines.length) {
    const line = lines[index];

    if (line.startsWith('```')) {
      flushParagraph();
      const language = line.slice(3).trim();
      const buffer = [];
      index += 1;
      while (index < lines.length && !lines[index].startsWith('```')) {
        buffer.push(lines[index]);
        index += 1;
      }
      index += 1;
      out.push(
        `<pre><code${language ? ` class="lang-${escapeHtml(language)}"` : ''}>${escapeHtml(buffer.join('\n'))}</code></pre>`,
      );
      continue;
    }

    const heading = line.match(/^(#{1,6})\s+(.*)$/);
    if (heading) {
      flushParagraph();
      const level = heading[1].length;
      out.push(`<h${level}>${inline(heading[2])}</h${level}>`);
      index += 1;
      continue;
    }

    if (/^\s*([-*_])\1\1+\s*$/.test(line)) {
      flushParagraph();
      out.push('<hr />');
      index += 1;
      continue;
    }

    // Table: header row, separator row, then body rows.
    if (line.includes('|') && /^\s*\|?[\s:-]+\|[\s:|-]*$/.test(lines[index + 1] ?? '')) {
      flushParagraph();
      const cells = (row) =>
        row
          .replace(/^\s*\|/, '')
          .replace(/\|\s*$/, '')
          .split('|')
          .map((cell) => cell.trim());
      const header = cells(line);
      index += 2;
      const rows = [];
      while (index < lines.length && lines[index].includes('|') && lines[index].trim() !== '') {
        rows.push(cells(lines[index]));
        index += 1;
      }
      out.push(
        `<table><thead><tr>${header.map((cell) => `<th>${inline(cell)}</th>`).join('')}</tr></thead><tbody>${rows
          .map((row) => `<tr>${row.map((cell) => `<td>${inline(cell)}</td>`).join('')}</tr>`)
          .join('')}</tbody></table>`,
      );
      continue;
    }

    if (/^\s*([-*+]|\d+\.)\s+/.test(line)) {
      flushParagraph();
      const parsed = parseList(lines, index);
      out.push(parsed.html);
      index = parsed.next;
      continue;
    }

    if (/^>\s?/.test(line)) {
      flushParagraph();
      const quoted = [];
      while (index < lines.length && /^>\s?/.test(lines[index])) {
        quoted.push(lines[index].replace(/^>\s?/, ''));
        index += 1;
      }
      out.push(`<blockquote>${inline(quoted.join(' '))}</blockquote>`);
      continue;
    }

    if (line.trim() === '') {
      flushParagraph();
      index += 1;
      continue;
    }

    paragraph.push(line.trim());
    index += 1;
  }
  flushParagraph();
  return out.join('\n');
}
