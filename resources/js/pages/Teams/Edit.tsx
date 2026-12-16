import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, TeamBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { DetailsForm, SaveLabel } from '../../components/DetailsForm';
import { Section } from '../../components/Section';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  team: {
    id: string;
    name: string;
    description: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  /** A team can't be deleted while it has members or is assigned to a repository. */
  can: { delete: boolean };
}

export default function Edit({ team, organization, can }: Props) {
  const { t } = useLingui();
  const { name } = team;
  const title = t({ comment: 'Title of the page where a team is renamed and described', message: 'Edit team' });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <TeamBreadcrumbs organization={organization} team={team}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where an organisation, a team or a repository is renamed and described">
              Edit
            </Trans>
          </Breadcrumb>
        </TeamBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <DetailsForm
        action={`/teams/${team.id}`}
        method="patch"
        defaults={team}
        submitLabel={<SaveLabel />}
        cancelHref={`/teams/${team.id}`}
      />

      <Section
        title={
          <Trans context="heading" comment="Heading above the button that deletes a team">
            Delete team
          </Trans>
        }
      >
        <Card className="flex max-w-2xl flex-wrap items-center justify-between gap-4">
          {can.delete ? (
            <>
              <p className="text-sm text-fg-muted">
                <Trans>This team has no members and no repositories, so it can be deleted.</Trans>
              </p>
              <ConfirmDialog
                trigger={
                  <Button variant="secondary">
                    <Trans context="button" comment="Button that opens the confirmation before a team is deleted">
                      Delete team
                    </Trans>
                  </Button>
                }
                title={t`Delete this team?`}
                confirmLabel={t({
                  context: 'button',
                  comment: 'Button that confirms a team should be deleted',
                  message: 'Delete team',
                })}
                action={`/teams/${team.id}`}
                method="delete"
              >
                <Trans comment="{name} is the team's name">
                  The {name} team will be deleted, along with its pending invitations. This can't be undone.
                </Trans>
              </ConfirmDialog>
            </>
          ) : (
            <p className="text-sm text-fg-muted">
              <Trans>A team that has members or repositories can't be deleted.</Trans>
            </p>
          )}
        </Card>
      </Section>
    </AppLayout>
  );
}
