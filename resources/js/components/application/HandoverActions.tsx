import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import { Select } from '../Select';

/** Where a reviewer can move an application, and what tells its team. */
export interface Handover {
  /** The other teams of the repository that have members. None once the application is decided on. */
  teams: { id: string; name: string }[];
  /** Whether a reviewer moved the application, which its answers then no longer do. */
  is_manual: boolean;
  /** The team the answers of an application that was moved would send it to, until it is decided on. */
  automatic_team: string | null;
}

interface MoveProps {
  /** The address of the application, under the repository it was submitted to. */
  path: string;
  teams: Handover['teams'];
}

/** Moves an application to another team of its repository. */
export function MoveToTeam({ path, teams }: MoveProps) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button that opens the dialog where a reviewer moves an application to another team">
            Move to another team
          </Trans>
        </Button>
      }
      title={t`Move the application to another team?`}
      fields={
        <Select
          name="team_id"
          label={t({ comment: 'Label of the field that picks the team to move an application to', message: 'Team' })}
          placeholder={t({
            comment: 'Placeholder of the field that picks the team to move an application to',
            message: 'Choose a team',
          })}
          description={t`Only the teams of the repository that have members are listed.`}
          options={teams}
          isRequired
        />
      }
      confirmLabel={t({
        comment: 'Button that confirms an application should be moved to the chosen team',
        message: 'Move',
      })}
      confirmVariant="primary"
      action={`${path}/handover`}
      method="post"
    >
      <Trans>
        The application will be for the members of that team only. Whoever isn't one of them can no longer open it, and
        loses what they haven't sent or submitted. It stays there whatever its answers become. From the list of
        applications, you can undo this for 30 minutes, unless that team reviews it first.
      </Trans>
    </ConfirmDialog>
  );
}

interface AutomaticRoutingProps {
  path: string;
  /** The team the application is with. */
  team: string;
  /** The one its answers send it to. */
  automaticTeam: string;
}

/** Has the answers of an application that was moved tell its team again. */
export function RestoreAutomaticRouting({ path, team, automaticTeam }: AutomaticRoutingProps) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button that has the answers of an application tell which team it goes to again, once a reviewer had moved it">
            Return to automatic routing
          </Trans>
        </Button>
      }
      title={t`Return to automatic routing?`}
      confirmLabel={t({
        comment: 'Button that confirms the answers of an application should tell its team again',
        message: 'Return to automatic routing',
      })}
      confirmVariant="primary"
      action={`${path}/automatic-routing`}
      method="post"
    >
      {automaticTeam === team ? (
        <Trans comment="{team} is the name of the team the application is with, where its answers send it too">
          The application stays with the {team} team for now. If its owners correct their answers, it may go to another.
        </Trans>
      ) : (
        <Trans comment="{automaticTeam} is the name of the team the answers of the application send it to">
          The application will go to the {automaticTeam} team at once. Whoever isn't in that team can no longer open it,
          and loses what they haven't sent or submitted.
        </Trans>
      )}
    </ConfirmDialog>
  );
}
