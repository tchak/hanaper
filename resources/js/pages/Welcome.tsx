import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Card } from '../components/Card';
import { Link } from '../components/Link';
import { AppLayout } from '../layouts/AppLayout';
import type { SharedProps } from '../types';

export default function Welcome() {
  const { name, auth } = usePage<SharedProps>().props;

  return (
    <AppLayout title={name}>
      <section className="flex flex-col items-start gap-4 py-6 lg:py-12">
        <h1 className="max-w-2xl text-3xl font-heading text-balance lg:text-4xl">
          <Trans comment="Heading of the home page, which presents the application to organisations">
            Take applications in, and review them as a team
          </Trans>
        </h1>
        <p className="max-w-prose text-lg text-fg-muted">
          <Trans>
            {name} gives your organisation one place to publish a form, receive the applications made to it and review
            them together: for a grant, a job, a permit, or anything else that starts with a form.
          </Trans>
        </p>
        {auth.user ? (
          <Link href="/organizations" variant="primary">
            <Trans comment="Link on the home page, shown to signed-in users, leading to the organisations they belong to">
              Go to your organisations
            </Trans>
          </Link>
        ) : (
          <Link href="/signup" variant="primary">
            <Trans comment="Link on the home page, shown to visitors who are not signed in, leading to the page where they create an account">
              Sign up
            </Trans>
          </Link>
        )}
      </section>

      <ul className="grid gap-4 md:grid-cols-3">
        <Feature
          title={
            <Trans comment="Heading on the home page, above a description of the form editor">Build your form</Trans>
          }
        >
          <Trans>
            Each form lives in a repository, with the applications made to it. Put it together from sections, repeatable
            blocks and fields, and keep parts of it for your reviewers only.
          </Trans>
        </Feature>
        <Feature
          title={
            <Trans comment="Heading on the home page, above a description of how a form is published and changed">
              Publish it at a link of your own
            </Trans>
          }
        >
          <Trans>
            Applicants start from an address you choose. When the form has to change, you see what a new publication
            changes before you confirm it, and its history is kept.
          </Trans>
        </Feature>
        <Feature
          title={
            <Trans comment="Heading on the home page, above a description of how teams review applications">
              Review as teams
            </Trans>
          }
        >
          <Trans>
            Group your members into teams and choose which ones review each repository. Reviewers browse its
            applications in a table, and each keeps their own views of it.
          </Trans>
        </Feature>
      </ul>
    </AppLayout>
  );
}

function Feature({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <li>
      <Card className="flex h-full flex-col gap-1">
        <h2 className="font-heading">{title}</h2>
        <p className="text-sm text-fg-muted">{children}</p>
      </Card>
    </li>
  );
}
