import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

interface Props {
  error: {
    status: number;
    message: string;
  };
}

/**
 * What the framework says of an error, which it only says in English: the reason of its status, whatever the
 * application said of it, but for a 403, which comes with what was said.
 */
const reasons: Record<string, MessageDescriptor> = {
  'Bad Request': msg({ comment: 'Error page', message: 'This request could not be understood.' }),
  Unauthorized: msg({ comment: 'Error page', message: 'Sign in to see this page.' }),
  Forbidden: msg({ comment: 'Error page', message: "You don't have access to this page." }),
  // A request that is sent from another site, or that doesn't tell where it is sent from.
  'Origin mismatch.': msg({
    comment: 'Error page',
    message: "This request doesn't seem to come from this site. Reload the page and try again.",
  }),
  'Not Found': msg({ comment: 'Error page', message: "This page doesn't exist." }),
  'Method Not Allowed': msg({ comment: 'Error page', message: "This can't be done here." }),
  Conflict: msg({
    comment:
      'Error page, when what the user asked for came too late: somebody else, or the user in another tab, had changed what it was about',
    message: 'This was changed meanwhile. Go back and try again.',
  }),
  Gone: msg({ comment: 'Error page', message: 'This page is no longer available.' }),
  'Content Too Large': msg({ comment: 'Error page', message: 'What you sent is too large.' }),
  'Unprocessable Content': msg({ comment: 'Error page', message: 'What you sent could not be accepted.' }),
  'Too Many Requests': msg({ comment: 'Error page', message: 'Too many requests. Wait a minute and try again.' }),
  'Server Error': msg({ comment: 'Error page', message: 'Something went wrong on our side. Try again later.' }),
  'Service Unavailable': msg({ comment: 'Error page', message: 'The service is unavailable. Try again later.' }),
};

export default function Error({ error }: Props) {
  const { i18n } = useLingui();
  const reason = reasons[error.message];
  const message = reason ? i18n._(reason) : error.message;

  return (
    <>
      <div className="flex min-h-screen items-center justify-center bg-canvas px-6 text-fg">
        {/* Focused once the page is gone to: see `focusPages`. */}
        <main tabIndex={-1} aria-label={message} className="flex items-center gap-4 text-fg-muted outline-none">
          <span className="border-r border-line pr-4 text-lg font-medium text-fg">{error.status}</span>
          <p className="text-sm">{message}</p>
        </main>
      </div>
    </>
  );
}
