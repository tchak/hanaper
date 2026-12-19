import { Trans, useLingui } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { EmptyList } from '../../components/List';
import { type ReceivedInvitation, ReceivedInvitations } from '../../components/ReceivedInvitations';
import { AppLayout } from '../../layouts/AppLayout';

interface Organization {
  id: string;
  name: string;
  description: string | null;
}

interface Invitation extends Omit<ReceivedInvitation, 'name' | 'organization' | 'url'> {
  organization: { id: string; name: string };
}

interface Props {
  organizations: Organization[];
  /** The invitations to join an organisation waiting for the user to answer them. */
  invitations: Invitation[];
}

export default function Index({ organizations, invitations }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the page listing the organisations the user belongs to',
    message: 'Organisations',
  });

  return (
    <AppLayout title={title}>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <Link href="/organizations/create" variant="primary">
          <Trans context="button" comment="Link above the organisations list that opens the new organisation form">
            Add organisation
          </Trans>
        </Link>
      </div>

      <ReceivedInvitations
        invitations={invitations.map(({ organization, ...invitation }) => ({
          ...invitation,
          name: organization.name,
          url: `/organizations/${organization.id}/invitations/${invitation.id}`,
        }))}
      />

      {organizations.length === 0 ? (
        <EmptyList>
          <Trans>You are not a member of any organisation yet.</Trans>
        </EmptyList>
      ) : (
        <ul className="divide-y divide-line rounded-box border border-line bg-surface">
          {organizations.map((organization) => (
            <li key={organization.id} className="flex flex-col gap-1 p-4">
              <Link href={`/organizations/${organization.id}`} className="self-start">
                {organization.name}
              </Link>
              {organization.description && (
                <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{organization.description}</p>
              )}
            </li>
          ))}
        </ul>
      )}
    </AppLayout>
  );
}
