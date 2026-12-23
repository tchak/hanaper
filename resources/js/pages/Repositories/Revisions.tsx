import { Trans, useLingui } from '@lingui/react/macro';

import { Badge } from '../../components/Badge';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Disclosure } from '../../components/Disclosure';
import { EmptyList } from '../../components/List';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { ChangeList } from '../../components/schema/ChangeList';
import type { SetOptions } from '../../components/schema/conditionWording';
import { ChangeSummary } from '../../components/schema/ChangeSummary';
import type { NodeChange } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** What each publication changed of the form, the latest first. The draft is not one of them. */
  revisions: {
    /** Which of the repository's publications it was, from 1. */
    number: number;
    published_at: string;
    /** From the form published before it, or from none. Empty for a reopening that published the form as it was, as reopenings once did. */
    changes: NodeChange[];
    /** When the repository was closed and reopened with this revision published, the earliest first. */
    state_changes: {
      /** The state the repository went to: published once it is reopened. */
      state: 'closed' | 'published';
      at: string;
    }[];
  }[];
  /** What the options that the conditions among the changes name are called, for those an option set keeps. */
  set_options: SetOptions;
  can: {
    /** Whether the user manages the repository, and so builds its form: its reviewers only look back on it. */
    update: boolean;
  };
}

export default function Revisions({ repository, organization, revisions, set_options, can }: Props) {
  const { t } = useLingui();
  const { id, name, state } = repository;
  const dates = useDates({ dateStyle: 'long' });

  return (
    <AppLayout
      title={t({
        comment:
          "Browser tab title of the page listing what each publication changed of the form of a repository; {name} is the repository's name",
        message: `History of the form of ${name}`,
      })}
      breadcrumbs={
        can.update ? (
          <RepositoryBreadcrumbs organization={organization} repository={repository}>
            <Breadcrumb href={`/repositories/${id}/schema`}>
              <Trans comment="Breadcrumb of the page where the form applicants fill in for a repository is built">
                Form
              </Trans>
            </Breadcrumb>
            <HistoryBreadcrumb />
          </RepositoryBreadcrumbs>
        ) : (
          <Breadcrumbs>
            <RepositoriesBreadcrumb />
            <Breadcrumb href={`/repositories/${id}/applications`} isName>
              {name}
            </Breadcrumb>
            <HistoryBreadcrumb />
          </Breadcrumbs>
        )
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page listing what each publication changed of the form of a repository">
            History
          </Trans>
        </h1>
        <p className={muted}>
          <Trans comment="{name} is the repository's name">
            What each publication changed of the form applicants to {name} fill in, and when the repository was closed
            and reopened. The changes that are still a draft are not listed.
          </Trans>
        </p>
      </div>

      {revisions.length === 0 ? (
        <EmptyList>
          <Trans>The form has not been published yet.</Trans>
        </EmptyList>
      ) : (
        <ol className="flex max-w-3xl flex-col gap-4">
          {revisions.map(({ number, published_at, changes, state_changes }, index) => {
            const publishedOn = dates.format(new Date(published_at));

            return (
              <li key={number} className="flex flex-col gap-3 rounded-box border border-line bg-surface p-4">
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                  <h2 className="flex flex-wrap items-center gap-2 font-medium">
                    <Trans comment="Heading of one of the publications of a form, in its history; {number} counts them from 1">
                      Revision {number}
                    </Trans>
                    {index === 0 && state === 'published' && (
                      <Badge tone="success">
                        <Trans comment="Marks the revision of a form that applicants fill in at the moment, in its history">
                          Current
                        </Trans>
                      </Badge>
                    )}
                  </h2>
                  <span className={muted}>
                    <Trans comment="{publishedOn} is a date, as in '11 December 2026'">
                      Published on {publishedOn}
                    </Trans>
                  </span>
                </div>
                {changes.length === 0 ? (
                  <p className={muted}>
                    <Trans comment="In the history of a form, under a publication that left the form as it was: the repository was reopened">
                      No changes to the form.
                    </Trans>
                  </p>
                ) : (
                  <Disclosure title={<ChangeSummary changes={changes} />}>
                    <ChangeList changes={changes} setOptions={set_options} />
                  </Disclosure>
                )}
                {state_changes.length > 0 && (
                  <ul className={`${muted} flex flex-col gap-1`}>
                    {state_changes.map(({ state, at }) => {
                      const on = dates.format(new Date(at));

                      return (
                        <li key={at}>
                          {state === 'closed' ? (
                            <Trans comment="In the history of a form, under the revision that was published then: the repository stopped taking applications; {on} is a date, as in '11 December 2026'">
                              Closed on {on}
                            </Trans>
                          ) : (
                            <Trans comment="In the history of a form, under the revision that was published then: the repository, which had been closed, takes applications again; {on} is a date, as in '11 December 2026'">
                              Reopened on {on}
                            </Trans>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </li>
            );
          })}
        </ol>
      )}
    </AppLayout>
  );
}

function HistoryBreadcrumb() {
  return (
    <Breadcrumb>
      <Trans comment="Breadcrumb of the page listing what each publication changed of the form of a repository">
        History
      </Trans>
    </Breadcrumb>
  );
}
