import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync, readdirSync } from 'node:fs';

// Fixture metadata uses JSON-compatible YAML scalars; Rust tests cover the directory loader.
const directory = new URL('../templates/imprint/', import.meta.url);
const templates = readdirSync(directory).filter(name => name.endsWith('.md')).map(name => {
  const [, header, body] = readFileSync(new URL(name, directory), 'utf8').split(/---\n/, 3);
  return { ...Object.fromEntries(header.trim().split('\n').map(line => {
    const at = line.indexOf(':'); return [line.slice(0, at), JSON.parse(line.slice(at + 1).trim())];
  })), body: body.trim() };
}).sort((a,b) => a.order - b.order);
const markdownSource = readFileSync(new URL('../src/app/document_markdown.mjs', import.meta.url), 'utf8').replace('export function safeMarkdown', 'function safeMarkdown');
const source = readFileSync(new URL('../src/app/imprint_config.mjs', import.meta.url), 'utf8')
  .replace("import { safeMarkdown } from './document-markdown.js';", markdownSource)
  .replace("import IMPRINT_TEMPLATES from './imprint-templates.js';", `const IMPRINT_TEMPLATES = ${JSON.stringify(templates)};`);
const { generateImprint, renderImprintPreview } = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));

test('all countries load literal Markdown with inline placeholders and legal sources', () => {
  for (const template of templates) {
    assert.equal(generateImprint(template.id), template.body);
    assert.ok(template.body.includes(`Selected template: ${template.title}`));
    assert.match(template.body, /{{[^}]+}}/);
    assert.doesNotMatch(template.body, /\{\{[^}]+\|/);
  }
  assert.match(generateImprint('DE'), /§ 5.*DDG/);
  for (const template of templates) {
    assert.match(template.body, /- Operator:\n\n {4}> Universität des Saarlandes\n {4}> \(Saarland University\)\n {4}> Campus\n {4}> 66123 Saarbrücken\n {4}> Germany/);
    assert.match(template.body, /- Responsible contact person:\n\n {4}> \{\{name\}\}\n {4}> Email: \{\{public contact email\}\}/);
    assert.match(template.body, /Ministerium der Finanzen und für Wissenschaft des Saarlandes/);
    assert.match(template.body, /VAT identification number: DE138117521/);
    assert.doesNotMatch(template.body, /\{\{if applicable\}\}/);
  }
  assert.match(generateImprint('DE'), /https:\/\/www.gesetze-im-internet.de/);
  assert.equal(generateImprint(''), '');
  assert.throws(() => generateImprint('invalid'));
});

test('previews escape markup, safely link official sources, and distinguish unsaved text', () => {
  const html = renderImprintPreview('<script>\nhttps://example.org/?a="x"&b=1');
  assert.doesNotMatch(html, /<script>/); assert.match(html, /Draft preview/);
  assert.match(html, /href="https:\/\/example.org\/\?a=%22x%22&amp;b=1"/);
  assert.match(renderImprintPreview('Saved', 'Saved'), /Saved imprint/);
});
