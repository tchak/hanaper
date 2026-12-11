import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../../components/Button';
import { CardLink } from '../../../components/CardLink';
import { ConfirmDialog } from '../../../components/ConfirmDialog';
import { Link } from '../../../components/Link';
import { type RepositoryState, RepositoryStateBadge } from '../../../components/RepositoryStateBadge';
import { AppLayout } from '../../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
    /** When the repository was last published or reopened. */
    published_at: string | null;
    /** When the repository was last closed. */
    closed_at: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  /** Whether one of the repository's teams has a member, which it takes to publish a draft. */
  has_reviewers: boolean;
  can: {
    /** Publish a draft, or reopen a closed repository. */
    publish: boolean;
    close: boolean;
  };
}

const muted = 'text-sm text-fg-muted';

export default function Show({ repository, organization, has_reviewers, can }: Props) {
  const { t, i18n } = useLingui();
  const { id, name, state } = repository;
  const path = `/organizations/${organization.id}/repositories/${id}`;
  const organizationName = organization.name;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const publishedOn = repository.published_at && dates.format(new Date(repository.published_at));
  const closedOn = repository.closed_at && dates.format(new Date(repository.closed_at));
  const needsReviewers = state === 'draft' && !has_reviewers;

  return (
    <AppLayout title={name}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <Link href={`/organizations/${organization.id}`} className="self-start text-sm">
            {organizationName}
          </Link>
          <h1 className="text-2xl font-heading">{name}</h1>
          <p className={`${muted} flex items-center gap-2`}>
            <RepositoryStateBadge state={state} />
            {state === 'published' && publishedOn && (
              <Trans comment="Next to the state of a published repository; {publishedOn} is the day it was last published or reopened">
                since {publishedOn}
              </Trans>
            )}
            {state === 'closed' && closedOn && (
              <Trans comment="Next to the state of a closed repository; {closedOn} is the day it was last closed">
                since {closedOn}
              </Trans>
            )}
          </p>
          {repository.description && (
            <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
          )}
        </div>
        <div className="flex items-center gap-3">
          {needsReviewers && (
            <Button isDisabled>
              <Trans comment="Button on a draft repository's page that publishes it">Publish</Trans>
            </Button>
          )}
          {can.publish &&
            (state === 'closed' ? (
              <ConfirmDialog
                trigger={
                  <Button>
                    <Trans comment="Button on a closed repository's page that publishes it again">Reopen</Trans>
                  </Button>
                }
                title={t`Reopen this repository?`}
                confirmLabel={t({
                  comment: 'Button that confirms a closed repository should be published again',
                  message: 'Reopen repository',
                })}
                confirmVariant="primary"
                action={`${path}/publication`}
                method="post"
              >
                <Trans comment="{name} is the repository's name">{name} will be published again.</Trans>
              </ConfirmDialog>
            ) : (
              <ConfirmDialog
                trigger={
                  <Button>
                    <Trans comment="Button on a draft repository's page that publishes it">Publish</Trans>
                  </Button>
                }
                title={t`Publish this repository?`}
                confirmLabel={t({
                  comment: 'Button that confirms a draft repository should be published',
                  message: 'Publish repository',
                })}
                confirmVariant="primary"
                action={`${path}/publication`}
                method="post"
              >
                <Trans comment="{name} is the repository's name">
                  Once published, {name} can't go back to being a draft, and has to be closed before it can be deleted.
                </Trans>
              </ConfirmDialog>
            ))}
          {can.close && (
            <ConfirmDialog
              trigger={
                <Button variant="secondary">
                  <Trans comment="Button on a published repository's page that closes it; a verb">Close</Trans>
                </Button>
              }
              title={t`Close this repository?`}
              confirmLabel={t({
                comment: 'Button that confirms a published repository should be closed',
                message: 'Close repository',
              })}
              confirmVariant="primary"
              action={`${path}/closure`}
              method="post"
            >
              <Trans comment="{name} is the repository's name">{name} will be closed. You can reopen it later.</Trans>
            </ConfirmDialog>
          )}
        </div>
      </div>

      {needsReviewers && (
        <p className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          <Trans>
            This repository can't be published yet: it needs a team with at least one member to review its applications.
          </Trans>
        </p>
      )}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <CardLink
          href={`${path}/edit`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the form that renames, describes or deletes the repository">
              Edit
            </Trans>
          }
        >
          <Trans>Rename the repository, change its description or delete it.</Trans>
        </CardLink>
        <CardLink
          href={`/repositories/${id}/schema`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the page where the form applicants fill in is built">
              Form
            </Trans>
          }
        >
          <Trans>Build the form applicants fill in.</Trans>
        </CardLink>
        <CardLink
          href={`/repositories/${id}/teams`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the teams assigned to the repository">
              Teams
            </Trans>
          }
        >
          <Trans>Choose the teams whose members review the applications.</Trans>
        </CardLink>
        <CardLink
          href={`/repositories/${id}/paths`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the paths that end the links applicants start from">
              Paths
            </Trans>
          }
        >
          <Trans>Choose the links applicants start their applications from.</Trans>
        </CardLink>
      </div>
    </AppLayout>
  );
}
