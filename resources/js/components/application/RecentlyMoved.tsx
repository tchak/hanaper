import { Trans } from '@lingui/react/macro';
import { useId } from 'react';

import { useDates } from '../../useDates';
import { Button } from '../Button';
import { Card } from '../Card';
import { Form } from '../Form';
import { muted } from '../styles';

/** An application the user moved to another team, which they can still undo. */
export interface MovedApplication {
  id: string;
  /** The email address of the owner who submitted it. */
  submitted_by: string;
  /** The name of the team it went to. */
  team: string;
  undone_until: string;
}

interface Props {
  repositoryId: string;
  applications: MovedApplication[];
}

/**
 * The applications the user moved a moment ago, the last first. They may no longer be able to open them, so this is
 * where they undo it.
 */
export function RecentlyMoved({ repositoryId, applications }: Props) {
  return (
    <Card tone="info" className="flex flex-col gap-4">
      <h2 className="text-lg font-heading">
        <Trans comment="Heading of the list of the applications the user moved to another team a moment ago, which they can undo">
          Recently moved
        </Trans>
      </h2>
      <ul className="flex flex-col gap-3">
        {applications.map((application) => (
          <Moved
            key={application.id}
            application={application}
            action={`/repositories/${repositoryId}/applications/${application.id}/handover`}
          />
        ))}
      </ul>
    </Card>
  );
}

function Moved({ application, action }: { application: MovedApplication; action: string }) {
  const id = useId();
  const { submitted_by: email, team } = application;
  const time = useDates({ timeStyle: 'short' }).format(new Date(application.undone_until));

  return (
    <li className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 text-sm">
      <span id={id} className="flex flex-col">
        <span>
          <Trans comment="{email} is the applicant, and {team} the name of the team the user moved the application to">
            The application from {email} went to the {team} team.
          </Trans>
        </span>
        <span className={muted}>
          <Trans comment="Under an application the user moved to another team; {time} is a time of the day">
            You can undo this until {time}, unless that team reviews it first.
          </Trans>
        </span>
      </span>
      <Form action={action} method="delete">
        {({ processing }) => (
          <Button type="submit" variant="secondary" isPending={processing} aria-describedby={id}>
            <Trans comment="Button that takes an application back from the team the user moved it to">Undo</Trans>
          </Button>
        )}
      </Form>
    </li>
  );
}
