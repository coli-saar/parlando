import assert from 'node:assert/strict';
import test from 'node:test';
import { safeMarkdown, selectVariant } from '../src/app/document_markdown.mjs';

test('renders adjacent headings, emphasis, lists, links and literal placeholders', () => {
  const html = safeMarkdown('# Notice\n## Contact\n**Institute** and *contact*.\n- One\n- Two\n\n1. First\n2. Second\n\n{{CONTACT_NAME_AND_EMAIL}}\n[Email](mailto:study@example.org)');
  assert.match(html, /<h1>Notice<\/h1><h2>Contact<\/h2>/);
  assert.match(html, /<strong>Institute<\/strong> and <em>contact<\/em>/);
  assert.match(html, /<ul><li>One<\/li><li>Two<\/li><\/ul>/);
  assert.match(html, /<ol><li>First<\/li><li>Second<\/li><\/ol>/);
  assert.match(html, /{{CONTACT_NAME_AND_EMAIL}}/);
  assert.match(html, /href="mailto:study@example.org"/);
});

test('keeps code literal across blank lines and supports quotes and task lists', () => {
  const html = safeMarkdown('```html\n<script>alert(1)</script>\n\n**literal**\n```\n\n> Quote\n> More\n\n- [ ] Review\n- [x] Done');
  assert.match(html, /<pre><code>&lt;script&gt;alert\(1\)&lt;\/script&gt;\n\n\*\*literal\*\*<\/code><\/pre>/);
  assert.match(html, /<blockquote>Quote<br>More<\/blockquote>/);
  assert.match(html, /type="checkbox" disabled checked/);
});

test('escapes HTML and rejects active URLs without reparsing generated markup', () => {
  const html = safeMarkdown('<img src=x onerror=alert(1)>\n[bad](javascript:alert)\n[bad](data:text/html,attack)\n[ok](https://example.org/?a=1&b=2)\n`**not bold**`');
  assert.doesNotMatch(html, /<img|href="javascript:|href="data:|<strong>/);
  assert.match(html, /&lt;img/);
  assert.match(html, /href="https:\/\/example.org\/\?a=1&amp;b=2"/);
  assert.match(html, /<code>\*\*not bold\*\*<\/code>/);
  assert.match(safeMarkdown('https://example.org/law'), /<a href="https:\/\/example.org\/law"/);
});

// Hosting variants keep shared lines and the chosen block, and drop every marker line.
test('selects one hosting variant and removes the markers', () => {
  const source = 'Shared\n:::institute\nOwn server\n:::\n:::railway\nRailway\n:::\nEnd';
  assert.equal(selectVariant(source, 'institute'), 'Shared\nOwn server\nEnd');
  assert.equal(selectVariant(source, 'railway'), 'Shared\nRailway\nEnd');
  assert.equal(selectVariant('No variants', 'railway'), 'No variants');
});
