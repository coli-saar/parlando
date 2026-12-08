// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fireEvent, waitFor } from '@testing-library/react';
import { safeMarkdown, selectVariant } from './documentMarkdown.mjs';

const base = resolve(dirname(fileURLToPath(import.meta.url)), '../../rust-server/src');
/** Loads the actual browser modules with injected startup catalogues and no HTTP server. */
function unit(file: string, names: string[], values: unknown[], exports: string) {
  const source = readFileSync(resolve(base, file), 'utf8').replace(/^import .*;\n/gm, '').replace(/^export /gm, '');
  return new Function(...names, source + `\nreturn { ${exports} };`)(...values);
}
const { createConsentEditor } = unit('app/consent_config.mjs', [], [], 'createConsentEditor');
const IMPRINTS = [{ id: 'EU', title: 'EU', body: 'Operator: {{full legal name of the operating institution or individual}}. Contact {{name}}, {{public contact email}}.\nAddress: {{full postal address}}\nLegal form: {{if applicable}}\nRegister: {{if applicable}}' }, { id: 'DE', title: 'Germany', body: 'Operator: {{full legal name of the operating institution or individual}}. Contact {{name}}, {{public contact email}}.' }];
const PRIVACY = [{ id: 'EU', title: 'EU/EEA', description: 'EU scope', body: 'Last updated: {{DATE_LAST_UPDATED}}\nContact {{your name}} at {{your institution}}, {{your email}} until {{end date}}.\nAddress: {{full postal address}}\n:::institute\nHosted by the institute.\n:::\n:::railway\nHosted by Railway for {{Railway backup retention}}.\n:::' }];
const imprint = unit('app/imprint_config.mjs', ['IMPRINT_TEMPLATES', 'safeMarkdown'], [IMPRINTS, (s: string) => s], 'generateImprint');
const privacy = unit('app/privacy_notice_config.mjs', ['PRIVACY_TEMPLATES', 'safeMarkdown', 'selectVariant'], [PRIVACY, (s: string) => s, selectVariant], 'generatePrivacyNotice');
const CONSENTS = [{ id: 'study', title: 'Study', description: 'Study text', body: '{{name}} studies games.\n:::institute\nStored at the institute.\n:::\n:::railway\nStored on Railway.\n:::' }];
const { createTemplateLibrary } = unit('deployment/templates.js', ['CONSENT_SUMMARY', 'createConsentEditor', 'CONSENT_TEMPLATES', 'IMPRINT_TEMPLATES', 'PRIVACY_TEMPLATES', 'safeMarkdown', 'selectVariant', 'generateImprint', 'generatePrivacyNotice'], [readFileSync(resolve(base, '../templates/consent-summary.md'), 'utf8'), createConsentEditor, CONSENTS, IMPRINTS, PRIVACY, safeMarkdown, selectVariant, imprint.generateImprint, privacy.generatePrivacyNotice], 'createTemplateLibrary');

/** Mounts the library against an in-memory template store. */
function mountLibrary() {
  document.body.innerHTML = '<section id="templates"></section>';
  const root = document.querySelector('#templates')!;
  let records: any[] = [];
  const request = vi.fn(async (path: string, options?: any) => {
    if (options?.method === 'POST') {
      const saved = { id: 1, revision: 1, name: options.body.name, documents: structuredClone(options.body.documents) };
      records = [saved];
      return saved;
    }
    if (options?.method === 'DELETE') {
      records = records.filter(record => path !== `/templates/${record.id}`);
      return undefined;
    }
    return { templates: records };
  });
  const library = createTemplateLibrary(root, request, vi.fn());
  const text = (key: string) => root.querySelector<HTMLTextAreaElement>(`[data-notice-text="${key}"]`)!.value;
  const input = (selector: string, value: string) => fireEvent.input(root.querySelector(selector)!, { target: { value } });
  return { root, request, library, text, input, records: () => records };
}

/** Today's local date in the format the page writes for "last updated". */
function today() {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

/** All inputs share one top section; the three previews follow it under their own headers. */
it('places one shared input section above the three document previews', () => {
  const { root } = mountLibrary();
  const sections = Array.from(root.querySelectorAll('.template-section'));
  expect(sections.map(section => section.querySelector('h2')!.textContent)).toEqual(['Study details', 'Landing-page summary', 'Informed consent', 'Imprint', 'Privacy notice']);
  for (const preview of sections.slice(1)) expect(preview.querySelector('input, select, textarea')).toBeNull();
  expect(sections[0].querySelector('[data-consent-editor]')).not.toBeNull();
  expect(root.querySelectorAll('select[data-template-jurisdiction]')).toHaveLength(1);
  expect(root.querySelectorAll('[data-consent-fact="name"]')).toHaveLength(1);
  expect(root.querySelectorAll('[data-notice-field="notice:Address"]')).toHaveLength(1);
  expect(root.querySelector('[data-template-jurisdiction] option[value="DE"]')!.textContent).toBe('Germany');
  expect(root.querySelector('[data-privacy-scope]')!.textContent).toBe('EU scope');
});

/** Shared saves retain all three documents and editing metadata, without publishing an experiment. */
it('opens default consent, shares fields with notices, and preserves saved and unsaved drafts', async () => {
  const { root, request, library, text, input, records } = mountLibrary();
  await library.refresh();
  expect(root.querySelector<HTMLSelectElement>('[data-template-jurisdiction]')!.value).toBe('EU');
  expect(root.querySelector('[data-generate-consent]')).toBeNull();
  expect(root.querySelectorAll('.consent-item')).toHaveLength(1);
  input('[data-consent-fact="name"]', 'Alex');
  input('[data-consent-fact="institute"]', 'Test Institute');
  input('[data-consent-fact="email"]', 'study@example.org');
  input('[data-library-name]', 'My study');
  expect(text('imprint')).toContain('Operator: Test Institute. Contact Alex, study@example.org.');
  expect(text('privacy_notice')).toContain('Contact Alex at Test Institute, study@example.org');
  expect(root.querySelector('[data-consent-previews]')!.textContent).toContain('Alex studies games.');
  fireEvent.submit(root.querySelector('form')!);
  await waitFor(() => expect(root.querySelector('[data-library-status]')!.textContent).toContain('Template saved'));
  const [saved] = records();
  expect(saved.documents.imprint.country).toBe('EU');
  expect(saved.documents.privacy_notice.jurisdiction).toBe('EU');
  expect(saved.documents.consents[0].body).toContain('Alex studies games.');
  expect(saved.documents.consents[0].editor_data.values.name).toBe('Alex');
  expect(saved.documents.imprint.text).toContain('Operator: Test Institute. Contact Alex, study@example.org.');
  expect(saved.documents.notice_fields.imprint.values.name).toBe('Alex');
  expect(Array.from(root.querySelectorAll('[data-notice-preview="imprint"] mark'), mark => mark.textContent)).toContain('Alex');
  expect(saved.documents.imprint.text).not.toContain('<mark');
  expect(saved.documents.privacy_notice.text).toContain('Contact Alex at Test Institute, study@example.org');
  input('[data-consent-fact="name"]', 'Sam');
  expect(text('imprint')).toContain('Contact Sam,');
  expect(text('privacy_notice')).toContain('Contact Sam at');
  input('[data-library-name]', 'Unfinished edits');
  fireEvent.click(root.querySelector('[data-library-new]')!);
  fireEvent.change(root.querySelector('[data-library-select]')!, { target: { value: '1' } });
  expect(root.querySelector<HTMLInputElement>('[data-library-name]')!.value).toBe('Unfinished edits');
  expect(request.mock.calls.every(([path]) => path === '/templates')).toBe(true);
});

/** Selecting a shared template edits only a local document snapshot; published config stays intact. */
it('applies documents to an experiment draft without changing saved configuration', async () => {
  const source = readFileSync(resolve(base, 'app/admin_dashboard.js'), 'utf8');
  const start = source.indexOf('async function initializeDocumentTemplateSelection()');
  const end = source.indexOf('// Renders one curated typed Parlando setting.', start);
  document.body.innerHTML = '<div id="form"><div data-document-template-selection><select data-document-template-choice><option value="">Choose</option></select><button data-apply-document-template disabled></button><button data-copy-document-template></button><span data-document-template-status></span></div></div>';
  const state = { configValue: { direct: { consents: [{ body: 'Published' }], enabled: true }, session: { limit: 10 } }, documentTemplateDraft: {} };
  const documents = { consents: [{ body: 'Shared draft' }], imprint: { text: 'Imprint' }, privacy_notice: { text: 'Privacy' } };
  const fetch = vi.fn(async () => ({ ok: true, json: async () => ({ templates: [{ id: 1, name: 'Shared', documents: { ...documents, notice_fields: { private: true } } }] }) }));
  const initialize = new Function('configForm', 'state', 'fetch', 'escapeHtml', 'previewConsentFromEditor', 'refreshDraftActivationWarning', source.slice(start, end) + '\nreturn initializeDocumentTemplateSelection;')(document.querySelector('#form'), state, fetch, (s: string) => s, vi.fn(), vi.fn());
  await initialize();
  fireEvent.change(document.querySelector('select')!, { target: { value: '1' } });
  fireEvent.click(document.querySelector('[data-apply-document-template]')!);
  expect(state.documentTemplateDraft).toEqual(documents);
  expect(state.configValue.direct.consents[0].body).toBe('Published');
  expect(state.configValue.direct.enabled).toBe(true);
  expect(state.configValue.session.limit).toBe(10);
  expect(fetch).toHaveBeenCalledOnce();
});

/** Details both notices ask for have one input; "last updated" is the creation date. */
it('shares notice details, dates new documents, and keeps values across jurisdictions', async () => {
  const { root, text, input, records } = mountLibrary();
  const field = (name: string) => root.querySelector<HTMLTextAreaElement>(`[data-notice-field="notice:${name}"]`)!;
  expect(Array.from(root.querySelectorAll('[data-notice-field]'), item => item.getAttribute('data-notice-field'))).toEqual(['notice:Address', 'notice:Legal form', 'notice:Register']);
  expect(root.querySelector('[data-last-updated]')!.textContent).toBe(today());
  expect(text('privacy_notice')).toContain(`Last updated: ${today()}`);
  expect(root.querySelector('[data-notice-field*="reviewed" i]')).toBeNull();
  input('[data-notice-field="notice:Address"]', 'Example road 1');
  input('[data-notice-field="notice:Legal form"]', 'University');
  input('[data-notice-field="notice:Register"]', 'Registration 123');
  expect(text('imprint')).toContain('Address: Example road 1\nLegal form: University\nRegister: Registration 123');
  expect(text('privacy_notice')).toContain('Address: Example road 1');
  fireEvent.submit(root.querySelector('form')!);
  await waitFor(() => expect(root.querySelector('[data-library-status]')!.textContent).toContain('Template saved'));
  expect(field('Address').value).toBe('Example road 1');
  expect(records()[0].documents.privacy_notice.text).toContain(`Last updated: ${today()}`);
  input('[data-notice-field="notice:Legal form"]', '');
  expect(text('imprint')).toContain('Legal form: {{if applicable}}\nRegister: Registration 123');
  input('[data-consent-fact="name"]', 'Alex');
  fireEvent.change(root.querySelector('[data-template-jurisdiction]')!, { target: { value: 'DE' } });
  expect(root.querySelectorAll('[data-notice-field]')).toHaveLength(0);
  expect(text('imprint')).toContain('Contact Alex');
  expect(text('privacy_notice')).toBe('');
  expect(root.querySelector('[data-notice-preview="privacy_notice"]')!.textContent).toContain('No privacy notice template');
  fireEvent.change(root.querySelector('[data-template-jurisdiction]')!, { target: { value: 'EU' } });
  expect(text('imprint')).toContain('Address: Example road 1');
  expect(text('privacy_notice')).toContain('Contact Alex at');
});

/** Deleting asks first, sends the loaded revision, and returns to a new draft. */
it('deletes the selected saved template after confirmation', async () => {
  const { root, request, input, records } = mountLibrary();
  const remove = root.querySelector<HTMLButtonElement>('[data-library-delete]')!;
  expect(remove.disabled).toBe(true);
  input('[data-library-name]', 'Disposable');
  fireEvent.submit(root.querySelector('form')!);
  await waitFor(() => expect(root.querySelector('[data-library-status]')!.textContent).toContain('Template saved'));
  expect(remove.disabled).toBe(false);
  const confirm = vi.spyOn(window, 'confirm').mockReturnValueOnce(false).mockReturnValueOnce(true);
  fireEvent.click(remove);
  expect(records()).toHaveLength(1);
  fireEvent.click(remove);
  await waitFor(() => expect(root.querySelector('[data-library-status]')!.textContent).toBe('Template "Disposable" deleted.'));
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(request).toHaveBeenCalledWith('/templates/1', { method: 'DELETE', body: { expected_revision: 1 } });
  expect(records()).toHaveLength(0);
  expect(root.querySelectorAll('[data-library-select] option')).toHaveLength(1);
  expect(root.querySelector<HTMLInputElement>('[data-library-name]')!.value).toBe('Default template');
  expect(remove.disabled).toBe(true);
  confirm.mockRestore();
});

/** External hosting regenerates all hosting-dependent documents, keeps shared values, and is saved. */
it('switches documents to the Railway variant and saves the hosting choice', async () => {
  const { root, text, input, records } = mountLibrary();
  const consentText = () => root.querySelector('[data-consent-previews]')!.textContent!;
  const hosting = root.querySelector<HTMLInputElement>('[data-template-hosting]')!;
  expect(hosting.checked).toBe(false);
  expect(text('privacy_notice')).toContain('Hosted by the institute.');
  expect(consentText()).toContain('Stored at the institute.');
  input('[data-consent-fact="name"]', 'Alex');
  fireEvent.click(hosting);
  expect(text('privacy_notice')).toContain('Hosted by Railway for {{Railway backup retention}}.');
  expect(text('privacy_notice')).not.toContain('institute.');
  expect(text('privacy_notice')).not.toContain(':::');
  expect(consentText()).toContain('Alex studies games.');
  expect(consentText()).toContain('Stored on Railway.');
  expect(root.querySelectorAll('[data-notice-field="notice:Railway backup retention"]')).toHaveLength(1);
  input('[data-notice-field="notice:Railway backup retention"]', '6 days');
  expect(text('privacy_notice')).toContain('Hosted by Railway for 6 days.');
  fireEvent.submit(root.querySelector('form')!);
  await waitFor(() => expect(root.querySelector('[data-library-status]')!.textContent).toContain('Template saved'));
  expect(records()[0].documents.hosting).toBe('railway');
  expect(records()[0].documents.consents[0].body).toContain('Stored on Railway.');
  expect(root.querySelector<HTMLInputElement>('[data-template-hosting]')!.checked).toBe(true);
});

/** The short version shares facts but keeps conductor edits across save and reopening. */
it('saves an editable summary with shared facts and restores its bindings', async () => {
  const { root, library, input, records } = mountLibrary();
  await library.refresh();
  input('[data-consent-fact="name"]', 'Alex');
  input('[data-consent-fact="payment"]', '€14 per hour');
  const field = root.querySelector<HTMLTextAreaElement>('[data-summary-text="0"]')!;
  expect(field.value).toContain('€14 per hour');
  expect(field.value).toContain('Alex');
  input('[data-summary-text="0"]', field.value + '\nStudy-specific clarification.');
  fireEvent.submit(root.querySelector('form')!);
  await waitFor(() => expect(records()).toHaveLength(1));
  expect(records()[0].documents.consents[0].summary).toContain('Study-specific clarification.');
  input('[data-consent-fact="name"]', 'Sam');
  expect(root.querySelector('[data-summary-previews]')!.textContent).toContain('Sam');
  expect(field.value).toContain('Study-specific clarification.');
});
