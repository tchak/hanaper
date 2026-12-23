import { Plural, Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, ProfileBreadcrumb } from '../../../components/Breadcrumbs';
import { Button } from '../../../components/Button';
import { ConfirmDialog } from '../../../components/ConfirmDialog';
import { Link } from '../../../components/Link';
import { EmptyList, List, ListItem } from '../../../components/List';
import { type GrantedScope, type Kind, type Summary, summary } from '../../../components/profile/tokenScopes';
import { muted } from '../../../components/styles';
import { AppLayout } from '../../../layouts/AppLayout';
import { useDates } from '../../../useDates';

interface Token extends Record<Kind, GrantedScope> {
  id: string;
  /** What the user called it when they created it. */
  name: string;
  created_at: string;
  expires_at: string | null;
  last_used_at: string | null;
}

interface Props {
  /** The user's tokens, the latest first. */
  tokens: Token[];
}

export default function Index({ tokens }: Props) {
  const { t } = useLingui();
  const days = useDates({ dateStyle: 'long' });
  const title = t({
    context: 'page title',
    comment: 'Title of the page that lists the access tokens of the user',
    message: 'Access tokens',
  });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <Breadcrumbs>
          <ProfileBreadcrumb />
          <Breadcrumb>{title}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-heading">{title}</h1>
        <Link href="/profile/tokens/create" variant="primary">
          <Trans comment="Link to the form that creates an access token">New token</Trans>
        </Link>
      </div>

      <p className={`${muted} max-w-prose`}>
        <Trans>
          An access token lets a script or another application use your account through the API, with no more access
          than you give it. Anyone who has it can use it, so keep it secret, and revoke it once it is no longer needed.
        </Trans>
      </p>

      {tokens.length === 0 ? (
        <EmptyList>
          <Trans>You have no access tokens.</Trans>
        </EmptyList>
      ) : (
        <List>
          {tokens.map((token) => {
            const { name } = token;
            const createdOn = days.format(new Date(token.created_at));
            const lastUsedOn = token.last_used_at && days.format(new Date(token.last_used_at));
            const expiresOn = token.expires_at && days.format(new Date(token.expires_at));
            const hasExpired = token.expires_at !== null && new Date(token.expires_at) <= new Date();

            return (
              <ListItem key={token.id}>
                <span className="flex min-w-0 flex-col gap-1 text-sm">
                  <span className="font-medium break-all">{name}</span>
                  {summary(token).map((part) => (
                    <Granted key={part.kind} {...part} />
                  ))}
                  <span className={muted}>
                    {lastUsedOn ? (
                      <Trans comment="{createdOn} and {lastUsedOn} are dates, as in '11 December 2026'">
                        Created on {createdOn} · Last used on {lastUsedOn}
                      </Trans>
                    ) : (
                      <Trans comment="{createdOn} is a date, as in '11 December 2026'">
                        Created on {createdOn} · Never used
                      </Trans>
                    )}
                    {expiresOn &&
                      (hasExpired ? (
                        <Trans comment="After when a token was created and used; {expiresOn} is a date">
                          {' '}
                          · Expired on {expiresOn}
                        </Trans>
                      ) : (
                        <Trans comment="After when a token was created and used; {expiresOn} is a date">
                          {' '}
                          · Expires on {expiresOn}
                        </Trans>
                      ))}
                  </span>
                </span>

                <ConfirmDialog
                  trigger={
                    <Button
                      variant="secondary"
                      aria-label={t({
                        comment: 'Accessible name of the button that revokes an access token; {name} is its name',
                        message: `Revoke the token ${name}`,
                      })}
                    >
                      <Trans comment="Button next to an access token; revokes it, so it no longer works">Revoke</Trans>
                    </Button>
                  }
                  title={t`Revoke this token?`}
                  confirmLabel={t({
                    comment: 'Button that confirms an access token should be revoked',
                    message: 'Revoke token',
                  })}
                  action={`/profile/tokens/${token.id}`}
                  method="delete"
                  options={{ preserveScroll: true }}
                >
                  <p className="text-sm">
                    <Trans>Whatever uses the token {name} will be refused from now on. This can't be undone.</Trans>
                  </p>
                </ConfirmDialog>
              </ListItem>
            );
          })}
        </List>
      )}
    </AppLayout>
  );
}

/** What a token gives of one kind. */
function Granted({ kind, permission, reached }: Summary) {
  return (
    <span className="text-fg-muted">
      {permission === 'write' ? (
        <Trans comment="What an access token may do with some organisations, teams or applications">
          Read and write
        </Trans>
      ) : (
        <Trans comment="What an access token may do with some organisations, teams or applications">Read</Trans>
      )}
      {' · '}
      <Reached kind={kind} reached={reached} />
    </span>
  );
}

/** Which of a kind a token reaches: all of them, or those it names, resources or repositories. */
function Reached({ kind, reached }: Pick<Summary, 'kind' | 'reached'>) {
  if (reached.of === 'all') {
    if (kind === 'organizations') return <Trans>All organisations</Trans>;
    if (kind === 'teams') return <Trans>All teams</Trans>;
    return <Trans>All applications</Trans>;
  }

  if (reached.of === 'repositories') return <RepositoriesReached kind={kind} {...reached} />;

  const names = reached.names.join(', ');

  // What it picked went as the user left it, or was deleted.
  if (reached.names.length === 0) {
    if (kind === 'organizations') {
      return (
        <Trans comment="Said of an access token that reached the organisations picked for it, once the user belongs to none of them any more">
          Organisations: none left of those it picked
        </Trans>
      );
    }
    if (kind === 'teams') {
      return (
        <Trans comment="Said of an access token that reached the teams picked for it, once the user belongs to none of them any more">
          Teams: none left of those it picked
        </Trans>
      );
    }
    return (
      <Trans comment="Said of an access token that reached the applications picked for it, once the user owns none of them any more">
        Applications: none left of those it picked
      </Trans>
    );
  }

  if (reached.more === 0) {
    if (kind === 'organizations') {
      return <Trans comment="The organisations an access token reaches, by name">Organisations: {names}</Trans>;
    }
    if (kind === 'teams') return <Trans comment="The teams an access token reaches, by name">Teams: {names}</Trans>;
    return <Trans comment="The applications an access token reaches, by name">Applications: {names}</Trans>;
  }

  if (kind === 'organizations') {
    return (
      <Plural
        value={reached.more}
        one={`${names} and # other organisation`}
        other={`${names} and # other organisations`}
        comment="The organisations an access token reaches: the first few by name, then how many others"
      />
    );
  }

  if (kind === 'teams') {
    return (
      <Plural
        value={reached.more}
        one={`${names} and # other team`}
        other={`${names} and # other teams`}
        comment="The teams an access token reaches: the first few by name, then how many others"
      />
    );
  }

  return (
    <Plural
      value={reached.more}
      one={`${names} and # other application`}
      other={`${names} and # other applications`}
      comment="The applications an access token reaches: the first few by name, then how many others"
    />
  );
}

/** The repositories a token reaches of a kind: those it manages, reviews or applies to. */
function RepositoriesReached({ kind, names: picked, more }: { kind: Summary['kind']; names: string[]; more: number }) {
  const names = picked.join(', ');

  if (picked.length === 0) {
    if (kind === 'organizations') {
      return (
        <Trans comment="Said of an access token that managed the repositories picked for it, once the user manages none of them any more">
          Repositories it manages: none left of those it picked
        </Trans>
      );
    }
    if (kind === 'teams') {
      return (
        <Trans comment="Said of an access token that reviewed the repositories picked for it, once the user reviews none of them any more">
          Repositories it reviews: none left of those it picked
        </Trans>
      );
    }
    return (
      <Trans comment="Said of an access token that applied to the repositories picked for it, once the user has no application on any of them any more">
        Repositories it applies to: none left of those it picked
      </Trans>
    );
  }

  if (more === 0) {
    if (kind === 'organizations') {
      return (
        <Trans comment="The repositories an access token manages, by name">Repositories it manages: {names}</Trans>
      );
    }
    if (kind === 'teams') {
      return (
        <Trans comment="The repositories an access token reviews, by name">Repositories it reviews: {names}</Trans>
      );
    }
    return (
      <Trans comment="The repositories an access token applies to with the user's applications, by name">
        Repositories it applies to: {names}
      </Trans>
    );
  }

  if (kind === 'organizations') {
    return (
      <Plural
        value={more}
        one={`Repositories it manages: ${names} and # other`}
        other={`Repositories it manages: ${names} and # others`}
        comment="The repositories an access token manages: the first few by name, then how many others"
      />
    );
  }

  if (kind === 'teams') {
    return (
      <Plural
        value={more}
        one={`Repositories it reviews: ${names} and # other`}
        other={`Repositories it reviews: ${names} and # others`}
        comment="The repositories an access token reviews: the first few by name, then how many others"
      />
    );
  }

  return (
    <Plural
      value={more}
      one={`Repositories it applies to: ${names} and # other`}
      other={`Repositories it applies to: ${names} and # others`}
      comment="The repositories an access token applies to with the user's applications: the first few by name, then how many others"
    />
  );
}
