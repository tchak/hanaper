import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from './Button';
import { Card } from './Card';
import { Form, type FormProps } from './Form';
import { Link } from './Link';
import { TextField } from './TextField';

interface Props extends Pick<FormProps, 'action' | 'method' | 'transform'> {
  /** The current name and description, when editing. */
  defaults?: { name: string; description: string | null };
  submitLabel: ReactNode;
  /** Where the Cancel link goes. */
  cancelHref: string;
  /** Called with the name as it is typed. */
  onNameChange?: (name: string) => void;
  /** Fields that only one of them has, shown after the description. */
  children?: ReactNode;
}

/** The form that names and describes an organization, a team or a repository, to add or to edit it. */
export function DetailsForm({
  action,
  method,
  transform,
  defaults,
  submitLabel,
  cancelHref,
  onNameChange,
  children,
}: Props) {
  const { t } = useLingui();

  return (
    <Card className="max-w-2xl">
      <Form action={action} method={method} transform={transform} className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField
              label={t({
                comment: 'Label of the field for the name of an organisation, a team or a repository',
                message: 'Name',
              })}
              name="name"
              defaultValue={defaults?.name}
              onChange={onNameChange}
              isRequired
              autoFocus
            />
            <TextField
              label={t({
                comment: 'Label of the field for the description of an organisation, a team or a repository',
                message: 'Description',
              })}
              name="description"
              defaultValue={defaults?.description ?? undefined}
              multiline
            />
            {children}
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                {submitLabel}
              </Button>
              <Link href={cancelHref} variant="secondary">
                <Trans comment="Link that leaves a form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </Card>
  );
}

/** The label of the button that saves an edited organization, team or repository. */
export function SaveLabel() {
  return (
    <Trans comment="Button that saves the new name and description of an organisation, a team or a repository">
      Save
    </Trans>
  );
}
