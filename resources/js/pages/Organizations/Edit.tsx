import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { DetailsFields } from '../../components/DetailsFields';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
    description: string | null;
  };
}

export default function Edit({ organization }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the page where an organisation is renamed and described',
    message: 'Edit organisation',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      <Form
        action={`/organizations/${organization.id}`}
        method="patch"
        className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900"
      >
        {({ processing }) => (
          <>
            <DetailsFields defaults={organization} />
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <Trans comment="Button that saves the new name and description of an organisation or a team">
                  Save
                </Trans>
              </Button>
              <Link href={`/organizations/${organization.id}`} variant="secondary">
                <Trans comment="Link that leaves a form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </AppLayout>
  );
}
