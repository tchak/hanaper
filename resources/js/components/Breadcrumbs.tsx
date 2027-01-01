import { Trans, useLingui } from '@lingui/react/macro';
import { ChevronRight } from 'lucide-react';
import { type ReactNode, useRef, useState } from 'react';
import { Breadcrumb as AriaBreadcrumb, Breadcrumbs as AriaBreadcrumbs } from 'react-aria-components';

import { Link } from './Link';
import { Tooltip } from './Tooltip';

/** The trail from one of the main lists to the page being shown, which is its last crumb. */
export function Breadcrumbs({ children }: { children: ReactNode }) {
  const { t } = useLingui();

  return (
    <nav
      className="-mb-3"
      aria-label={t({
        comment: 'Accessible name of the trail of links, above the title of a page, from the main lists to that page',
        message: 'Breadcrumbs',
      })}
    >
      <AriaBreadcrumbs className="flex flex-wrap items-center gap-x-1 gap-y-1 text-sm">{children}</AriaBreadcrumbs>
    </nav>
  );
}

interface BreadcrumbProps {
  /** Left out of the page being shown, which is the last crumb. */
  href?: string;
  /**
   * Whether the crumb is a name someone gave, as long as they made it: cut to fit, and shown whole in a tooltip
   * once cut. The page being shown has its name whole in its title, right below.
   */
  isName?: boolean;
  children: ReactNode;
}

const crumb =
  'rounded-sm text-fg-muted outline-offset-2 outline-focus data-current:font-medium data-current:text-fg data-focus-visible:outline-2 data-hovered:text-fg data-hovered:underline underline-offset-4';

export function Breadcrumb({ href, isName = false, children }: BreadcrumbProps) {
  return (
    <AriaBreadcrumb className="flex min-w-0 items-center gap-1">
      {({ isCurrent }) => (
        <>
          {isName ? (
            <Name href={href} isCurrent={isCurrent}>
              {children}
            </Name>
          ) : (
            <Link href={href} variant="plain" className={crumb}>
              {children}
            </Link>
          )}
          {!isCurrent && <ChevronRight aria-hidden className="size-3.5 shrink-0 text-fg-subtle" />}
        </>
      )}
    </AriaBreadcrumb>
  );
}

interface NameProps {
  href?: string;
  isCurrent: boolean;
  children: ReactNode;
}

/** A name cut to fit, whose tooltip shows it whole only when it was cut. */
function Name({ href, isCurrent, children }: NameProps) {
  const text = useRef<HTMLSpanElement>(null);
  const [isOpen, setOpen] = useState(false);
  const isCut = () => !!text.current && text.current.scrollWidth > text.current.clientWidth;

  const link = (
    <Link href={href} variant="plain" className={`${crumb} min-w-0`}>
      <span ref={text} className="block max-w-[24ch] truncate lg:max-w-[32ch]">
        {children}
      </span>
    </Link>
  );

  if (isCurrent) return link;

  return (
    <Tooltip content={children} isOpen={isOpen} onOpenChange={(open) => setOpen(open && isCut())}>
      {link}
    </Tooltip>
  );
}

/** The first crumb of the trails that lead to what the user manages. */
export function OrganizationsBreadcrumb() {
  return (
    <Breadcrumb href="/organizations">
      <Trans comment="Breadcrumb leading to the list of the organisations the user belongs to">Organisations</Trans>
    </Breadcrumb>
  );
}

/** The first crumb of the trails that lead to what the administrators of the platform do. */
export function AccountsBreadcrumb() {
  return (
    <Breadcrumb href="/admin/users">
      <Trans comment="Breadcrumb leading to the list of all the accounts of the platform, which its administrators see">
        Accounts
      </Trans>
    </Breadcrumb>
  );
}

/** The first crumb of the trails of the user's own account. */
export function ProfileBreadcrumb() {
  return (
    <Breadcrumb href="/profile">
      <Trans comment="Breadcrumb leading to the user's profile">Profile</Trans>
    </Breadcrumb>
  );
}

/** The first crumb of the trails that lead to what the user reviews. */
export function RepositoriesBreadcrumb() {
  return (
    <Breadcrumb href="/repositories">
      <Trans comment="Breadcrumb leading to the list of the repositories assigned to the user's teams">
        Repositories
      </Trans>
    </Breadcrumb>
  );
}

interface Named {
  id: string;
  name: string;
}

/** The trail of an organisation's pages, from the list of organisations. `children` are the crumbs below it. */
export function OrganizationBreadcrumbs({ organization, children }: { organization: Named; children?: ReactNode }) {
  return (
    <Breadcrumbs>
      <OrganizationsBreadcrumb />
      <Breadcrumb href={children ? `/organizations/${organization.id}` : undefined} isName>
        {organization.name}
      </Breadcrumb>
      {children}
    </Breadcrumbs>
  );
}

interface RepositoryBreadcrumbsProps {
  organization: Named;
  repository: Named;
  children?: ReactNode;
}

/** The trail of the pages where a repository is managed. `children` are the crumbs below it. */
export function RepositoryBreadcrumbs({ organization, repository, children }: RepositoryBreadcrumbsProps) {
  return (
    <OrganizationBreadcrumbs organization={organization}>
      <Breadcrumb href={children ? `/repositories/${repository.id}` : undefined} isName>
        {repository.name}
      </Breadcrumb>
      {children}
    </OrganizationBreadcrumbs>
  );
}

interface TeamBreadcrumbsProps {
  organization: Named;
  /** Left out of the page where a team is added. */
  team?: Named;
  children?: ReactNode;
}

/** The trail of the pages where an organisation's members manage a team. `children` are the crumbs below it. */
export function TeamBreadcrumbs({ organization, team, children }: TeamBreadcrumbsProps) {
  return (
    <OrganizationBreadcrumbs organization={organization}>
      <Breadcrumb href={`/organizations/${organization.id}/teams`}>
        <Trans comment="Breadcrumb leading to the list of an organisation's teams">Teams</Trans>
      </Breadcrumb>
      {team && (
        <Breadcrumb href={children ? `/teams/${team.id}` : undefined} isName>
          {team.name}
        </Breadcrumb>
      )}
      {children}
    </OrganizationBreadcrumbs>
  );
}
