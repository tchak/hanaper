import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { DetailsForm, SaveLabel } from '../../components/DetailsForm';
import { Link } from '../../components/Link';
import { PathField } from '../../components/PathField';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { Section } from '../../components/Section';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  repository: {
    id: string;
    organization_id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The repository's path: one a draft can still change, and the canonical one after that. */
  path: string;
  /** Whether it has applications that keep it from being deleted, which the tests of a draft don't. */
  has_applications: boolean;
  /** How many applications were made to try a draft out, which are deleted along with it. */
  tests_count: number;
  /** A repository can't be deleted while it is published, nor once it has applications that aren't tests. */
  can: { delete: boolean };
}

export default function Edit({
  title,
  repository,
  organization,
  path: currentPath,
  has_applications,
  tests_count: testsCount,
  can,
}: Props) {
  const { t } = useLingui();
  const { name } = repository;
  const path = `/repositories/${repository.id}`;
  const [draftPath, setDraftPath] = useState(currentPath);

  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where an organisation, a team or a repository is renamed and described">
              Edit
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <DetailsForm action={path} method="patch" defaults={repository} submitLabel={<SaveLabel />} cancelHref={path}>
        {repository.state === 'draft' ? (
          <PathField value={draftPath} onChange={setDraftPath} />
        ) : (
          <div className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium text-fg">
              <Trans comment="Label next to the canonical path of a published repository, on the form that edits the repository">
                Path
              </Trans>
            </span>
            <span className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
              <code>/start/{currentPath}</code>
              <Link href={`/repositories/${repository.id}/paths`}>
                <Trans>Manage paths</Trans>
              </Link>
            </span>
            <span className="text-fg-subtle">
              <Trans>
                The path of a repository that has been published can't be edited. Add another path and make it the
                canonical one instead.
              </Trans>
            </span>
          </div>
        )}
      </DetailsForm>

      <Section
        title={
          <Trans context="heading" comment="Heading above the button that deletes a repository">
            Delete repository
          </Trans>
        }
      >
        <Card className="flex max-w-2xl flex-wrap items-center justify-between gap-4">
          {can.delete ? (
            <>
              <p className="text-sm text-fg-muted">
                <Trans>Deleting a repository removes it for every team it is assigned to.</Trans>
              </p>
              <ConfirmDialog
                trigger={
                  <Button variant="secondary">
                    <Trans context="button" comment="Button that opens the confirmation before a repository is deleted">
                      Delete repository
                    </Trans>
                  </Button>
                }
                title={t`Delete this repository?`}
                confirmLabel={t({
                  context: 'button',
                  comment: 'Button that confirms a repository should be deleted',
                  message: 'Delete repository',
                })}
                action={path}
                method="delete"
              >
                <Trans comment="{name} is the repository's name">{name} will be deleted. This can't be undone.</Trans>
                {testsCount > 0 && (
                  <p className="mt-2">
                    <Plural
                      value={testsCount}
                      one="The application made to test it will be deleted too."
                      other="The # applications made to test it will be deleted too."
                      comment="Where the deletion of a draft repository is confirmed; “it” is the repository"
                    />
                  </p>
                )}
              </ConfirmDialog>
            </>
          ) : (
            <p className="text-sm text-fg-muted">
              {has_applications ? (
                <Trans>A repository that has applications can't be deleted.</Trans>
              ) : (
                <Trans>A published repository can't be deleted. Close it first.</Trans>
              )}
            </p>
          )}
        </Card>
      </Section>
    </AppLayout>
  );
}
