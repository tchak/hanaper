import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { OrganizationFields } from '../../components/OrganizationFields';
import { AppLayout } from '../../layouts/AppLayout';

export default function Create() {
  const { t } = useLingui();
  const title = t({
    context: 'page title',
    comment: 'Title of the new organisation form page',
    message: 'Add organisation',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-semibold">{title}</h1>

      <Form
        action="/organizations"
        method="post"
        className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900"
      >
        {({ processing }) => (
          <>
            <OrganizationFields />
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <Trans context="button" comment="Button that submits the new organisation form">
                  Add organisation
                </Trans>
              </Button>
              <Link href="/organizations" variant="secondary">
                <Trans comment="Link that leaves the new organisation form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </AppLayout>
  );
}
