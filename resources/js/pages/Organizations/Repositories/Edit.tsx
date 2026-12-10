import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../../components/Button';
import { ConfirmDialog } from '../../../components/ConfirmDialog';
import { DetailsForm, SaveLabel } from '../../../components/DetailsForm';
import { Section } from '../../../components/Section';
import { AppLayout } from '../../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    organization_id: string;
    name: string;
    description: string | null;
  };
  has_applications: boolean;
  /** A repository can't be deleted while it is published, nor once it has applications. */
  can: { delete: boolean };
}

export default function Edit({ repository, has_applications, can }: Props) {
  const { t } = useLingui();
  const { name } = repository;
  const path = `/organizations/${repository.organization_id}/repositories/${repository.id}`;
  const title = t({
    comment: 'Title of the page where a repository is renamed and described',
    message: 'Edit repository',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      <DetailsForm action={path} method="patch" defaults={repository} submitLabel={<SaveLabel />} cancelHref={path} />

      <Section
        title={
          <Trans context="heading" comment="Heading above the button that deletes a repository">
            Delete repository
          </Trans>
        }
      >
        <div className="flex items-center justify-between gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900">
          {can.delete ? (
            <>
              <p className="text-sm text-zinc-600 dark:text-zinc-400">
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
              </ConfirmDialog>
            </>
          ) : (
            <p className="text-sm text-zinc-600 dark:text-zinc-400">
              {has_applications ? (
                <Trans>A repository that has applications can't be deleted.</Trans>
              ) : (
                <Trans>A published repository can't be deleted. Close it first.</Trans>
              )}
            </p>
          )}
        </div>
      </Section>
    </AppLayout>
  );
}
