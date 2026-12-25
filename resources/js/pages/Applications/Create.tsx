import { Trans } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { Form } from '../../components/Form';
import { AppLayout } from '../../layouts/AppLayout';
import { toTheMinute, useDates } from '../../useDates';

interface Props {
  /** What identifies the repository in its start link. */
  path: string;
  /** False once the repository is closed. */
  accepts_applications: boolean;
  repository: {
    name: string;
    description: string | null;
    /** When the repository closes on its own, if it does. */
    closes_at: string | null;
    /** Whether the drafts started before the repository closed can still be submitted once it is. */
    accepts_drafts_once_closed: boolean;
  };
}

export default function Create({ path, accepts_applications, repository }: Props) {
  const { name, description } = repository;
  const moments = useDates(toTheMinute);
  const closesOn = repository.closes_at && moments.format(new Date(repository.closes_at));

  return (
    <AppLayout>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{name}</h1>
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
      </div>

      {accepts_applications ? (
        <Form action={`/start/${path}`} method="post" className="self-start">
          {({ processing }) => (
            <Button type="submit" isPending={processing}>
              <Trans comment="Button on a repository's start page that creates a new application to it, as for a job or a grant">
                Start a new application
              </Trans>
            </Button>
          )}
        </Form>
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
