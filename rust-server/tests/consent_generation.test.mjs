import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import test from 'node:test';

const source = readFileSync(new URL('../src/app/admin_dashboard.js', import.meta.url), 'utf8');
const html = readFileSync(new URL('../src/app/admin_dashboard.html', import.meta.url), 'utf8');

// Document rows replace the retired full-text previews while preserving data documentation.
test('documents tab lists all public documents and both download formats', () => {
  assert.deepEqual([...html.matchAll(/data-privacy-tab="([^"]+)"/g)].map(match => match[1]), ['documentation', 'documents']);
  for (const page of ['participants', 'conductors', 'data-protection', 'privacy', 'imprint']) {
    assert.ok(html.includes(`data-privacy-open="${page}"`));
    for (const format of ['json', 'markdown']) assert.ok(html.includes(`data-privacy-download="${page}" data-document-format="${format}"`));
  }
  assert.ok(html.includes('id="privacyContent"'));
  assert.ok(!html.includes('data-consent-document='));
});

// Exercises real link binding across selected experiments, formats and missing selections.
test('document links follow the selected experiment and clear obsolete destinations', () => {
  const pages = ['participants', 'conductors', 'data-protection', 'privacy', 'imprint'];
  const opens = pages.map(page => ({ dataset: { privacyOpen: page }, href: '', removeAttribute() { delete this.href; } }));
  const downloads = pages.flatMap(page => ['markdown', 'json'].map(format => ({ dataset: { privacyDownload: page, documentFormat: format }, href: '', removeAttribute() { delete this.href; } })));
  const state = { experiment: { experiment_id: 'study one', information_sites: Object.fromEntries(pages.map(page => [page, `https://public.test/e/study-one/information/${page}/`])) } };
  const context = vm.createContext({ state, adminPath: (_, path) => '/host' + path,
    document: { querySelectorAll: selector => selector === '[data-privacy-open]' ? opens : downloads } });
  vm.runInContext(source.slice(source.indexOf('function renderPrivacyDocumentLinks('), source.indexOf('// Renders experiment identity')), context);
  context.renderPrivacyDocumentLinks();
  for (const link of opens) assert.equal(link.href, state.experiment.information_sites[link.dataset.privacyOpen]);
  for (const link of downloads) assert.equal(link.href, `/host/api/admin/experiments/study%20one/information/${link.dataset.privacyDownload}/download${link.dataset.documentFormat === 'json' ? '?format=json' : ''}`);
  state.experiment = { experiment_id: 'second', information_sites: {} };
  context.renderPrivacyDocumentLinks();
  assert.ok(opens.every(link => !link.href));
  assert.ok(downloads.every(link => link.href.includes('/experiments/second/')));
  state.experiment = null;
  context.renderPrivacyDocumentLinks();
  assert.ok([...opens, ...downloads].every(link => !link.href));
});
