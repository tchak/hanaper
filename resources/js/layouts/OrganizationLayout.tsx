import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { OrganizationBreadcrumbs } from '../components/Breadcrumbs';
import { Link } from '../components/Link';
import { AppLayout } from './AppLayout';

export interface Organization {
  id: string;
  name: string;
  description: string | null;
}

type Tab = 'repositories' | 'teams' | 'members';

interface Props {
  organization: Organization;
  /** The page being shown. */
  current: Tab;
  /** The browser tab's title, when the organisation's name alone doesn't tell its pages apart. */
  title?: string;
  children: ReactNode;
}

/** The pages of an organisation: its name, a link to edit it, and tabs to move between them. */
export function OrganizationLayout({ organization, current, title, children }: Props) {
  const { t } = useLingui();
  const { id, name, description } = organization;
  const currentPage = (tab: Tab) => (tab === current ? 'page' : undefined);

  return (
    <AppLayout title={title ?? name} breadcrumbs={<OrganizationBreadcrumbs organization={organization} />}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <h1 className="text-2xl font-heading">{name}</h1>
          {description && <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{description}</p>}
        </div>
        <Link href={`/organizations/${id}/edit`} variant="secondary">
          <Trans comment="Link on the page of an organisation, a team or a repository that opens the form to rename and describe it">
            Edit
          </Trans>
        </Link>
      </div>

      <nav
        aria-label={t({
          comment: "Accessible name of the tabs that lead to an organisation's repositories, teams and members",
          message: 'Organisation',
        })}
        className="flex gap-6 border-b border-line"
      >
        <Link href={`/organizations/${id}`} variant="tab" aria-current={currentPage('repositories')}>
          <Trans comment="Tab on an organisation's pages that leads to its repositories">Repositories</Trans>
        </Link>
        <Link href={`/organizations/${id}/teams`} variant="tab" aria-current={currentPage('teams')}>
          <Trans comment="Tab on an organisation's pages that leads to its teams">Teams</Trans>
        </Link>
        <Link href={`/organizations/${id}/members`} variant="tab" aria-current={currentPage('members')}>
          <Trans comment="Tab on an organisation's pages that leads to the people who belong to it">Members</Trans>
        </Link>
      </nav>

      {children}
    </AppLayout>
  );
}
