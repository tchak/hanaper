import { router } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { AccountBadges } from '../../../components/admin/AccountBadges';
import { Badge } from '../../../components/Badge';
import { Button } from '../../../components/Button';
import { Link } from '../../../components/Link';
import { EmptyList, List } from '../../../components/List';
import { type Paginated, Pagination } from '../../../components/Pagination';
import { SearchField } from '../../../components/SearchField';
import { muted } from '../../../components/styles';
import { AppLayout } from '../../../layouts/AppLayout';
import { useDates } from '../../../useDates';

type Only = 'administrators' | 'locked' | 'requesting';

interface Account {
  id: string;
  /** Their primary address. */
  email: string;
  created_at: string;
  is_confirmed: boolean;
  has_two_factor: boolean;
  is_administrator: boolean;
  is_locked: boolean;
  is_requesting: boolean;
  /** How many organisations they belong to. */
  organizations: number;
}

interface Props {
  title: string;
  /** Every account the filters leave, the latest first, a page at a time. */
  users: Paginated<Account>;
  filters: { search?: string | null; only?: Only | null };
  /** How many requests to create organisations wait for an answer, on the whole platform. */
  requesting: number;
}

const path = '/admin/users';

export default function Index({ title, users, filters, requesting }: Props) {
  const { t } = useLingui();
  const dates = useDates({ dateStyle: 'long' });
  const only = filters.only ?? null;
  // What the list was searched for, and what is being typed to search it again.
  const searched = filters.search ?? '';
  const [search, setSearch] = useState(searched);

  /** The list narrowed to those accounts, among those the search leaves. */
  function listOf(to: Only | null, matching: string) {
    const query = new URLSearchParams({ ...(matching && { search: matching }), ...(to && { only: to }) });

    return query.toString() ? `${path}?${query}` : path;
  }

  const currentPage = (tab: Only | null) => (tab === only ? 'page' : undefined);
  const runSearch = () => router.get(listOf(only, search.trim()));

  return (
    <AppLayout>
      <h1 className="text-2xl font-heading">{title}</h1>

      <div className="flex flex-wrap items-end gap-3">
        <div className="w-full max-w-sm">
          <SearchField
            label={t({
              comment:
                'Label of the field, above the list of all the accounts of the platform, that searches them by part of an email address',
              message: 'Email address',
            })}
            value={search}
            onChange={setSearch}
            onSubmit={runSearch}
          />
        </div>
        <Button variant="secondary" onPress={runSearch}>
          <Trans comment="Button that searches the accounts of the platform for the email address typed next to it">
            Search
          </Trans>
        </Button>
      </div>

      <nav
        aria-label={t({
          comment:
            'Accessible name of the tabs that narrow the list of accounts to the administrators or the locked ones',
          message: 'Accounts',
        })}
        className="flex gap-6 border-b border-line"
      >
        <Link href={listOf(null, searched)} variant="tab" aria-current={currentPage(null)}>
          <Trans comment="Tab above the list of accounts that shows every account">All</Trans>
        </Link>
        <Link href={listOf('administrators', searched)} variant="tab" aria-current={currentPage('administrators')}>
          <Trans comment="Tab above the list of accounts that shows only those of the administrators of the platform">
            Administrators
          </Trans>
        </Link>
        <Link href={listOf('locked', searched)} variant="tab" aria-current={currentPage('locked')}>
          <Trans context="tab" comment="Tab above the list of accounts that shows only those an administrator locked">
            Locked
          </Trans>
        </Link>
        <Link href={listOf('requesting', searched)} variant="tab" aria-current={currentPage('requesting')}>
          <Trans comment="Tab above the list of accounts that shows only those whose user asked to create organisations and waits for an answer; {requesting} is how many there are on the platform">
            Requests ({requesting})
          </Trans>
        </Link>
      </nav>

      {users.total === 0 ? (
        <EmptyList>
          <Trans>No account matches.</Trans>
        </EmptyList>
      ) : (
        <List>
          {users.data.map((user) => {
            const createdOn = dates.format(new Date(user.created_at));

            return (
              <li key={user.id} className="flex flex-col gap-1 p-4">
                <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                  <Link href={`${path}/${user.id}`}>{user.email}</Link>
                  <AccountBadges
                    isAdministrator={user.is_administrator}
                    isLocked={user.is_locked}
                    isRequesting={user.is_requesting}
                  />
                  {!user.is_confirmed && (
                    <Badge tone="warning">
                      <Trans comment="Badge next to an account, in the administration of the platform: its user has yet to confirm their email address">
                        Unconfirmed address
                      </Trans>
                    </Badge>
                  )}
                </span>
                <p className={muted}>
                  <Trans comment="Under an account in the list of all accounts; {createdOn} is the day it was created">
                    Created on {createdOn}
                  </Trans>
                  {' · '}
                  <Plural
                    value={user.organizations}
                    _0="No organisation"
                    one="# organisation"
                    other="# organisations"
                    comment="Under an account in the list of all accounts: how many organisations its user belongs to"
                  />
                  {!user.has_two_factor && (
                    <>
                      {' · '}
                      <Trans comment="Under an account in the list of all accounts, when its user signs in with a password alone">
                        No two-factor authentication
                      </Trans>
                    </>
                  )}
                </p>
              </li>
            );
          })}
        </List>
      )}

      <Pagination page={users} />
    </AppLayout>
  );
}
