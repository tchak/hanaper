import { Trans, useLingui } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { AppLayout } from '../../layouts/AppLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  organization: string;
}

interface Props {
  teams: Team[];
}

export default function Index({ teams }: Props) {
  const { t } = useLingui();
  const title = t({ comment: 'Title of the page listing the teams the user belongs to', message: 'Teams' });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      {teams.length === 0 ? (
        <EmptyList>
          <Trans>You are not a member of any team yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {teams.map((team) => (
            <li key={team.id} className="flex flex-col gap-1 p-4">
              <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                <Link href={`/teams/${team.id}`}>{team.name}</Link>
                <span className="text-sm text-zinc-600 dark:text-zinc-400">{team.organization}</span>
              </span>
              {team.description && (
                <p className="text-sm max-w-prose whitespace-pre-line text-zinc-600 dark:text-zinc-400">
                  {team.description}
                </p>
              )}
            </li>
          ))}
        </List>
      )}
    </AppLayout>
  );
}
