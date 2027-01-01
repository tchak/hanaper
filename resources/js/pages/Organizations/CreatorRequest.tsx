import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, OrganizationsBreadcrumb } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { muted } from '../../components/styles';
import { TextField } from '../../components/TextField';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Props {
  title: string;
  /** Their request, while no administrator has answered it. */
  waiting: { message: string; created_at: string } | null;
  /** Why their latest request was refused, when it was. */
  refused: { reason: string; answered_at: string } | null;
}

export default function CreatorRequest({ title, waiting, refused }: Props) {
  const { t } = useLingui();
  const days = useDates({ dateStyle: 'long' });

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <OrganizationsBreadcrumb />
          <Breadcrumb>{title}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      {waiting ? (
        <Card className="flex max-w-2xl flex-col gap-3">
          <p>
            <Trans comment="{0} is a day, such as 3 March 2026">
              You asked on {days.format(new Date(waiting.created_at))} to create organisations. An administrator of the
              platform has yet to answer: you will get an email once they do.
            </Trans>
          </p>
          <p className={`${muted} whitespace-pre-line`}>{waiting.message}</p>
        </Card>
      ) : (
        <Card className="flex max-w-2xl flex-col gap-4">
          {refused && (
            <div className="flex flex-col gap-1 rounded-field border border-line p-3 text-sm">
              <p className="font-medium">
                <Trans comment="{0} is a day, such as 3 March 2026">
                  Your request was refused on {days.format(new Date(refused.answered_at))}, for this reason:
                </Trans>
              </p>
              <p className="whitespace-pre-line">{refused.reason}</p>
            </div>
          )}
          <p>
            <Trans>
              Creating an organisation takes the word of an administrator of the platform. Joining one doesn't: an
              invitation is enough.
            </Trans>
          </p>
          <Form action="/creator-request" method="post" className="flex flex-col gap-4">
            {({ processing }) => (
              <>
                <TextField
                  name="message"
                  label={t({
                    comment:
                      'Label of the field where a user tells the administrators of the platform why they should be let create organisations',
                    message: 'Your request',
                  })}
                  description={t`Say who you are and what the organisation is for.`}
                  multiline
                  isRequired
                />
                <div className="flex items-center gap-3">
                  <Button type="submit" isPending={processing}>
                    <Trans comment="Button that sends the administrators of the platform a request to create organisations">
                      Send request
                    </Trans>
                  </Button>
                  <Link href="/organizations" variant="secondary">
                    <Trans comment="Link that leaves a form without saving">Cancel</Trans>
                  </Link>
                </div>
              </>
            )}
          </Form>
        </Card>
      )}
    </AppLayout>
  );
}
