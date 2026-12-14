import { Trans, useLingui } from '@lingui/react/macro';

import { Badge } from '../../components/Badge';
import { Disclosure } from '../../components/Disclosure';
import { Link } from '../../components/Link';
import { EmptyList } from '../../components/List';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { ChangeList } from '../../components/schema/ChangeList';
import { ChangeSummary } from '../../components/schema/ChangeSummary';
import type { NodeChange } from '../../components/schema/types';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
  };
  /** What each publication changed of the form, the latest first. The draft is not one of them. */
  revisions: {
    /** Which of the repository's publications it was, from 1. */
    number: number;
    published_at: string;
    /** From the form published before it, or from none. Empty when the repository was reopened as it was. */
    changes: NodeChange[];
  }[];
  can: {
    /** Whether the user manages the repository, and so builds its form: its reviewers only look back on it. */
    update: boolean;
  };
}

const muted = 'text-sm text-fg-muted';

export default function Revisions({ repository, revisions, can }: Props) {
  const { t, i18n } = useLingui();
  const { id, name, state } = repository;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });

  return (
    <AppLayout
      title={t({
        comment:
          "Browser tab title of the page listing what each publication changed of the form of a repository; {name} is the repository's name",
        message: `History of the form of ${name}`,
      })}
    >
      <div className="flex flex-col gap-2">
        {can.update ? (
          <Link href={`/repositories/${id}/schema`} className="self-start text-sm">
            <Trans comment="Link back to the page where the form of a repository is built; {name} is the repository's name">
              Form of {name}
            </Trans>
          </Link>
        ) : (
          <Link href={`/repositories/${id}/applications`} className="self-start text-sm">
            {name}
          </Link>
        )}
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page listing what each publication changed of the form of a repository">
            History
          </Trans>
        </h1>
        <p className={muted}>
          <Trans comment="{name} is the repository's name">
            What each publication changed of the form applicants to {name} fill in. The changes that are still a draft
            are not listed.
          </Trans>
        </p>
      </div>

      {revisions.length === 0 ? (
        <EmptyList>
          <Trans>The form has not been published yet.</Trans>
        </EmptyList>
      ) : (
        <ol className="flex max-w-3xl flex-col gap-4">
          {revisions.map(({ number, published_at, changes }, index) => {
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
                    <ChangeList changes={changes} />
                  </Disclosure>
                )}
              </li>
            );
          })}
        </ol>
      )}
    </AppLayout>
  );
}
