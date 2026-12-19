import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Pencil, Trash2 } from 'lucide-react';

import { ApplicationsCount } from '../../components/ApplicationsCount';
import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Dialog } from '../../components/Dialog';
import { Form } from '../../components/Form';
import { IconButton } from '../../components/IconButton';
import { type Label, LabelBadge } from '../../components/LabelBadge';
import { LabelColorField } from '../../components/LabelColorField';
import { EmptyList, List, ListItem } from '../../components/List';
import { Section } from '../../components/Section';
import { muted } from '../../components/styles';
import { TextField } from '../../components/TextField';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: {
    id: string;
    name: string;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The repository's labels, in the order they were added. */
  labels: (Label & { applications_count: number })[];
  /** How many labels a repository can have. */
  limit: number;
}

/** Where the organisation's members keep the labels the reviewers of a repository mark its applications with. */
export default function Labels({ repository, organization, labels, limit }: Props) {
  const { t } = useLingui();
  const { id, name } = repository;
  const path = `/repositories/${id}/labels`;

  return (
    <AppLayout
      title={t({
        comment: "Browser tab title of the page listing the labels of a repository; {name} is the repository's name",
        message: `Labels of ${name}`,
      })}
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page listing the labels reviewers mark a repository's applications with">
              Labels
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page listing the labels reviewers mark a repository's applications with">
            Labels
          </Trans>
        </h1>
        <p className={muted}>
          <Trans comment="{name} is the repository's name">
            Reviewers mark the applications to {name} with these labels. Applicants don't see them.
          </Trans>
        </p>
      </div>

      {labels.length === 0 ? (
        <EmptyList>
          <Trans>This repository has no labels yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {labels.map((label) => (
            <LabelItem key={label.id} label={label} path={`${path}/${label.id}`} />
          ))}
        </List>
      )}

      <Section
        title={
          <Trans context="heading" comment="Heading above the form that adds a label to a repository">
            Add label
          </Trans>
        }
      >
        {labels.length < limit ? (
          <Card className="max-w-2xl">
            <Form
              action={path}
              method="post"
              options={{ preserveScroll: true }}
              resetOnSuccess
              className="flex flex-col gap-4"
            >
              {({ processing }) => (
                <>
                  <LabelFields />
                  <Button type="submit" isPending={processing} className="self-start">
                    <Trans context="button" comment="Button that adds a label to a repository">
                      Add label
                    </Trans>
                  </Button>
                </>
              )}
            </Form>
          </Card>
        ) : (
          <p className={muted}>
            <Trans>This repository has as many labels as it can have. Delete one to add another.</Trans>
          </p>
        )}
      </Section>
    </AppLayout>
  );
}

/** A label of the repository, with what edits it and what deletes it. */
function LabelItem({ label, path }: { label: Props['labels'][number]; path: string }) {
  const { t } = useLingui();
  const labelName = label.name;

  return (
    <ListItem>
      <span className="flex min-w-0 items-center gap-3">
        <LabelBadge label={label} />
        <ApplicationsCount count={label.applications_count} />
      </span>
      <span className="flex items-center gap-1">
        <Dialog
          trigger={
            <IconButton
              label={t({
                comment: "Accessible name of the button that edits a repository's label; {labelName} is its name",
                message: `Edit ${labelName}`,
              })}
            >
              <Pencil className="size-4" />
            </IconButton>
          }
          title={t`Edit label`}
        >
          {(close) => (
            <Form
              action={path}
              method="put"
              options={{ preserveScroll: true }}
              onSuccess={close}
              className="flex flex-col gap-4"
            >
              {({ processing }) => (
                <>
                  <LabelFields label={label} />
                  <div className="flex justify-end gap-3">
                    <Button variant="secondary" onPress={close}>
                      <Trans comment="Button that closes the dialog editing a label without saving it">Cancel</Trans>
                    </Button>
                    <Button type="submit" isPending={processing}>
                      <Trans comment="Button that saves the new name and colour of a label">Save</Trans>
                    </Button>
                  </div>
                </>
              )}
            </Form>
          )}
        </Dialog>
        <ConfirmDialog
          trigger={
            <IconButton
              label={t({
                comment: "Accessible name of the button that deletes a repository's label; {labelName} is its name",
                message: `Delete ${labelName}`,
              })}
            >
              <Trash2 className="size-4" />
            </IconButton>
          }
          title={t`Delete this label?`}
          confirmLabel={t({
            comment: "Button that confirms a repository's label should be deleted",
            message: 'Delete label',
          })}
          action={path}
          method="delete"
          options={{ preserveScroll: true }}
        >
          <Plural
            value={label.applications_count}
            _0={`${labelName} will be deleted.`}
            one={`${labelName} will be deleted, and taken off the application marked with it.`}
            other={`${labelName} will be deleted, and taken off the # applications marked with it.`}
            comment="What deleting a label of a repository does; {labelName} is the label's name"
          />
        </ConfirmDialog>
      </span>
    </ListItem>
  );
}

/** What a label is made of: a name, and a colour of the palette. */
function LabelFields({ label }: { label?: Label }) {
  const { t } = useLingui();

  return (
    <>
      <TextField
        name="name"
        label={t({
          comment: 'Label of the field for the name of a label applications are marked with',
          message: 'Name',
        })}
        defaultValue={label?.name}
        maxLength={50}
        isRequired
        autoFocus={label !== undefined}
      />
      <LabelColorField
        name="color"
        label={t({
          comment: 'Label of the choice of the colour of a label applications are marked with',
          message: 'Colour',
        })}
        defaultValue={label?.color ?? 'gray'}
        isRequired
      />
    </>
  );
}
