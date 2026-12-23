import { usePage } from '@inertiajs/react';
import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { Trans, useLingui } from '@lingui/react/macro';
import { useEffect, useState } from 'react';

// Keyed by the `Notice` the server flashes (src/http/notice.rs).
const notices: Record<string, MessageDescriptor> = {
  account_created: msg`Your account has been created. We've sent you a link to confirm your email address.`,
  verification_link_sent: msg`We've sent you a new confirmation link.`,
  verification_link_invalid: msg`That confirmation link is invalid or has expired. Ask for a new one below.`,
  email_verified: msg`Your email address is confirmed.`,
  organization_updated: msg`The organisation has been updated.`,
  team_updated: msg`The team has been updated.`,
  team_deleted: msg`The team has been deleted.`,
  repository_updated: msg`The repository has been updated.`,
  repository_published: msg`The repository has been published.`,
  form_published: msg`The changes to the form have been published.`,
  repository_reopened: msg`The repository has been reopened.`,
  repository_closed: msg`The repository has been closed.`,
  repository_deleted: msg`The repository has been deleted.`,
  application_started: msg`Your application has been started.`,
  submitted_meanwhile: msg`This application was submitted meanwhile, so your last changes weren't saved.`,
  form_changed_meanwhile: msg`The form was changed meanwhile. Your last answer was to something it no longer asks for, so it wasn't saved.`,
  correction_sent: msg`Your corrections have been sent.`,
  correction_unchanged: msg`Your corrections changed nothing, so there was nothing to send.`,
  correction_discarded: msg`Your corrections have been discarded.`,
  correction_in_conflict: msg`Your corrections weren't sent: some of what you changed was changed meanwhile. Choose what to keep, then send them again.`,
  correction_closed_meanwhile: msg`Your last corrections weren't saved: they were sent or discarded from elsewhere, or the review of the application has started.`,
  review_started_meanwhile: msg`The review of this application has started, so it can no longer be corrected.`,
  correction_open_as_owner: msg`You are already correcting this application as one of its owners. Send or discard those corrections first.`,
  correction_open_as_reviewer: msg`You are already correcting this application as one of its reviewers. Send or discard those corrections first.`,
  assessment_submitted: msg`Your answers have been submitted. The other reviewers can now see them.`,
  assessment_unchanged: msg`Your answers changed nothing, so there was nothing to submit.`,
  assessment_discarded: msg`Your changes have been discarded.`,
  assessment_in_conflict: msg`Your answers weren't submitted: some of what you changed was changed meanwhile. Choose what to keep, then submit them again.`,
  assessment_closed_meanwhile: msg`Your last answers weren't saved: they were submitted or discarded from elsewhere.`,
  decision_lacks_answers: msg`No decision was made: some fields for reviewers only have to be answered first.`,
  review_started: msg`The application is now under review.`,
  review_cancelled: msg`The review has been cancelled. The application is submitted again.`,
  application_decided: msg`Your decision has been recorded.`,
  review_reopened: msg`The decision has been taken back. The application is under review again.`,
  application_changed_meanwhile: msg`Another reviewer changed this application meanwhile, so nothing was done. Check its state before trying again.`,
  team_assigned: msg`The team has been assigned to the repository.`,
  team_unassigned: msg`The team is no longer assigned to the repository.`,
  default_team_changed: msg`Submitted applications will go to the new default team.`,
  path_added: msg`The path has been added to the repository.`,
  path_promoted: msg`The repository has a new canonical path.`,
  path_released: msg`The path has been released.`,
  node_added: msg`The element has been added to the form.`,
  node_updated: msg`The element has been updated.`,
  node_moved: msg`The element has been moved.`,
  node_removed: msg`The element has been removed from the form.`,
  page_added: msg`The page has been added to the form.`,
  page_updated: msg`The page has been updated.`,
  page_moved: msg`The page has been moved.`,
  page_removed: msg`The page has been removed from the form.`,
  page_moved_first_page_opened: msg`The page has been moved. The first page of a form is always shown, so the one that is now first has lost its condition.`,
  page_removed_first_page_opened: msg`The page has been removed from the form. The first page of a form is always shown, so the one that is now first has lost its condition.`,
  node_updated_conditions_incomplete: msg`The element has been updated. Conditions that depended on it are no longer complete: check the elements they belong to.`,
  node_moved_conditions_incomplete: msg`The element has been moved. Conditions that depended on where it was are no longer complete: check the elements they belong to.`,
  node_removed_conditions_incomplete: msg`The element has been removed from the form. Conditions that depended on it are no longer complete: check the elements they belong to.`,
  label_added: msg`The label has been added.`,
  label_updated: msg`The label has been updated.`,
  label_deleted: msg`The label has been deleted.`,
  view_added: msg`The view has been added.`,
  view_renamed: msg`The view has been renamed.`,
  view_deleted: msg`The view has been deleted.`,
  member_invited: msg`An invitation has been sent. They will join once they accept it.`,
  member_removed: msg`The member has been removed.`,
  owner_removed: msg`The owner has been removed.`,
  organization_left: msg`You have left the organisation.`,
  team_left: msg`You have left the team.`,
  application_left: msg`You no longer own the application.`,
  invitation_cancelled: msg`The invitation has been cancelled.`,
  invitation_accepted: msg`You have accepted the invitation.`,
  invitation_declined: msg`You have declined the invitation.`,
  language_changed: msg`Your language has been changed.`,
  password_changed: msg`Your password has been changed. We've confirmed it by email and signed you out of your other sessions.`,
  session_ended: msg`That session has been signed out.`,
  other_sessions_ended: msg`Your other sessions have been signed out.`,
  email_added: msg`The address has been added. We've sent it a link for you to confirm it.`,
  email_removed: msg`The address has been removed.`,
  primary_email_changed: msg`Your primary email address has been changed. We've told the previous one by email.`,
  passkey_added: msg`The passkey has been added. We've confirmed it by email.`,
  passkey_removed: msg`The passkey has been removed. It no longer signs in to your account.`,
  access_token_created: msg`The access token has been created. We've confirmed it by email.`,
  access_token_revoked: msg`The access token has been revoked. It no longer works.`,
  reset_link_sent: msg`If an account signs in with that address, we've sent it a link to choose a new password.`,
  reset_link_invalid: msg`That reset link is invalid or has expired. Ask for a new one below.`,
  password_reset: msg`Your password has been reset. We've confirmed it by email and signed you out everywhere else.`,
};

// Those that tell of something that wasn't done.
const refusals = new Set([
  'submitted_meanwhile',
  'form_changed_meanwhile',
  'correction_in_conflict',
  'correction_closed_meanwhile',
  'review_started_meanwhile',
  'assessment_in_conflict',
  'assessment_closed_meanwhile',
  'decision_lacks_answers',
  'correction_open_as_owner',
  'correction_open_as_reviewer',
  'application_changed_meanwhile',
  'verification_link_invalid',
  'reset_link_invalid',
]);

/** How long, in milliseconds, the region of a new page is left empty: long enough for a browser to tell of it. */
const DELAY = 100;

/**
 * The confirmation of what the previous request did, if it left one. Screen readers only announce what changes in a
 * region they know of, and each page comes with a new one: it is there first, and says it a moment later.
 */
export function Notice() {
  const { t } = useLingui();
  const { notice, lost_fills } = usePage().flash;
  const message = typeof notice === 'string' ? notices[notice] : undefined;
  const [isReady, setReady] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setReady(true), DELAY);

    return () => clearTimeout(timer);
  }, []);

  return (
    <div role="status">
      {isReady && message && (
        <p
          className={`rounded-box border px-4 py-3 text-sm ${
            refusals.has(notice as string)
              ? 'border-warning-line bg-warning-soft text-warning-soft-fg'
              : 'border-success-line bg-success-soft text-success-soft-fg'
          }`}
        >
          {t(message)}
          {lost_fills === true && (
            <>
              {' '}
              <Trans comment="Follows the notice that an element of a form was moved, updated or removed, when a choice field that filled in another field no longer can">
                A choice no longer fills in a field that it filled in: import its options again to have it do so.
              </Trans>
            </>
          )}
        </p>
      )}
    </div>
  );
}
