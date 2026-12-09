import { Trans, useLingui } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { AppLayout } from '../../layouts/AppLayout';

interface Organization {
  id: string;
  name: string;
  description: string | null;
}

interface Props {
  organizations: Organization[];
}

export default function Index({ organizations }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the page listing the organisations the user belongs to',
    message: 'Organisations',
  });

  return (
    <AppLayout title={title}>
      <div className="flex items-center justify-between gap-4">
        <h1 className="text-2xl font-semibold">{title}</h1>
        <Link href="/organizations/create" variant="primary">
          <Trans context="button" comment="Link above the organisations list that opens the new organisation form">
            Add organisation
          </Trans>
        </Link>
      </div>

      {organizations.length === 0 ? (
        <p className="rounded-lg border border-dashed border-zinc-300 p-8 text-center text-sm text-zinc-600 dark:border-zinc-700 dark:text-zinc-400">
          <Trans>You are not a member of any organisation yet.</Trans>
        </p>
      ) : (
        <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900">
          {organizations.map((organization) => (
            <li key={organization.id} className="flex flex-col gap-1 p-4">
              <Link href={`/organizations/${organization.id}`} className="self-start">
                {organization.name}
              </Link>
              {organization.description && (
                <p className="text-sm whitespace-pre-line text-zinc-600 dark:text-zinc-400">
                  {organization.description}
                </p>
              )}
            </li>
          ))}
        </ul>
      )}
    </AppLayout>
  );
}
