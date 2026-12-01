import { safeMarkdown } from './document-markdown.js';
// Disk-loaded country templates; saved plain text remains authoritative.
import IMPRINT_TEMPLATES from './imprint-templates.js';

// Loads the chosen Markdown verbatim so required facts stay visible as editable placeholders.
export function generateImprint(country) {
  if (!country) return '';
  const template = IMPRINT_TEMPLATES.find(item => item.id === country);
  if (!template) throw new Error('Unsupported imprint country');
  return template.body;
}

// Renders imprint Markdown in the dashboard's Privacy tab while keeping raw HTML inert.
// Draft labeling distinguishes the immediate preview from the saved public page/download.
export function renderImprintPreview(text = '', savedText = '') {
  if (!text.trim()) return '<p class="muted">Choose a jurisdiction and complete the imprint in a document template.</p>';
  const status = text === savedText ? 'Saved imprint' : 'Draft preview — save a new revision to update the public page and download.';
  return `<p class="muted small">${status}</p><article class="privacy-document"><h1>Imprint</h1><div class="document-markdown">${safeMarkdown(text)}</div></article>`;
}

