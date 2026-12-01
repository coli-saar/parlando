import { safeMarkdown, selectVariant } from './document-markdown.js';
// Jurisdiction Markdown is loaded at startup and supplied by the authenticated catalogue asset.
import PRIVACY_TEMPLATES from './privacy-notice-templates.js';

// Returns the template for one jurisdiction and hosting variant (`institute` or `railway`)
// without interpolating or inferring any study facts.
export function generatePrivacyNotice(jurisdiction, hosting = 'institute') {
  if (!jurisdiction) return '';
  const template = PRIVACY_TEMPLATES.find(t => t.id === jurisdiction);
  if (!template) throw new Error('Unsupported privacy notice jurisdiction');
  return selectVariant(template.body, hosting);
}

// Escaped previews use the exact snapshot that will be saved; links open the saved public notice.
export function renderPrivacyNoticePreview(text = '', saved = '') {
  if (!text.trim()) return '<p class="muted">Please configure the privacy notice.</p>';
  return `<p class="muted small">${text === saved ? 'Saved privacy notice' : 'Draft preview — save a new revision to publish.'}</p><article class="privacy-document"><h1>Privacy notice</h1><div class="document-markdown">${safeMarkdown(text)}</div></article>`;
}
