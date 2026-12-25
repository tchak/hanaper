import { router } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { Columns3, Download, Pencil, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Selection } from 'react-aria-components';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import { IconButton } from '../IconButton';
import { Menu, MenuItem, MenuSection } from '../Menu';
import { Toolbar } from '../Toolbar';
import { type View, viewsPath } from './types';
import { ViewNamePopover } from './ViewNamePopover';

/** A column the table has, as the menu that shows and hides the columns lists it. */
export interface ColumnChoice {
  id: string;
  /** What the column is called, in words alone. */
  name: string;
  /** What the menu shows for it, when that is more than its name. */
  label?: ReactNode;
  /** Whether every view shows it. */
  isAlwaysShown?: boolean;
}

/** The spreadsheets a view is exported as, by names every language shares. */
const formats = [
  { id: 'xlsx', name: 'Excel (.xlsx)' },
  { id: 'ods', name: 'OpenDocument (.ods)' },
  { id: 'csv', name: 'CSV (.csv)' },
];

interface Props {
  repositoryId: string;
  view: View & { columns: string[] };
  /** The columns every application has something for. */
  fixedColumns: ColumnChoice[];
  /** The columns of what the repository's form asks or asked for. */
  formColumns: ColumnChoice[];
  /** A reviewer keeps at least one view of a repository. */
  canDelete: boolean;
}

/** What sets up the view being shown of a repository's applications: its columns, its name, and whether it stays. */
export function ViewToolbar({ repositoryId, view, fixedColumns, formColumns, canDelete }: Props) {
  const { t } = useLingui();
  const path = `${viewsPath(repositoryId)}/${view.id}`;
  const { name } = view;

  function show(selection: Selection) {
    const all = [...fixedColumns, ...formColumns].map((column) => column.id);
    const columns = selection === 'all' ? all : all.filter((id) => selection.has(id));

    router.put(
      path,
      { columns },
      {
        preserveScroll: true,
        // The menu stays open, to show or hide another column.
        preserveState: true,
        optimistic: () => ({ view: { ...view, columns } }),
      },
    );
  }

  const item = (column: ColumnChoice) => (
    <MenuItem key={column.id} id={column.id} textValue={column.name}>
      <span className="block max-w-72 min-w-0 truncate">{column.label ?? column.name}</span>
    </MenuItem>
  );

  return (
    <Toolbar
      label={t({
        comment:
          "Accessible name of the row of controls above a repository's applications table that set up the view being shown",
        message: 'View',
      })}
    >
      <Menu
        trigger={
          <Button variant="secondary" className="gap-2">
            <Columns3 aria-hidden className="size-4" />
            <Trans comment="Button above the applications table that opens the list of its columns, to show or hide each of them">
              Columns
            </Trans>
          </Button>
        }
        selectionMode="multiple"
        selectedKeys={view.columns}
        disabledKeys={fixedColumns.filter((column) => column.isAlwaysShown).map((column) => column.id)}
        onSelectionChange={show}
      >
        <MenuSection
          title={t({
            comment:
              'Heading, in the list of the columns of the applications table, of the columns every application has: its identifier, its state, who submitted it and when',
            message: 'Application',
          })}
        >
          {fixedColumns.map(item)}
        </MenuSection>
        {formColumns.length > 0 && (
          <MenuSection
            title={t({
              comment:
                'Heading, in the list of the columns of the applications table, of the columns for what the form applicants fill in asks',
              message: 'Form',
            })}
          >
            {formColumns.map(item)}
          </MenuSection>
        )}
      </Menu>
      <Menu
        trigger={
          <Button variant="secondary" className="gap-2">
            <Download aria-hidden className="size-4" />
            <Trans comment="Button above the applications table that opens the list of the kinds of spreadsheet to download the applications as; a verb">
              Export
            </Trans>
          </Button>
        }
      >
        {formats.map((format) => (
          <MenuItem key={format.id} href={`${path}/export?format=${format.id}`} isFile>
            {format.name}
          </MenuItem>
        ))}
      </Menu>

      <div className="ml-auto flex items-center gap-1">
        <ViewNamePopover
          trigger={
            <IconButton
              label={t({
                comment:
                  'Accessible name of the button above the applications table that renames the view being shown of it',
                message: 'Rename view',
              })}
            >
              <Pencil className="size-4" />
            </IconButton>
          }
          title={t({
            comment: "Accessible name of the form that renames a view of a repository's applications table",
            message: 'Rename view',
          })}
          name={name}
          submitLabel={t({
            comment: "Button that saves the new name of a view of a repository's applications table",
            message: 'Rename',
          })}
          action={path}
          method="put"
        />
        {canDelete && (
          <ConfirmDialog
            trigger={
              <IconButton
                label={t({
                  comment:
                    'Accessible name of the button above the applications table that deletes the view being shown of it',
                  message: 'Delete view',
                })}
              >
                <Trash2 className="size-4" />
              </IconButton>
            }
            title={t`Delete this view?`}
            confirmLabel={t({
              comment: "Button that confirms a view of a repository's applications table should be deleted",
              message: 'Delete view',
            })}
            action={path}
            method="delete"
            options={{ preserveScroll: true }}
          >
            <Trans comment="{name} is what a reviewer called the view of the applications table being deleted">
              {name} will be deleted. The applications stay as they are.
            </Trans>
          </ConfirmDialog>
        )}
      </div>
    </Toolbar>
  );
}
