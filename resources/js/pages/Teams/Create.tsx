import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { DetailsFields } from '../../components/DetailsFields';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
  };
}

export default function Create({ organization }: Props) {
  const { t } = useLingui();
  const { id, name } = organization;
  const title = t({ context: 'page title', comment: 'Title of the new team form page', message: 'Add team' });

  return (
    <AppLayout title={title}>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold">{title}</h1>
        <p className="text-sm text-zinc-600 dark:text-zinc-400">
          <Trans comment="{name} is the organisation's name">
            The team will belong to {name}. You can add its members once it exists.
          </Trans>
        </p>
      </div>

      <Form
        action={`/organizations/${id}/teams`}
        method="post"
        className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900"
      >
        {({ processing }) => (
          <>
            <DetailsFields />
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <Trans context="button" comment="Button that submits the new team form">
                  Add team
                </Trans>
              </Button>
              <Link href={`/organizations/${id}`} variant="secondary">
                <Trans comment="Link that leaves a form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </AppLayout>
  );
}
