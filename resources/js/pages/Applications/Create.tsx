import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';
import { toTheMinute, useDates } from '../../useDates';

interface Props {
  title: string;
  /** False once the repository is closed. */
  accepts_applications: boolean;
  /** Whether the start link has answers to fill in the form with. */
  is_filled_in: boolean;
  /** Null for a draft, which has none. */
  statistics_url: string | null;
  repository: {
    name: string;
    description: string | null;
    /** When the repository closes on its own, if it does. */
    closes_at: string | null;
    /** Whether the drafts started before the repository closed can still be submitted once it is. */
    accepts_drafts_once_closed: boolean;
  };
}

export default function Create({ title, accepts_applications, is_filled_in, statistics_url, repository }: Props) {
  const { description } = repository;
  // The application starts from the link as it is, with the answers it has.
  const { url, props } = usePage<SharedProps>();
  const moments = useDates(toTheMinute);
  const closesOn = repository.closes_at && moments.format(new Date(repository.closes_at));

  return (
    <AppLayout>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        {description && <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{description}</p>}
        {accepts_applications && closesOn && (
          <p className="text-sm text-fg-muted">
            {repository.accepts_drafts_once_closed ? (
              <Trans comment="On a repository's start page; {closesOn} is a day and a time, with its time zone">
                Applications have to be started before {closesOn}.
              </Trans>
            ) : (
              <Trans comment="On a repository's start page; {closesOn} is a day and a time, with its time zone">
                Applications have to be submitted before {closesOn}.
              </Trans>
            )}
          </p>
        )}
        {statistics_url && (
          <Link href={statistics_url} className="self-start text-sm">
            <Trans comment="Link on a repository's start page to its statistics: how long a decision takes, and how applications end">
              See how long a decision takes, and how applications end
            </Trans>
          </Link>
        )}
      </div>

      {accepts_applications ? (
        <>
          {is_filled_in && (
            <p className="text-sm text-fg-muted">
              <Trans comment="On a repository's start page, when the link that leads to it has answers to some of the fields">
                The link you followed fills in part of the form. You can change these answers before you submit your
                application.
              </Trans>
            </p>
          )}
          {props.auth.user ? (
            <Form action={url} method="post" className="self-start">
              {({ processing }) => (
                <Button type="submit" isPending={processing}>
                  <Trans comment="Button on a repository's start page that creates a new application to it, as for a job or a grant">
                    Start a new application
                  </Trans>
                </Button>
              )}
            </Form>
          ) : (
            <div className="flex flex-col items-start gap-3">
              <Link href="/signin" variant="primary">
                <Trans comment="Link on a repository's start page, shown to visitors who are not signed in, leading to the sign-in page and back">
                  Sign in to start an application
                </Trans>
              </Link>
              <p className={muted}>
                <Trans comment="On a repository's start page, under the link to sign in; the link leads to the sign-up page and back">
                  No account yet? <Link href="/signup">Create one</Link>, then start your application.
                </Trans>
              </p>
            </div>
          )}
        </>
      ) : (
        <Card>
          <p className="text-sm text-fg-muted">
            <Trans>This repository is closed and no longer accepts applications.</Trans>
          </p>
        </Card>
      )}
    </AppLayout>
  );
}
