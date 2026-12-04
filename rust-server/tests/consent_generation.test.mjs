import { safeMarkdown } from '../src/app/document_markdown.mjs';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import vm from 'node:vm';
import test from 'node:test';

const CONSENT_RESPONSIBILITIES = JSON.parse(readFileSync(new URL('../src/app/consent_responsibilities.json', import.meta.url), 'utf8'));
const source = readFileSync(new URL('../src/app/admin_dashboard.js', import.meta.url), 'utf8');


// Reads the shipped fixture files; runtime YAML parsing/discovery is exercised by Rust tests.
const templateDirectory = new URL('../templates/informed-consent/', import.meta.url);
const CONSENT_TEMPLATE_OPTIONS = readdirSync(templateDirectory).filter(name => name.endsWith('.md')).sort().map(name => {
  const text = readFileSync(new URL(name, templateDirectory), 'utf8');
  const [, header, body] = text.split(/---\n/, 3);
  const metadata = Object.fromEntries(header.trim().split('\n').map(line => {
    const separator = line.indexOf(':');
    return [line.slice(0, separator), JSON.parse(line.slice(separator + 1).trim())];
  }));
  return { ...metadata, body: body.trim() };
}).sort((a, b) => a.order - b.order);

// Supplies the current catalogue for audience-projection tests, independent of template editing.
function fixture() {
  return { context: vm.createContext({ CONSENT_RESPONSIBILITIES, CONSENT_TEMPLATE_OPTIONS, safeMarkdown, escapeHtml: value => String(value ?? ''), options: CONSENT_TEMPLATE_OPTIONS }) };
}

// Exercises the document preview independently of the configuration editor DOM.
test('all audience previews render escaped forms, marks drafts, and clears removed content', () => {
  const targets = ['participants', 'conductors', 'data-protection'].map(audience => ({ innerHTML: '', dataset: { consentDocument: audience } }));
  const target = targets[0];
  const state = { configValue: { direct: { consents: [] } } };
  const context = vm.createContext({
    CONSENT_RESPONSIBILITIES, state, safeMarkdown, CONSENT_TEMPLATE_OPTIONS: fixture().context.options, document: { querySelectorAll: () => targets },
    escapeHtml: value => String(value ?? '').replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;'),
  });
  vm.runInContext(source.slice(source.indexOf('function consentBodyForAudience('), source.indexOf('// Reads generated editor fields')), context);
  context.renderConsentDocument();
  assert.ok(target.innerHTML.includes('Please configure the informed consent form.'));
  const forms = [{ title: '<Title>', body: '<script>literal</script>\nSecond line' }];
  context.renderConsentDocument(forms);
  assert.ok(targets[1].innerHTML.includes('Information for study conductors'));
  assert.ok(target.innerHTML.includes('&lt;Title&gt;'));
  assert.ok(target.innerHTML.includes('&lt;script&gt;literal&lt;/script&gt;<br>Second line'));
  assert.ok(target.innerHTML.includes('Draft preview.'));
  state.configValue.direct.consents = forms;
  context.renderConsentDocument(forms);
  assert.ok(targets[1].innerHTML.includes('Information for study conductors'));
  assert.ok(!target.innerHTML.includes('Draft preview.'));
  context.renderConsentDocument([]);
  assert.ok(targets[1].innerHTML.includes('Information for study conductors'));
  assert.ok(target.innerHTML.includes('Please configure the informed consent form.'));
  assert.ok(!target.innerHTML.includes('Second line'));
});

// Audience projection must omit whole multi-paragraph sections and preserve retained copy.
test('conductor projection excludes only the requested sections', () => {
  const { context } = fixture();
  vm.runInContext(source.slice(source.indexOf('function consentBodyForAudience('), source.indexOf('// Previews audience-specific')), context);
  const body = 'Subject of this study\nSubject copy.\n\nMore subject copy.\n\nDuration and compensation\nKeep payment.\n\nDeclaration of consent\nRemove declaration.\n\nCommunication and privacy rules\nRemove rules.\n\nData storage\nKeep storage.';
  assert.equal(context.consentBodyForAudience(body, 'conductors'), 'Duration and compensation\nKeep payment.\n\nData storage\nKeep storage.');
  assert.equal(context.consentBodyForAudience(body, 'participants'), body);
  assert.equal(context.consentBodyForAudience(body, 'data-protection'), 'Data storage\nKeep storage.');
  assert.equal(context.consentBodyForAudience('Custom copy.', 'conductors'), 'Custom copy.');
  assert.ok(!context.options.some(item => item.id === 'research_data_consent_v1_0'));
  const nonPersonal = context.options.find(item => item.id === 'informed_consent_non_personal_information_collected_v1').body;
  for (const entry of ['Study-specific identifiers', 'Game actions', 'Timing', 'Results', 'Transcripts of the sent messages']) assert.ok(nonPersonal.includes('- ' + entry));
});

// Data protection uses an allowlist and links to the deployment-aware full participant document.
test('data protection preview keeps six sections and links to full consent', () => {
  const { context } = fixture();
  const target = { dataset: { consentDocument: 'data-protection' }, innerHTML: '' };
  context.document = { querySelectorAll: () => [target] };
  context.state = { configValue: { direct: { consents: [] } }, experiment: { information_sites: { participants: 'https://study.example/e/test/information/participants/' } } };
  vm.runInContext(source.slice(source.indexOf('function consentBodyForAudience('), source.indexOf('// Reads generated editor fields')), context);
  const included = ['Data processing', 'Personal information collected', 'Pseudonymized research data collected', 'Data controller and contact person', 'Data storage', 'Disclosure and publication'];
  const body = Array.from(context.options, item => item.title + '\nCopy for ' + item.title + '.').join('\n\n');
  context.renderConsentDocument([{ title: 'Consent Form', body }]);
  assert.ok(target.innerHTML.includes('<h2>Information for data protection managers</h2>'));
  assert.ok(!target.innerHTML.includes('<h3>Consent Form</h3>'));
  assert.ok(!target.innerHTML.includes('<h2>Informed consent form</h2>'));
  for (const item of context.options) assert.equal(target.innerHTML.includes('Copy for ' + item.title + '.'), included.includes(item.title));
  assert.ok(target.innerHTML.includes('href="https://study.example/e/test/information/participants/"'));
  context.renderConsentDocument([{ title: 'Data storage', body: 'Storage details.' }]);
  assert.ok(target.innerHTML.includes('Storage details.'));
  context.renderConsentDocument([{ title: 'Custom title', body: 'Unclassified copy.' }]);
  assert.ok(!target.innerHTML.includes('Unclassified copy.'));
  assert.ok(target.innerHTML.includes('Please configure the informed consent form.'));
  assert.ok(target.innerHTML.includes('View information for participants'));
});


// Template defaults must describe the same data lifecycle and expose unresolved values to validation.
test('templates use supported placeholders and consistent pseudonymization and voice disclosures', () => {
  const { context } = fixture();
  const options = Array.from(context.options);
  assert.ok(options.every(item => !/\[[^\]]+\]/.test(item.body)));
  const byId = id => options.find(item => item.id === id);
  const research = byId('informed_consent_non_personal_information_collected_v1');
  assert.equal(research.title, 'Pseudonymized research data collected');
  assert.match(research.body, /For two weeks after your participation/);
  assert.match(research.body, /remain personal data/);
  assert.match(research.body, /Once anonymization is complete/);
  const personal = byId('informed_consent_personal_information_collected_v1').body;
  assert.doesNotMatch(personal, /only for payment|deleted afterwards/);
  assert.match(personal, /recruitment verification/);
  assert.match(personal, /kept separately from normal research and corpus exports/);
  for (const id of ['informed_consent_personal_information_collected_v1', 'voice_and_transcription_v1_0']) {
    const body = byId(id).body;
    assert.match(body, /Parlando does not store raw microphone audio/);
    assert.ok(body.includes('{{TRANSCRIPTION_PROVIDER_AND_PROCESSING_REGION}}'));
    assert.ok(body.includes('{{PROVIDER_RETENTION_AND_TRANSFER_INFORMATION}}'));
  }
  assert.match(byId('informed_consent_data_processing_v1').body, /{{.*legal basis.*}}/);
});


// Tasks follow included sections rather than checkbox state, and are generated once per group.
test('conductor TODOs cover rights and anonymization without leaking to other audiences', () => {
  const { context } = fixture();
  const targets = ['participants', 'conductors', 'data-protection'].map(audience => ({ dataset: { consentDocument: audience }, innerHTML: '' }));
  context.document = { querySelectorAll: () => targets };
  context.state = { configValue: { direct: { consents: [] } } };
  vm.runInContext(source.slice(source.indexOf('function consentBodyForAudience('), source.indexOf('// Reads generated editor fields')), context);
  const body = 'Access, correction, and deletion\nContact the team.\n\nData storage\nStored for two weeks.\n\nDeclaration of consent\nI agree.';
  const items = [{ title: 'Consent Form', body }, { title: 'Data storage', body: 'Storage copy.' }];
  const groups = Array.from(context.conductorResponsibilities(items), rule => rule.id);
  assert.equal(new Set(groups).size, groups.length);
  assert.ok(groups.includes('requests') && groups.includes('anonymization') && groups.includes('consent'));
  assert.ok(!groups.includes('voice'));
  context.renderConsentDocument(items);
  assert.ok(targets[1].innerHTML.includes('TODO for study conductors'));
  assert.ok(targets[1].innerHTML.includes('two weeks after participation'));
  assert.ok(!targets[0].innerHTML.includes('TODO for study conductors'));
  assert.ok(!targets[2].innerHTML.includes('TODO for study conductors'));
  context.renderConsentDocument([{ title: 'Consent Form', body: 'Duration and compensation\nTen minutes.' }]);
  assert.ok(!targets[1].innerHTML.includes('Two-week anonymization'));
  context.renderConsentDocument([]);
  assert.ok(!targets[1].innerHTML.includes('TODO for study conductors'));
  assert.deepEqual(Array.from(context.conductorResponsibilities([{ title: 'Custom', body: 'Custom commitment.' }]), rule => rule.id), ['review']);
  const { context: catalogue } = fixture();
  for (const option of catalogue.options) assert.ok(CONSENT_RESPONSIBILITIES.some(rule => rule.sections.includes(option.title)), option.title);
});


// Disclosures must reach both participant and data-protection projections from the shared templates.
test('templates disclose storage, infrastructure logs, interaction partners, and anonymized reuse', () => {
  const { context } = fixture();
  vm.runInContext(source.slice(source.indexOf('function consentBodyForAudience('), source.indexOf('// Previews audience-specific')), context);
  const option = id => context.options.find(item => item.id === id);
  const research = option('informed_consent_non_personal_information_collected_v1');
  const storage = option('informed_consent_data_storage_v1');
  for (const item of [research, storage]) {
    assert.ok(item.body.includes('{{RESEARCH_DATA_STORAGE_LOCATION_AND_COUNTRY}}'));
    assert.ok(context.consentBodyForAudience(item.body, 'data-protection', item.title).includes('{{RESEARCH_DATA_STORAGE_LOCATION_AND_COUNTRY}}'));
  }
  const personal = option('informed_consent_personal_information_collected_v1').body;
  assert.ok(personal.includes('does not write participant IP addresses'));
  assert.ok(personal.includes('{{HOSTING_IP_AND_ACCESS_LOG_POLICY_INCLUDING_WHETHER_LOGS_ARE_KEPT_PURPOSE_AND_RETENTION}}'));
  assert.ok(option('informed_consent_study_subject_v1').body.includes('other persons and AI chatbots'));
  for (const item of [research, option('informed_consent_disclosure_publication_v1')]) assert.ok(item.body.includes('used for further scientific research and published'));
  const tasks = context.conductorResponsibilities([{ title: 'Subject of this study', body: 'Study purpose.' }]).flatMap(rule => rule.tasks);
  assert.ok(tasks.some(task => task.includes('Before participation') && task.includes('AI chatbots')));
});

// A server-discovered section needs no hardcoded browser option or generation branch.
test('runtime catalogue additions appear in the checklist and generated form', () => {
  const custom = { id: 'custom-followup', title: 'Follow-up task', description: 'Describe the follow-up.', body: 'Original custom copy.' };
  const f = fixture([custom.id], [], { [custom.id]: 'Edited custom copy.' });
  f.context.CONSENT_TEMPLATE_OPTIONS = [...f.context.options, custom];
  const html = f.context.renderConsentEditor({ path: 'direct.consents' }, []);
  assert.ok(html.includes('value="custom-followup"'));
  assert.ok(html.includes('Describe the follow-up.'));
  assert.ok(html.includes('Original custom copy.'));
  f.context.generateConsentForm(f.editor);
  assert.equal(f.inserted[0].body, 'Follow-up task\nEdited custom copy.');
});
