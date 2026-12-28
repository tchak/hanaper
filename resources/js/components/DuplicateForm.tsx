import { Trans } from '@lingui/react/macro';
import { useState } from 'react';

import { DetailsForm } from './DetailsForm';
import { PathField, useSuggestedPath } from './PathField';
import { Switch } from './Switch';

interface Props {
  /** The address of the repository that is duplicated. */
  path: string;
  organizationId: string;
  /** What the duplicate is called and described as, unless the user writes something else. */
  defaults: { name: string; description: string | null };
  /** Whether the form of the repository has changes that aren't published, which aren't copied. */
  hasUnpublishedChanges: boolean;
  /** Whether conditions send applications to its teams, which aren't copied without the form they look at. */
  hasRoutingRules: boolean;
  /** Whether it was to close by now: that time isn't copied. */
  closingTimeHasPassed: boolean;
}

/** The form that names the duplicate of a repository, and says what it has of it. */
export function DuplicateForm({
  path,
  organizationId,
  defaults,
  hasUnpublishedChanges,
  hasRoutingRules,
  closingTimeHasPassed,
}: Props) {
  const [name, setName] = useState(defaults.name);
  const [duplicatePath, setDuplicatePath] = useSuggestedPath(organizationId, name);
  const [copiesForm, setCopiesForm] = useState(true);
  const [copiesTeams, setCopiesTeams] = useState(true);
  const [copiesSubmission, setCopiesSubmission] = useState(true);
  const [copiesClosing, setCopiesClosing] = useState(true);
  const [copiesLabels, setCopiesLabels] = useState(true);

  return (
    <DetailsForm
      action={`${path}/duplicate`}
      method="post"
      transform={(data) => ({
        ...data,
        copies_form: copiesForm,
        copies_teams: copiesTeams,
        copies_submission: copiesSubmission,
        copies_closing: copiesClosing,
        copies_labels: copiesLabels,
      })}
      defaults={defaults}
      submitLabel={
        <Trans context="button" comment="Button that submits the form that duplicates a repository; a verb">
          Duplicate
        </Trans>
      }
      cancelHref={path}
      onNameChange={setName}
    >
      <PathField value={duplicatePath} onChange={setDuplicatePath} />
      <fieldset className="flex flex-col gap-4">
        <legend className="mb-3 text-sm font-medium text-fg">
          <Trans comment="Heading of a group of switches, on the form that duplicates a repository: each is a part of the repository that is copied">
            What to copy
          </Trans>
        </legend>
        <Switch
          isSelected={copiesForm}
          onChange={setCopiesForm}
          description={
            <>
              <Trans comment="Under the switch that has the form of a repository copied to its duplicate">
                What applicants and reviewers fill in. Otherwise, the form starts empty.
              </Trans>
              {copiesForm && hasUnpublishedChanges && (
                <>
                  {' '}
                  <Trans comment="Under the switch that has the form of a repository copied to its duplicate">
                    The published form is copied, without the changes made to it since.
                  </Trans>
                </>
              )}
            </>
          }
        >
          <Trans comment="Label of a switch, under 'What to copy': the form of the repository, which applicants fill in">
            Form
          </Trans>
        </Switch>
        <Switch
          isSelected={copiesTeams}
          onChange={setCopiesTeams}
          description={
            <>
              <Trans comment="Under the switch that has the teams of a repository assigned to its duplicate too">
                Who reviews the applications, and which team they go to. Otherwise, no team is assigned.
              </Trans>
              {copiesTeams && !copiesForm && hasRoutingRules && (
                <>
                  {' '}
                  <Trans comment="Under the switch that has the teams of a repository assigned to its duplicate too, while its form isn't copied">
                    The conditions that send applications to a team aren't copied without the form.
                  </Trans>
                </>
              )}
            </>
          }
        >
          <Trans comment="Label of a switch, under 'What to copy': the teams assigned to the repository">Teams</Trans>
        </Switch>
        <Switch
          isSelected={copiesSubmission}
          onChange={setCopiesSubmission}
          description={
            <Trans comment="Under the switch that has a setting of a repository copied to its duplicate">
              What becomes of the applications once they are submitted. Otherwise, they wait for a reviewer.
            </Trans>
          }
        >
          <Trans comment="Label of a switch, under 'What to copy': what becomes of the applications once they are sent; a noun">
            Submission
          </Trans>
        </Switch>
        <Switch
          isSelected={copiesClosing}
          onChange={setCopiesClosing}
          description={
            <>
              <Trans comment="Under the switch that has a setting of a repository copied to its duplicate; 'it' is the duplicate">
                When the repository closes, and whether its drafts can still be submitted then. Otherwise, it stays open
                until somebody closes it, and they can't.
              </Trans>
              {copiesClosing && closingTimeHasPassed && (
                <>
                  {' '}
                  <Trans comment="Under the switch that has the closing time of a repository copied to its duplicate">
                    The closing time has passed, so it isn't copied.
                  </Trans>
                </>
              )}
            </>
          }
        >
          <Trans comment="Label of a switch, under 'What to copy': how the repository closes; a noun">Closing</Trans>
        </Switch>
        <Switch
          isSelected={copiesLabels}
          onChange={setCopiesLabels}
          description={
            <Trans comment="Under the switch that has the labels of a repository copied to its duplicate">
              What reviewers mark the applications with. Otherwise, there are none.
            </Trans>
          }
        >
          <Trans comment="Label of a switch, under 'What to copy': the labels reviewers mark the applications with">
            Labels
          </Trans>
        </Switch>
      </fieldset>
    </DetailsForm>
  );
}
