import { Trans } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import { Section } from '../../components/Section';
import { ShortId } from '../../components/ShortId';
import { type Organization, OrganizationLayout } from '../../layouts/OrganizationLayout';

interface Repository {
  id: string;
  /** What people name it by. */
  short_id: string;
  name: string;
  description: string | null;
  state: RepositoryState;
}

interface Props {
  organization: Organization;
  repositories: Repository[];
}

export default function Show({ organization, repositories }: Props) {
  return (
    <OrganizationLayout organization={organization} current="repositories">
      <Section
        title={<Trans comment="Heading above the list of an organisation's repositories">Repositories</Trans>}
        action={
          <Link href={`/organizations/${organization.id}/repositories/create`} variant="secondary">
            <Trans
              context="button"
              comment="Link above an organisation's repositories that opens the new repository form"
            >
              Add repository
            </Trans>
          </Link>
        }
      >
        {repositories.length === 0 ? (
          <EmptyList>
            <Trans>This organisation has no repositories yet.</Trans>
          </EmptyList>
        ) : (
          <List>
            {repositories.map((repository) => (
              <li key={repository.id} className="flex flex-col gap-1 px-4 py-3">
                <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                  <Link href={`/repositories/${repository.id}`}>{repository.name}</Link>
                  <ShortId id={repository.short_id} />
                  <RepositoryStateBadge state={repository.state} />
                </span>
                {repository.description && (
                  <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{repository.description}</p>
                )}
              </li>
            ))}
          </List>
        )}
      </Section>
    </OrganizationLayout>
  );
}
