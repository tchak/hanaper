import { Trans } from '@lingui/react/macro';

import { Button } from '../Button';
import { Form } from '../Form';
import { Link } from '../Link';

interface Props {
  /** The address of the user's correction of the application. */
  path: string;
  hasCorrection: boolean;
  variant?: 'primary' | 'secondary';
}

/** Leads to the corrections the user makes to a submitted application, which it opens unless they have some. */
export function CorrectionButton({ path, hasCorrection, variant = 'primary' }: Props) {
  if (hasCorrection) {
    return (
      <Link variant={variant} href={path}>
        <Trans comment="Link at the top of a submitted application's page to the corrections the user has started">
          Continue corrections
        </Trans>
      </Link>
    );
  }

  return (
    <Form action={path} method="post">
      {({ processing }) => (
        <Button type="submit" variant={variant} isPending={processing}>
          <Trans comment="Button at the top of a submitted application's page that lets the user, an applicant or a reviewer, change its answers">
            Make corrections
          </Trans>
        </Button>
      )}
    </Form>
  );
}
