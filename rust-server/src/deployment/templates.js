import { createConsentEditor } from './consent-config.js';
import CONSENT_SUMMARY from './consent-summary.js';
import CONSENT_TEMPLATES from './consent-templates.js';
import IMPRINT_TEMPLATES from './imprint-templates.js';
import PRIVACY_TEMPLATES from './privacy-notice-templates.js';
import { safeMarkdown, selectVariant } from './document-markdown.js';
import { generateImprint } from './imprint-config.js';
import { generatePrivacyNotice } from './privacy-notice-config.js';

// Escapes untrusted library names and document values for attribute and text contexts.
function escapeHtml(value) {
  return String(value ?? '').replace(/[&<>"']/g, ch => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch]));
}
const consent = createConsentEditor({ templates: CONSENT_TEMPLATES, escapeHtml, safeMarkdown, selectVariant });

// One jurisdiction selects both notices. A jurisdiction offered by only one catalogue
// leaves the other notice empty rather than substituting another jurisdiction's text.
const JURISDICTIONS = [...new Map([...PRIVACY_TEMPLATES, ...IMPRINT_TEMPLATES].map(template => [template.id, template.title])).entries()];
const NOTICES = {
  imprint: { title: 'Imprint', templates: IMPRINT_TEMPLATES, generate: generateImprint, selector: 'country', maxlength: 20000 },
  privacy_notice: { title: 'Privacy notice', templates: PRIVACY_TEMPLATES, generate: generatePrivacyNotice, selector: 'jurisdiction', maxlength: 100000 },
};

// Returns the local calendar date as YYYY-MM-DD for the automatic "last updated" value.
function today() {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

// Returns a notice's template text for a jurisdiction and hosting variant, or '' when its
// catalogue lacks the jurisdiction.
function noticeTemplate(key, jurisdiction, hosting) {
  return NOTICES[key].templates.some(template => template.id === jurisdiction) ? NOTICES[key].generate(jurisdiction, hosting) : '';
}

// Owns shared document drafts; saving never writes an experiment configuration.
// The page has one input section whose values fill every document, followed by one
// preview per document. `values` is the single source for every field: consent facts,
// notice-only fields (keyed `notice:<label>`) and the automatic `last_updated` date.
export function createTemplateLibrary(root, request, notify) {
  let records = [];
  let current = null;
  const drafts = new Map();
  let notices = {};
  let summaries = [];
  let values = {};
  root.innerHTML = `<p>Create reusable document templates, then apply a saved template in an experiment's configuration. Saving here does not change published experiment pages.</p>
    <form data-library-form>
      <div class="template-toolbar">
        <label class="template-choice">Saved template<select data-library-select><option value="">New template</option></select></label>
        <button type="button" data-library-new>New template</button>
        <button type="button" data-library-delete disabled>Delete template</button>
        <label class="template-name">Template name<input data-library-name maxlength="200" required></label>
        <button class="primary" type="submit">Save template</button>
        <span role="status" data-library-status></span>
      </div>
      <div data-library-editors></div>
    </form>`;
  const select = root.querySelector('[data-library-select]');
  const form = root.querySelector('[data-library-form]');
  const editors = root.querySelector('[data-library-editors]');
  const name = root.querySelector('[data-library-name]');
  const status = root.querySelector('[data-library-status]');
  const remove = root.querySelector('[data-library-delete]');

  // Returns the current shared jurisdiction.
  const jurisdiction = () => editors.querySelector('[data-template-jurisdiction]').value;
  // Returns the hosting variant: `railway` when external hosting is ticked, else `institute`.
  const hosting = () => editors.querySelector('[data-template-hosting]').checked ? 'railway' : 'institute';

  // Captures the documents and landing summaries as one snapshot with field bindings.
  function read() {
    const notice = key => ({
      [NOTICES[key].selector]: NOTICES[key].templates.some(template => template.id === jurisdiction()) ? jurisdiction() : '',
      text: editors.querySelector(`[data-notice-text="${key}"]`).value,
    });
    return {
      id: current?.id ?? null, expected_revision: current?.revision ?? 0, name: name.value,
      documents: {
        consents: Array.from(editors.querySelectorAll('.consent-item')).map((item, index) => ({ ...consent.readConsentItem(item), summary: summaries[index].body, summary_editor_data: structuredClone(summaries[index].data) })),
        imprint: notice('imprint'),
        privacy_notice: notice('privacy_notice'),
        hosting: hosting(),
        notice_fields: { imprint: structuredClone(notices.imprint.data), privacy_notice: structuredClone(notices.privacy_notice.data) },
      },
    };
  }

  // Keeps the current document draft when moving between saved templates.
  function stash() { drafts.set(String(current?.id || ''), read()); }

  // Redraws document and landing-summary previews from their linked text.
  function renderPreviews() {
    editors.querySelector('[data-consent-previews]').innerHTML = Array.from(editors.querySelectorAll('.consent-item'), item =>
      `<div class="document-markdown">${consent.renderConsentPreview(item)}</div>`).join('');
    editors.querySelector('[data-summary-previews]').innerHTML = summaries.map(summary => consent.renderLinkedPreview(summary)).join('');
    for (const key of Object.keys(NOTICES)) {
      editors.querySelector(`[data-notice-preview="${key}"]`).innerHTML = notices[key].body.trim()
        ? consent.renderLinkedPreview(notices[key])
        : `<p class="muted">No ${NOTICES[key].title.toLowerCase()} template exists for this jurisdiction.</p>`;
    }
  }

  // Shows one input per notice-only placeholder across both notices, so a detail that
  // the imprint and privacy notice both ask for (same label) has a single control.
  function renderNoticeFields() {
    const keys = [...new Set(Object.values(notices).flatMap(notice =>
      notice.data.bindings.map(binding => binding.key).filter(key => key.startsWith('notice:'))))];
    editors.querySelector('[data-notice-fields]').innerHTML = keys.map(key =>
      `<label><span>${escapeHtml(key.slice(7))}</span><textarea rows="2" data-notice-field="${escapeHtml(key)}">${escapeHtml(values[key] || '')}</textarea></label>`).join('');
  }

  // Writes one shared value into every document that binds it.
  function applyValue(key, value) {
    values[key] = value;
    summaries.forEach((summary, index) => {
      consent.updateLinkedText(summary, key, value);
      editors.querySelector(`[data-summary-text="${index}"]`).value = summary.body;
    });
    consent.setConsentFact(editors.querySelector('[data-consent-editor]'), key, value);
    for (const notice of Object.keys(NOTICES)) {
      consent.updateLinkedText(notices[notice], key, value);
      editors.querySelector(`[data-notice-text="${notice}"]`).value = notices[notice].body;
    }
  }

  // Applies every shared value, e.g. after a document was regenerated from its template.
  function applyAllValues() {
    for (const [key, value] of Object.entries(values)) applyValue(key, value);
    editors.querySelector('[data-last-updated]').textContent = values.last_updated;
  }

  // Shows applicability guidance for the chosen jurisdiction without changing content.
  function updateScope() {
    editors.querySelector('[data-privacy-scope]').textContent = PRIVACY_TEMPLATES.find(template => template.id === jurisdiction())?.description || '';
  }

  // Restores a saved or in-session draft without discarding work when switching templates.
  function show(record) {
    current = record;
    const draft = drafts.get(String(record?.id || ''));
    if (draft && current) current = { ...current, revision: draft.expected_revision };
    const documents = structuredClone(draft?.documents || record?.documents || {});
    const chosen = documents.privacy_notice?.jurisdiction || documents.imprint?.country
      || (documents.privacy_notice?.text?.trim() || documents.imprint?.text?.trim() ? '' : 'EU');
    const chosenHosting = documents.hosting === 'railway' ? 'railway' : 'institute';
    // Start empty notices from the chosen templates while preserving saved text.
    for (const key of Object.keys(NOTICES)) {
      if (!documents[key]?.text?.trim()) {
        documents[key] = { text: noticeTemplate(key, chosen, chosenHosting) };
        if (documents.notice_fields) delete documents.notice_fields[key];
      }
    }
    // Saved documents each stored their own copy of shared values; merge the non-empty ones.
    const stored = [documents.notice_fields?.privacy_notice, documents.notice_fields?.imprint, documents.consents?.[0]?.editor_data];
    values = Object.assign({}, ...stored.map(data => Object.fromEntries(Object.entries(data?.values || {}).filter(([, value]) => value))));
    values.last_updated ||= today();
    summaries = (documents.consents?.length ? documents.consents : [{}]).map(item => consent.createLinkedText(item.summary || CONSENT_SUMMARY, item.summary_editor_data));
    name.value = draft?.name ?? record?.name ?? 'Default template';
    select.value = record ? String(record.id) : '';
    const options = [['', 'Select jurisdiction'], ...JURISDICTIONS].map(([id, title]) =>
      `<option value="${escapeHtml(id)}" ${id === chosen ? 'selected' : ''}>${escapeHtml(title)}</option>`).join('');
    const textEditor = key => `<details class="template-text"><summary>${NOTICES[key].title} text</summary><textarea rows="16" maxlength="${NOTICES[key].maxlength}" data-notice-text="${key}">${escapeHtml(documents[key].text)}</textarea></details>`;
    editors.innerHTML = `<section class="template-section template-inputs"><h2>Study details</h2><div class="template-inputs-body">
        <p class="config-help">These details fill the informed consent, imprint and privacy notice previewed below.</p>
        <div class="template-fields"><label><span>Jurisdiction</span><select data-template-jurisdiction>${options}</select></label><label class="template-check"><input type="checkbox" data-template-hosting ${chosenHosting === 'railway' ? 'checked' : ''}><span>External hosting (Railway)</span></label>${consent.renderConsentFacts(values)}</div>
        <p class="config-help" data-privacy-scope></p>
        <div class="template-fields" data-notice-fields></div>
        <p class="config-help">Last updated: <strong data-last-updated></strong>, set automatically to the date this document was created.</p>
        ${consent.renderConsentEditor({ path: 'direct.consents' }, documents.consents || [], chosenHosting)}
        <p class="config-help">Review the landing-page summary whenever you change the full consent, especially data collection. Participants see the summary, links to the full documents, and the original consent declarations.</p>
        ${summaries.map((summary, index) => `<label>Landing-page summary<textarea rows="12" maxlength="20000" data-summary-text="${index}">${escapeHtml(summary.body)}</textarea></label>`).join('')}
        ${textEditor('imprint')}${textEditor('privacy_notice')}
        <p class="config-help">Changing the jurisdiction replaces both notice drafts with its templates. Changing external hosting also replaces the informed consent, including edits to its data-collection sections. The informed consent’s {{privacy notice URL}} is filled in automatically with each experiment’s own privacy notice page. Replace any other remaining {{placeholders}} directly in the text. Save this template to reuse it in experiments.</p>
      </div></section>
      <section class="template-section"><h2>Landing-page summary</h2><div class="document-markdown" data-summary-previews></div></section>
      <section class="template-section"><h2>Informed consent</h2><div data-consent-previews></div></section>
      <section class="template-section"><h2>Imprint</h2><div class="document-markdown" data-notice-preview="imprint"></div></section>
      <section class="template-section"><h2>Privacy notice</h2><div class="document-markdown" data-notice-preview="privacy_notice"></div></section>`;
    consent.initializeConsentEditor(editors.querySelector('[data-consent-editor]'), renderPreviews);
    for (const key of Object.keys(NOTICES)) notices[key] = consent.createLinkedText(documents[key].text, documents.notice_fields?.[key], true);
    applyAllValues();
    updateScope();
    renderNoticeFields();
    renderPreviews();
    remove.disabled = !record;
    status.textContent = record ? `Template revision ${record.revision}` : 'New draft';
  }

  // Shared inputs: any study or notice field updates every document that uses it.
  editors.addEventListener('input', event => {
    const key = event.target.dataset.consentFact || event.target.dataset.noticeField;
    if (key) {
      applyValue(key, event.target.value);
      renderPreviews();
    } else if (event.target.matches('[data-summary-text]')) {
      consent.editLinkedText(summaries[Number(event.target.dataset.summaryText)], event.target.value);
      renderPreviews();
    } else if (event.target.matches('[data-notice-text]')) {
      consent.editLinkedText(notices[event.target.dataset.noticeText], event.target.value);
      renderNoticeFields();
      renderPreviews();
    }
  });
  // A new jurisdiction or hosting choice creates new notice documents, dated today, from
  // their templates. A hosting change also regenerates the consent form in that variant;
  // shared study values are applied again to every new document.
  editors.addEventListener('change', event => {
    const hostingChanged = event.target.matches('[data-template-hosting]');
    if (!hostingChanged && !event.target.matches('[data-template-jurisdiction]')) return;
    if (hostingChanged) {
      const previous = editors.querySelector('[data-consent-editor]');
      previous.insertAdjacentHTML('afterend', consent.renderConsentEditor({ path: 'direct.consents' }, [], hosting()));
      previous.remove();
      consent.initializeConsentEditor(editors.querySelector('[data-consent-editor]'), renderPreviews);
    }
    for (const key of Object.keys(NOTICES)) notices[key] = consent.createLinkedText(noticeTemplate(key, jurisdiction(), hosting()), undefined, true);
    values.last_updated = today();
    applyAllValues();
    updateScope();
    renderNoticeFields();
    renderPreviews();
  });

  // Refreshes saved choices while leaving the open editor and unsaved text intact.
  async function refresh() {
    const result = await request('/templates');
    records = result.templates;
    select.innerHTML = '<option value="">New template</option>' + records.map(record => `<option value="${record.id}">${escapeHtml(record.name)}</option>`).join('');
    select.value = current ? String(current.id) : '';
    if (!editors.childElementCount) show(null);
  }

  select.addEventListener('change', () => {
    stash();
    show(records.find(record => String(record.id) === select.value) || null);
  });
  root.querySelector('[data-library-new]').addEventListener('click', () => {
    stash();
    show(null);
  });
  // Disables every control while one server request runs, reporting failures in the status
  // line. Afterwards Delete stays enabled only for a saved template.
  async function locked(progress, action) {
    const controls = Array.from(root.querySelectorAll('input, select, textarea, button')).map(control => [control, control.disabled]);
    controls.forEach(([control]) => { control.disabled = true; });
    status.textContent = progress;
    try {
      await action();
    } catch (error) {
      status.textContent = error.message;
      notify(error.message, true);
    } finally {
      controls.forEach(([control, disabled]) => { control.disabled = disabled; });
      remove.disabled = !current;
    }
  }

  form.addEventListener('submit', event => {
    event.preventDefault();
    locked('Saving…', async () => {
      const saved = await request('/templates', { method: 'POST', body: read() });
      drafts.delete(String(current?.id || ''));
      current = saved;
      await refresh();
      show(saved);
      status.textContent = 'Template saved. Existing experiment pages are unchanged.';
    });
  });
  // Deletion is permanent and asks first. The server refuses it if someone saved a newer
  // revision; experiments that applied the template keep their own copies.
  remove.addEventListener('click', () => {
    if (!current) return;
    const target = current;
    if (!confirm(`Delete the template "${target.name}"? This cannot be undone. Experiments that already use it keep their documents.`)) return;
    locked('Deleting…', async () => {
      await request(`/templates/${target.id}`, { method: 'DELETE', body: { expected_revision: target.revision } });
      drafts.delete(String(target.id));
      current = null;
      await refresh();
      show(null);
      status.textContent = `Template "${target.name}" deleted.`;
    });
  });
  show(null);
  return { refresh };
}
