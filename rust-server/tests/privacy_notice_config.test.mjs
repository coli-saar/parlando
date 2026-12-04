import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync, readdirSync } from 'node:fs';

// Loads shipped fixture metadata; the Rust catalogue tests cover general Markdown parsing.
const directory = new URL('../templates/privacy-notice/', import.meta.url);
const templates = readdirSync(directory).filter(name => name.endsWith('.md')).map(name => {
  const [, header, body] = readFileSync(new URL(name, directory), 'utf8').split(/---\n/, 3);
  return { ...Object.fromEntries(header.trim().split('\n').map(line => {
    const at = line.indexOf(':'); return [line.slice(0, at), JSON.parse(line.slice(at + 1).trim())];
  })), body:body.trim() };
}).sort((a,b) => a.order - b.order);
const markdownSource = readFileSync(new URL('../src/app/document_markdown.mjs', import.meta.url), 'utf8').replace('export function safeMarkdown', 'function safeMarkdown');
const source = readFileSync(new URL('../src/app/privacy_notice_config.mjs', import.meta.url), 'utf8')
  .replace("import { safeMarkdown, selectVariant } from './document-markdown.js';", markdownSource)
  .replace("import PRIVACY_TEMPLATES from './privacy-notice-templates.js';", `const PRIVACY_TEMPLATES = ${JSON.stringify(templates)};`);
const { generatePrivacyNotice, renderPrivacyNoticePreview, selectVariant } = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));

test('active jurisdictions supply self-contained templates with descriptive placeholders', () => {
  assert.deepEqual(templates.map(t => t.id), ['EU','DE']);
  for (const template of templates) {
    assert.equal(generatePrivacyNotice(template.id), selectVariant(template.body, 'institute'));
    assert.match(template.body, /- Controller:\n\n {4}> Universität des Saarlandes\n {4}> \(Saarland University\)\n {4}> Campus\n {4}> 66123 Saarbrücken/);
    assert.match(template.body, /- Data protection officer:\n\n {4}> Behördlicher Datenschutzbeauftragter der Universität des Saarlandes\n[^]*?> Email: datenschutz@uni-saarland\.de/);
    assert.match(template.body, /- Study contact person:\n\n {4}> \{\{your name\}\}\n {4}> Occupation: Researcher/);
    assert.match(template.body, /anonymization is a manual review/);
    assert.match(template.body, /`counterweight-hotel\.view`/);
    assert.match(template.body, /`night-freight\.muted`/);
    assert.match(template.body, /ElevenLabs acts as a processor/);
    assert.match(template.body, /EU-U\.S\. Data Privacy Framework/);
    assert.match(template.body, /Prolific .* is an independent controller/);
    assert.match(template.body, /Parlando sends no research data to Prolific/);
    assert.doesNotMatch(template.body, /Confirm processing locations/);
    assert.match(template.body, /The legal basis for this research processing is your consent/);
    assert.match(template.body, /explicit consent under Article 9\(2\)\(a\) GDPR/);
    assert.doesNotMatch(template.body, /proposed basis|TODO for the institute/);
    assert.match(template.body, /\n> Unabhängiges Datenschutzzentrum Saarland\n> \(Saarland data protection authority\)\n[^]*?> Email: poststelle@datenschutz\.saarland\.de/);
    assert.match(template.body, /{{server}}/);
    assert.match(template.body, /https:\/\//);
    assert.doesNotMatch(template.body, /source\.consent|source\.imprint/);
  }
  assert.equal(generatePrivacyNotice(''), '');
  assert.throws(() => generatePrivacyNotice('invalid'));
});

test('preview escapes markup, links sources, and reports saved versus draft copy', () => {
  const html = renderPrivacyNoticePreview('<script>\nhttps://example.org/?a="x"&b=1');
  assert.doesNotMatch(html, /<script>/); assert.match(html, /Draft preview/);
  assert.match(html, /href="https:\/\/example.org\/\?a=%22x%22&amp;b=1"/);
  assert.match(renderPrivacyNoticePreview('Saved','Saved'), /Saved privacy notice/);
  assert.match(renderPrivacyNoticePreview(), /Please configure/);
});

// The EU notice covers device storage under the ePrivacy Directive, as the German one does under § 25 TDDDG.
test('EU notice explains the ePrivacy browser-storage rule', () => {
  const body = generatePrivacyNotice('EU');
  assert.match(body, /#### EU rules for browser storage/);
  assert.match(body, /Article 5\(3\) of the ePrivacy Directive/);
  assert.match(body, /https:\/\/eur-lex\.europa\.eu\/eli\/dir\/2002\/58\/oj\/eng/);
});

// One template file serves both hosting setups; markers never reach a generated draft.
test('hosting variants switch hosting, logs, backups and recipients to Railway', () => {
  for (const { id } of templates) {
    const institute = generatePrivacyNotice(id);
    const railway = generatePrivacyNotice(id, 'railway');
    for (const body of [institute, railway]) assert.doesNotMatch(body, /^:::/m);
    assert.match(institute, /The hosting infrastructure does not retain access logs/);
    assert.match(institute, /There are no server or research-database backups/);
    assert.doesNotMatch(institute, /Railway/);
    assert.match(railway, /runs on Railway, a cloud hosting service of Railway Corporation \(United States\)/);
    assert.match(railway, /records the IP address of each request in its HTTP logs/);
    assert.match(railway, /\{\{Railway backup retention\}\}/);
    assert.match(railway, /Railway as hosting provider/);
    assert.match(railway, /incorporates the EU Standard Contractual Clauses/);
    assert.doesNotMatch(railway, /does not retain access logs|not backed up|institute’s infrastructure in Germany/);
  }
});

// Germany is discovered from the catalogue and keeps the shared study placeholders.
test('Germany adds national guidance while preserving shared study placeholders', () => {
  const body = generatePrivacyNotice('DE');
  assert.match(body, /Selected template: Germany/);
  assert.match(body, /§ 25 TDDDG/);
  assert.match(body, /Saarland Data Protection Act \(Saarländisches Datenschutzgesetz, SDSG\)/);
  assert.doesNotMatch(body, /BDSG/);
  assert.match(body, /{{institute}}/);
  assert.match(body, /{{email}}/);
});
