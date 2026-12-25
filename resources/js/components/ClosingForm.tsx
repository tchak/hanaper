import { Trans } from '@lingui/react/macro';
import { useState } from 'react';

import { Button } from './Button';
import { Card } from './Card';
import { SaveLabel } from './DetailsForm';
import { Form } from './Form';
import { Link } from './Link';
import { Switch } from './Switch';

export interface ClosingFormProps {
  /** The address of the repository. */
  path: string;
  /** Whether the drafts started before the repository closed can still be submitted once it is. */
  acceptsDrafts: boolean;
}

/** The form that sets how a repository closes. */
export function ClosingForm({ path, ...current }: ClosingFormProps) {
  const [acceptsDrafts, setAcceptsDrafts] = useState(current.acceptsDrafts);

  return (
    <Card className="max-w-2xl">
      <Form
        action={`${path}/closing`}
        method="patch"
        transform={() => ({ accepts_drafts_once_closed: acceptsDrafts })}
        className="flex flex-col gap-4"
      >
        {({ processing }) => (
          <>
            <Switch
              name="accepts_drafts_once_closed"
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
