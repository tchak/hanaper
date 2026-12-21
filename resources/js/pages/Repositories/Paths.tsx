import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Badge } from '../../components/Badge';
import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { List, ListItem } from '../../components/List';
import { PathField } from '../../components/PathField';
import type { RepositoryState } from '../../components/RepositoryStateBadge';
import { Section } from '../../components/Section';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
    state: RepositoryState;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The repository's main path: its canonical one, or the one a draft can still change. */
  path: string;
  /** The other paths of the repository, which lead to its canonical one. */
  alternatives: { id: string; slug: string }[];
  /** The paths the organization's repositories have released, which this one can take back. */
  released: string[];
}

export default function Paths({ repository, organization, path, alternatives, released }: Props) {
  const { t } = useLingui();
  const { id, name } = repository;
  const organizationName = organization.name;
  const isDraft = repository.state === 'draft';
  const manage = `/repositories/${id}`;
  const [newPath, setNewPath] = useState('');

  return (
    <AppLayout
      title={t({
        comment: "Browser tab title of the page listing the paths of a repository; {name} is the repository's name",
        message: `Paths of ${name}`,
      })}
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page listing the paths that end the links applicants start from">
              Paths
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page listing the paths of a repository: what the links applicants start from end with">
            Paths
          </Trans>
        </h1>
        <p className={muted}>
          <Trans comment="{name} is the repository's name">
            Applicants start an application to {name} from a link that ends with one of these paths.
          </Trans>
        </p>
      </div>

      <List>
        <ListItem>
          <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1 text-sm">
            <Link href={`/start/${path}`}>/start/{path}</Link>
            <Badge>
              {isDraft ? (
                <Trans comment="Marks the path of a draft repository, which can still be changed">Draft</Trans>
              ) : (
                <Trans comment="Marks the main path of a repository, which its other paths redirect to">
                  Canonical
                </Trans>
              )}
            </Badge>
          </span>
        </ListItem>
        {alternatives.map(({ id: pathId, slug }) => (
          <ListItem key={pathId}>
            <Link href={`/start/${slug}`} className="text-sm">
              /start/{slug}
            </Link>
            <span className="flex items-center gap-3">
              <ConfirmDialog
                trigger={
                  <Button
                    variant="secondary"
                    aria-label={t({
                      comment:
                        "Accessible name of the Make canonical button in a repository's list of paths; {slug} is the path",
                      message: `Make ${slug} canonical`,
                    })}
                  >
                    <Trans comment="Button next to an alternative path of a repository; makes it the path the others redirect to">
                      Make canonical
                    </Trans>
                  </Button>
                }
                title={t`Make this path canonical?`}
                confirmLabel={t({
                  comment: "Button that confirms an alternative path should become the repository's canonical path",
                  message: 'Make canonical',
                })}
                confirmVariant="primary"
                action={`/repositories/${id}/paths/${pathId}/promotion`}
                method="post"
              >
                <Trans comment="{slug} is the path being made canonical, {path} the current canonical path">
                  /start/{slug} will become the canonical path, and /start/{path} an alternative that redirects to it.
                </Trans>
              </ConfirmDialog>
              <ConfirmDialog
                trigger={
                  <Button
                    variant="secondary"
                    aria-label={t({
                      comment:
                        "Accessible name of the Release button in a repository's list of paths; {slug} is the path",
                      message: `Release ${slug}`,
                    })}
                  >
                    <Trans comment="Button next to an alternative path of a repository; the repository gives the path up, so it no longer leads to it">
                      Release
                    </Trans>
                  </Button>
                }
                title={t`Release this path?`}
                confirmLabel={t({
                  comment: 'Button that confirms a repository should give up one of its alternative paths',
                  message: 'Release path',
                })}
                action={`/repositories/${id}/paths/${pathId}`}
                method="delete"
              >
                <Trans comment="{slug} is the path, {name} the repository's name, {organizationName} the organisation's name">
                  /start/{slug} will no longer lead to {name}. The path stays with {organizationName}, whose
                  repositories can add it again.
                </Trans>
              </ConfirmDialog>
            </span>
          </ListItem>
        ))}
      </List>

      {isDraft ? (
        <p className={muted}>
          <Trans>
            A draft has a single path, which you can change when you <Link href={`${manage}/edit`}>edit it</Link>.
            Publishing the repository makes that path its canonical one, and lets you add alternative paths.
          </Trans>
        </p>
      ) : (
        <>
          <p className={muted}>
            <Trans>
              Alternative paths redirect to the canonical one. Any of them can take its place, and be released when the
              repository no longer needs it.
            </Trans>
          </p>

          <Section
            title={
              <Trans context="heading" comment="Heading above the form that adds an alternative path to a repository">
                Add path
              </Trans>
            }
          >
            <Card className="max-w-2xl">
              <Form
                action={`/repositories/${id}/paths`}
                method="post"
                onSuccess={() => setNewPath('')}
                options={{ preserveScroll: true }}
                className="flex flex-col gap-4"
              >
                {({ processing }) => (
                  <>
                    <PathField value={newPath} onChange={setNewPath} />
                    <Button type="submit" isPending={processing} className="self-start">
                      <Trans
                        context="button"
                        comment="Button that adds the typed path to a repository as an alternative"
                      >
                        Add path
                      </Trans>
                    </Button>
                  </>
                )}
              </Form>
            </Card>
          </Section>

          {released.length > 0 && (
            <Section
              title={
                <Trans comment="Heading above the list of paths that the organisation's repositories have given up">
                  Released paths
                </Trans>
              }
            >
              <p className={muted}>
                <Trans comment="{organizationName} is the organisation's name">
                  These paths were released by repositories of {organizationName} and lead nowhere. Only its
                  repositories can use them again.
                </Trans>
              </p>
              <List>
                {released.map((slug) => (
                  <ListItem key={slug}>
                    <code className="text-sm">/start/{slug}</code>
                    <Form action={`/repositories/${id}/paths`} method="post" options={{ preserveScroll: true }}>
                      {({ processing, errors }) => (
                        <>
                          <input type="hidden" name="path" value={slug} />
                          {errors.path && (
                            <p role="alert" className="text-sm text-error">
                              {errors.path}
                            </p>
                          )}
                          <Button
                            type="submit"
                            variant="secondary"
                            isPending={processing}
                            aria-label={t({
                              comment:
                                'Accessible name of the Add button next to a released path; {slug} is the path, added to the repository being managed',
                              message: `Add ${slug}`,
                            })}
                          >
                            <Trans comment="Button next to a released path; adds it to the repository being managed as an alternative path">
                              Add
                            </Trans>
                          </Button>
                        </>
                      )}
                    </Form>
                  </ListItem>
                ))}
              </List>
            </Section>
          )}
        </>
      )}
    </AppLayout>
  );
}
