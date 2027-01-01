import { Trans, useLingui } from '@lingui/react/macro';

import { RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { CardLink } from '../../components/CardLink';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Link } from '../../components/Link';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import { ShortId } from '../../components/ShortId';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { toTheMinute, useDates } from '../../useDates';

interface Props {
  title: string;
  repository: {
    id: string;
    /** What people name it by. */
    short_id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
    /** When the repository was last published or reopened. */
    published_at: string | null;
    /** When the repository was last closed. */
    closed_at: string | null;
    /** When the repository closes on its own, if it does. */
    closes_at: string | null;
    /** Whether the drafts started before the repository closed can still be submitted once it is. */
    accepts_drafts_once_closed: boolean;
  };
  organization: {
    id: string;
    name: string;
  };
  /** Whether the repository's default team has a member, which it takes to publish a draft. */
  has_reviewers: boolean;
  /** Whether publishing would change the form applicants fill in: a draft has an empty one until it is published. */
  has_changes: boolean;
  can: {
    close: boolean;
  };
}

export default function Show({ title, repository, organization, has_reviewers, has_changes, can }: Props) {
  const { t } = useLingui();
  const { id, name, state } = repository;
  const path = `/repositories/${id}`;
  const dates = useDates({ dateStyle: 'long' });
  const publishedOn = repository.published_at && dates.format(new Date(repository.published_at));
  const closedOn = repository.closed_at && dates.format(new Date(repository.closed_at));
  const moments = useDates(toTheMinute);
  const closesOn = repository.closes_at && moments.format(new Date(repository.closes_at));
  const needsReviewers = state === 'draft' && !has_reviewers;
  const needsForm = state === 'draft' && !has_changes;

  return (
    <AppLayout breadcrumbs={<RepositoryBreadcrumbs organization={organization} repository={repository} />}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <h1 className="text-2xl font-heading">{title}</h1>
          <p className={`${muted} flex flex-wrap items-center gap-2`}>
            <ShortId id={repository.short_id} />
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
            {closesOn && (
              <span>
                ·{' '}
                <Trans comment="Next to the state of a repository that will close on its own; {closesOn} is a day and a time, with its time zone">
                  closes on {closesOn}
                </Trans>
              </span>
            )}
            {state === 'closed' && repository.accepts_drafts_once_closed && (
              <span>
                ·{' '}
                <Trans comment="On a closed repository's page, after the day it was closed: the applications started before that can still be submitted">
                  drafts can still be submitted
                </Trans>
              </span>
            )}
          </p>
          {repository.description && (
            <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
          )}
        </div>
        <div className="flex items-center gap-3">
          {/* Where the publication is confirmed, in view of what it changes and of what stands in its way. */}
          <Link href={`${path}/publication/create`} variant="primary" isDisabled={state !== 'closed' && !has_changes}>
            {state === 'draft' && (
              <Trans comment="On a draft repository's page: leads to the page where its publication is confirmed">
                Publish
              </Trans>
            )}
            {state === 'published' && (
              <Trans comment="On a published repository's page: leads to the page where publishing the changes made to its form is confirmed. Disabled while the form has no changes">
                Publish changes
              </Trans>
            )}
            {state === 'closed' && (
              <Trans comment="On a closed repository's page: leads to the page where publishing it again is confirmed">
                Reopen
              </Trans>
            )}
          </Link>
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
              {repository.accepts_drafts_once_closed ? (
                <Trans comment="{name} is the repository's name">
                  {name} will take no new applications, but the drafts already started can still be submitted. You can
                  reopen it later.
                </Trans>
              ) : (
                <Trans comment="{name} is the repository's name">
                  {name} will take no new applications, and the drafts already started can't be submitted any more. You
                  can reopen it later.
                </Trans>
              )}
            </ConfirmDialog>
          )}
          <Link href={`${path}/duplicate/create`} variant="secondary">
            <Trans comment="On a repository's page: leads to the page where it is duplicated; a verb">Duplicate</Trans>
          </Link>
        </div>
      </div>

      {(needsForm || needsReviewers) && (
        <div className="flex flex-col gap-1 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          {needsForm && (
            <p>
              <Trans>This repository can't be published yet: its form is empty.</Trans>
            </p>
          )}
          {needsReviewers && (
            <p>
              <Trans>
                This repository can't be published yet: it needs a default team with at least one member to review its
                applications.
              </Trans>
            </p>
          )}
        </div>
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
        <CardLink
          href={`/repositories/${id}/labels`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the labels reviewers mark its applications with">
              Labels
            </Trans>
          }
        >
          <Trans>Choose the labels reviewers mark the applications with.</Trans>
        </CardLink>
        <CardLink
          href={`${path}/submission/edit`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the form that sets what becomes of the applications once they are sent; a noun">
              Submission
            </Trans>
          }
        >
          <Trans>
            Choose whether the applications go under review, or are approved, as soon as they are submitted.
          </Trans>
        </CardLink>
        <CardLink
          href={`${path}/closing/edit`}
          title={
            <Trans comment="Title of a card on the page where a repository is managed; leads to the form that sets how the repository closes; a noun">
              Closing
            </Trans>
          }
        >
          <Trans>Choose when the repository closes, and what becomes of its drafts once it is closed.</Trans>
        </CardLink>
      </div>
    </AppLayout>
  );
}
