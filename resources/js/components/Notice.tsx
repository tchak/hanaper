import { usePage } from '@inertiajs/react';
import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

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
  repository_reopened: msg`The repository has been reopened.`,
  repository_closed: msg`The repository has been closed.`,
  repository_deleted: msg`The repository has been deleted.`,
  application_started: msg`Your application has been started.`,
  application_submitted: msg`Your application has been submitted.`,
  team_assigned: msg`The team has been assigned to the repository.`,
  team_unassigned: msg`The team is no longer assigned to the repository.`,
  path_added: msg`The path has been added to the repository.`,
  path_promoted: msg`The repository has a new canonical path.`,
  path_released: msg`The path has been released.`,
  member_added: msg`The member has been added and told by email.`,
  member_invited: msg`An invitation has been sent. They will join once they confirm their email address.`,
  member_removed: msg`The member has been removed.`,
  organization_left: msg`You have left the organisation.`,
  invitation_cancelled: msg`The invitation has been cancelled.`,
  password_changed: msg`Your password has been changed. We've confirmed it by email and signed you out of your other sessions.`,
  session_ended: msg`That session has been signed out.`,
  other_sessions_ended: msg`Your other sessions have been signed out.`,
  email_added: msg`The address has been added. We've sent it a link for you to confirm it.`,
  email_removed: msg`The address has been removed.`,
  primary_email_changed: msg`Your primary email address has been changed. We've told the previous one by email.`,
  passkey_added: msg`The passkey has been added. We've confirmed it by email.`,
  passkey_removed: msg`The passkey has been removed. It no longer signs in to your account.`,
  reset_link_sent: msg`If an account signs in with that address, we've sent it a link to choose a new password.`,
  reset_link_invalid: msg`That reset link is invalid or has expired. Ask for a new one below.`,
  password_reset: msg`Your password has been reset. We've confirmed it by email and signed you out everywhere else.`,
};

/** The confirmation of what the previous request did, if it left one. */
export function Notice() {
  const { t } = useLingui();
  const { notice } = usePage().flash;
  const message = typeof notice === 'string' ? notices[notice] : undefined;

  return (
    <div role="status">
      {message && (
        <p className="rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-900 dark:border-emerald-900 dark:bg-emerald-950 dark:text-emerald-100">
          {t(message)}
        </p>
      )}
    </div>
  );
}
