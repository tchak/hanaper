import { Trans } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  /** What identifies the repository in its start link. */
  path: string;
  /** False once the repository is closed. */
  accepts_applications: boolean;
  repository: {
    name: string;
    description: string | null;
  };
}

export default function Create({ path, accepts_applications, repository }: Props) {
  const { name, description } = repository;

  return (
    <AppLayout title={name}>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold">{name}</h1>
        {description && (
          <p className="text-sm max-w-prose whitespace-pre-line text-zinc-600 dark:text-zinc-400">{description}</p>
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
        <p className="rounded-lg border border-zinc-200 bg-white p-6 text-sm text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
          <Trans>This repository is closed and no longer accepts applications.</Trans>
        </p>
      )}
    </AppLayout>
  );
}
