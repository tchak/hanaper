import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { useTimeZone } from '../useDates';
import { Button } from './Button';
import { Card } from './Card';
import { asMoment, asPicked } from './closingTime';
import { DatePicker } from './DatePicker';
import { SaveLabel } from './DetailsForm';
import { Form } from './Form';
import { Link } from './Link';
import { muted } from './styles';
import { Switch } from './Switch';

interface Props {
  /** The address of the repository. */
  path: string;
  /** When the repository closes on its own, if it does. */
  closesAt: string | null;
  /** Whether the repository is closed, and has no closing time to set until it is reopened. */
  isClosed: boolean;
  /** Whether the drafts started before the repository closed can still be submitted once it is. */
  acceptsDrafts: boolean;
}

/** The form that sets when a repository closes on its own, and what becomes of its drafts once it is closed. */
export function ClosingForm({ path, closesAt, isClosed, ...current }: Props) {
  const { t } = useLingui();
  const timeZone = useTimeZone();
  const [closesAutomatically, setClosesAutomatically] = useState(closesAt !== null && !isClosed);
  // Undefined until it is changed. It is only a moment once it is sent: a year being typed isn't one yet.
  const [picked, setPicked] = useState<string | null>();
  const [acceptsDrafts, setAcceptsDrafts] = useState(current.acceptsDrafts);
  const shown = picked === undefined ? closesAt && asPicked(closesAt, timeZone) : picked;

  return (
    <Card className="max-w-2xl">
      <Form
        action={`${path}/closing`}
        method="patch"
        transform={() => ({
          closes_automatically: closesAutomatically,
          // The time it came with is sent as it came: clocks may show it twice, and read back it would be the first.
          closes_at: !closesAutomatically
            ? null
            : picked === undefined
              ? closesAt
              : picked && asMoment(picked, timeZone),
          accepts_drafts_once_closed: acceptsDrafts,
        })}
        className="flex flex-col gap-6"
      >
        {({ processing, errors }) => (
          <>
            {isClosed ? (
              <p className={muted}>
                <Trans>This repository is closed. Reopen it to set another closing time.</Trans>
              </p>
            ) : (
              <Switch
                isSelected={closesAutomatically}
                onChange={setClosesAutomatically}
                description={<Trans>Otherwise, it stays open until somebody closes it.</Trans>}
              >
                <Trans comment="Label of a switch, on the form that sets how a repository closes">
                  Close the repository automatically
                </Trans>
              </Switch>
            )}
            {closesAutomatically && (
              <DatePicker
                label={t({
                  comment: 'Label of the field for the day and the time a repository closes on its own',
                  message: 'Closing time',
                })}
                description={t({
                  comment: "Under the field for a day and a time; {timeZone} is the user's, such as Europe/Paris",
                  message: `In your time zone, ${timeZone}.`,
                })}
                value={shown}
                onChange={setPicked}
                withTime
                hourCycle={24}
                isRequired
                isInvalid={Boolean(errors.closes_at)}
                errorMessage={errors.closes_at}
              />
            )}
            <Switch
              isSelected={acceptsDrafts}
              onChange={setAcceptsDrafts}
              description={
                <Trans>
                  Applies however the repository is closed. No new application can be started once it is, either way.
                </Trans>
              }
            >
              <Trans comment="Label of a switch, on the form that sets how a repository closes">
                Drafts can still be submitted once the repository is closed
              </Trans>
            </Switch>
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <SaveLabel />
              </Button>
              <Link href={path} variant="secondary">
                <Trans comment="Link that leaves a form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </Card>
  );
}
