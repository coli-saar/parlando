// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { ParticipantConsentForm } from './consent';

afterEach(cleanup);
const consent = { id: 'consent', title: 'Consent Form', required: true,
  summary: '**Short overview**', body: 'Full explanation.\n\nI have read and adhere to the rules.\n\nI confirm that I am at least 18.\n\nI agree to participate in the study.' };

/** A summary cannot bypass the complete form's three declarations. */
it('renders the summary, full-document links and all original declarations', () => {
  const onChange = vi.fn();
  render(<ParticipantConsentForm consent={consent} onChange={onChange} informationUrl="/information/participants/" privacyUrl="/information/privacy/" />);
  expect(screen.queryByText('Full explanation.')).toBeNull();
  expect(screen.getByText('Short overview').tagName).toBe('STRONG');
  expect(screen.getByRole('link', { name: 'full informed consent' }).getAttribute('href')).toBe('/information/participants/');
  const checks = screen.getAllByRole('checkbox');
  expect(checks).toHaveLength(3);
  fireEvent.click(checks[0]);
  expect(onChange).toHaveBeenLastCalledWith(false);
  fireEvent.click(checks[1]);
  fireEvent.click(checks[2]);
  expect(onChange).toHaveBeenLastCalledWith(true);
  fireEvent.click(checks[1]);
  expect(onChange).toHaveBeenLastCalledWith(false);
});

/** Existing forms and clients without a full-document URL retain the full entry text. */
it('shows the full form when no usable summary or full-document link is available', () => {
  const { rerender } = render(<ParticipantConsentForm consent={consent} onChange={() => {}} />);
  expect(screen.getByText('Full explanation.')).toBeTruthy();
  rerender(<ParticipantConsentForm consent={{ ...consent, summary: '' }} onChange={() => {}} informationUrl="/information/participants/" />);
  expect(screen.getByText('Full explanation.')).toBeTruthy();
});
