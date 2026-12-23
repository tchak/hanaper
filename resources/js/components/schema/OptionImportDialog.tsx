import { useHttp } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { useEffect, useRef, useState } from 'react';

import { Button } from '../Button';
import { Dialog } from '../Dialog';
import { FileField } from '../FileField';
import { Select } from '../Select';
import { muted } from '../styles';
import { Switch } from '../Switch';
import { Tab, TabList, TabPanel, Tabs } from '../Tabs';
import { TextField } from '../TextField';
import { fillFields, type FillTarget, heldFills, type PickedFills, targetsFor } from './fills';
import {
  columnsOf,
  type FileColumn,
  type FilePreview,
  listedFields,
  type ListedOption,
  type StagedImport,
} from './optionImport';
import { OptionRefusals } from './OptionRefusals';
import { useSchemaEditor } from './SchemaEditorContext';
import { refusalsAt } from './setEdits';

interface Props {
  /** The choice that takes the options, when it is one of the form already. */
  nodeId: string | null;
  /** The options its form lists, when it lists any: what the imported ones are told apart from. */
  listed: ListedOption[] | null;
  /** The fields that picking an option can fill in, for a choice that takes one option. */
  fillTargets: FillTarget[] | null;
  onImport: (staged: StagedImport) => void;
}

/** Where the options to import come from: a list that is typed or pasted, or a file. */
type Source = 'text' | 'file';

/** What the server refuses of a request, by the field it is about: every message, or the first. */
type Refusals = Record<string, string | string[] | undefined>;

/**
 * Imports the options of a choice from a list, a label to a line, or from a file, where a column has the labels and
 * another may have the values, and more of them what picking an option fills in other fields with. The server reads them and keeps them: the choice takes them when it is saved.
 */
export function OptionImportDialog(props: Props) {
  const { t } = useLingui();

  return (
    <Dialog
      trigger={
        <Button variant="secondary" className="self-start">
          <Trans comment="Button that opens the dialog where the options of a choice field are imported from a list or a file">
            Import a list
          </Trans>
        </Button>
      }
      title={t({
        comment: 'Title of the dialog where the options of a choice field are imported from a list or a file',
        message: 'Import options',
      })}
    >
      {(close) => <OptionImport {...props} onClose={close} />}
    </Dialog>
  );
}

function OptionImport({ nodeId, listed, fillTargets, onImport, onClose }: Props & { onClose: () => void }) {
  const { t } = useLingui();
  const { repositoryId } = useSchemaEditor();
  const [source, setSource] = useState<Source>('text');
  const [text, setText] = useState('');
  const [file, setFile] = useState<File | null>(null);
  const [preview, setPreview] = useState<FilePreview | null>(null);
  const [hasHeader, setHasHeader] = useState(true);
  const [labelColumn, setLabelColumn] = useState(0);
  const [valueColumn, setValueColumn] = useState<number | null>(null);
  const [picked, setPicked] = useState<PickedFills>({});
  // What went wrong that the server didn't say, as when the file is too large for it to take.
  const [hasFailed, setFailed] = useState(false);
  // What the server refuses of the file that was picked last, whose answer may come ahead of that to another.
  const [unread, setUnread] = useState<Refusals>({});
  const lastPicked = useRef<File | null>(null);
  // Not once the dialog is closed, which may be while the options are being read.
  const isOpen = useRef(false);
  const reading = useHttp<Record<string, never>, FilePreview>();
  const importing = useHttp<Record<string, never>, StagedImport>();
  const refusals: Refusals = { ...unread, ...importing.errors };
  const refusedOptions = (listed ?? []).flatMap(({ label, value }, place) =>
    refusalsAt(`listed.${place}`, firstOf(refusals)).map((message) => ({ label: label || value, message })),
  );
  const columns = preview ? columnsOf(preview, hasHeader) : [];
  const columnName = (index: number, header: string | null) => {
    const number = index + 1;

    return (
      header ??
      t({
        comment: "What a column of an imported file is called when the file doesn't name it; {number} is its place",
        message: `Column ${number}`,
      })
    );
  };
  const columnOptions = columns.map(({ index, header }) => ({ id: String(index), name: columnName(index, header) }));
  const otherColumns = columns.filter(({ index }) => index !== labelColumn && index !== valueColumn);
  const fills = heldFills(otherColumns, fillTargets ?? [], picked);
  const isReady = source === 'text' ? text.trim() !== '' : preview !== null;

  useEffect(() => {
    isOpen.current = true;

    return () => {
      isOpen.current = false;
    };
  }, []);

  async function read(picked: File) {
    lastPicked.current = picked;
    setFile(picked);
    setPreview(null);
    setUnread({});
    setLabelColumn(0);
    setValueColumn(null);
    setPicked({});
    setFailed(false);
    importing.clearErrors();
    reading.transform(() => ({ file: picked }));

    let answer: FilePreview | undefined;
    let refused: Refusals = {};
    let failed = false;

    try {
      // Refused, it has no answer, and says why under the file.
      answer = await reading.post(`/repositories/${repositoryId}/option-import-preview`, {
        onError: (errors) => {
          refused = errors;
        },
      });
    } catch {
      failed = true;
    }

    // Another file was picked meanwhile, which this says nothing of.
    if (lastPicked.current !== picked) return;

    setPreview(answer ?? null);
    setUnread(refused);
    setFailed(failed);
  }

  async function submit() {
    const pasted = { text, ...(nodeId ? { node: nodeId } : {}), ...(listed ? { listed } : {}) };
    const uploaded = {
      file,
      label_column: labelColumn,
      ...(valueColumn === null ? {} : { value_column: valueColumn }),
      has_header: hasHeader,
      ...fillFields(fills),
      // A form that lists no option sends none: it names its choice only when the choice has options it doesn't list.
      ...(listed ? listedFields(listed) : nodeId ? { node: nodeId } : {}),
    };

    setFailed(false);
    importing.transform(() => (source === 'text' ? pasted : uploaded));

    try {
      const staged = await importing.withAllErrors().post(`/repositories/${repositoryId}/option-imports`);

      // A file that was picked meanwhile is the one to import.
      if (staged && isOpen.current && lastPicked.current === file) {
        onImport(staged);
        onClose();
      }
    } catch {
      setFailed(true);
    }
  }

  return (
    <>
      <Tabs selectedKey={source} onSelectionChange={(key) => setSource(key as Source)}>
        <TabList
          label={t({
            comment: 'Accessible name of the tabs for where the imported options of a choice field come from',
            message: 'Source',
          })}
        >
          <Tab id="text">
            <Trans comment="Tab of the dialog that imports the options of a choice field, for typing or pasting them">
              Paste a list
            </Trans>
          </Tab>
          <Tab id="file">
            <Trans comment="Tab of the dialog that imports the options of a choice field, for reading them from a file">
              Upload a file
            </Trans>
          </Tab>
        </TabList>
        <TabPanel id="text">
          <TextField
            multiline
            isRequired
            label={t({
              comment: 'Label of the field where the options of a choice field are typed or pasted, one to a line',
              message: 'Options',
            })}
            description={t`One option to a line.`}
            value={text}
            onChange={setText}
          />
          <Messages messages={refusals.text} />
        </TabPanel>
        <TabPanel id="file">
          <FileField
            label={t({
              comment: 'Button that picks the file the options of a choice field are imported from',
              message: 'Choose a file',
            })}
            description={t`A CSV, Excel (.xlsx) or OpenDocument (.ods) file of 5 MB at most. The first sheet of a spreadsheet is read.`}
            value={file}
            onChange={read}
            accept={[
              '.csv',
              '.tsv',
              '.txt',
              '.xlsx',
              '.ods',
              'text/csv',
              'text/plain',
              'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
              'application/vnd.oasis.opendocument.spreadsheet',
            ]}
          />
          {preview && (
            <>
              <Switch isSelected={hasHeader} onChange={setHasHeader}>
                <Trans comment="Setting of the import of a file: its first row holds the names of its columns, not an option">
                  The first row names the columns
                </Trans>
              </Switch>
              <div className="grid grid-cols-2 gap-3">
                <Select
                  label={t({
                    context: 'column',
                    comment: 'Label of the field for the column of an imported file that has the labels of the options',
                    message: 'Labels',
                  })}
                  selectedKey={String(labelColumn)}
                  onSelectionChange={(key) => setLabelColumn(Number(key))}
                  options={columnOptions}
                />
                <Select
                  label={t({
                    comment:
                      'Label of the field for the column of an imported file that has the values of the options, what they are known by outside the form, such as a code',
                    message: 'Values',
                  })}
                  selectedKey={valueColumn === null ? 'none' : String(valueColumn)}
                  onSelectionChange={(key) => setValueColumn(key === 'none' ? null : Number(key))}
                  options={[
                    {
                      id: 'none',
                      name: t({
                        comment: 'Choice of the column that has the values of imported options: the file has none',
                        message: 'None',
                      }),
                    },
                    ...columnOptions,
                  ]}
                />
              </div>
              {fillTargets !== null && otherColumns.length > 0 && (
                <FillPicker
                  columns={otherColumns}
                  nameOf={columnName}
                  targets={fillTargets}
                  picked={fills}
                  onChange={setPicked}
                />
              )}
              <Messages messages={refusals.fills} />
              <div className="overflow-x-auto rounded-box border border-line">
                <table className="w-full text-left text-sm">
                  <caption className="sr-only">
                    <Trans comment="Accessible name of the table that shows the first rows of a file to import">
                      First rows of the file
                    </Trans>
                  </caption>
                  <thead>
                    <tr className="border-b border-line text-fg-muted">
                      {columns.map(({ index, header }) => (
                        <th key={index} scope="col" className="px-3 py-1.5 font-medium whitespace-nowrap">
                          {columnName(index, header)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {(columns[0]?.cells ?? []).map((_, row) => (
                      <tr key={row} className="border-b border-line last:border-0">
                        {columns.map(({ index, cells }) => (
                          <td key={index} className="px-3 py-1.5 whitespace-nowrap">
                            {cells[row]}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
          <Messages messages={refusals.file} />
        </TabPanel>
      </Tabs>
      <OptionRefusals refusals={refusedOptions} />
      <Messages messages={withoutField(refusals)} />
      {hasFailed && (
        <p role="alert" className="text-sm text-error">
          <Trans>The list couldn't be read. Check that the file isn't too large, then try again.</Trans>
        </p>
      )}
      <div className="flex justify-end gap-3">
        <Button variant="secondary" onPress={onClose}>
          <Trans comment="Button that closes the dialog that imports the options of a choice field without importing any">
            Cancel
          </Trans>
        </Button>
        <Button onPress={submit} isDisabled={!isReady} isPending={importing.processing || reading.processing}>
          <Trans comment="Button that reads the options of a choice field from the list or the file that was given">
            Import
          </Trans>
        </Button>
      </div>
    </>
  );
}

interface FillPickerProps {
  /** The columns that have neither the labels nor the values. */
  columns: FileColumn[];
  nameOf: (index: number, header: string | null) => string;
  targets: FillTarget[];
  picked: PickedFills;
  onChange: (picked: PickedFills) => void;
}

/** Picks the fields that the other columns of a file fill in, once an option is picked. */
function FillPicker({ columns, nameOf, targets, picked, onChange }: FillPickerProps) {
  const { t } = useLingui();
  const none = {
    id: 'none',
    name: t({
      comment: 'Choice of the field of a form that a column of an imported file fills in: it fills in none',
      message: 'No field',
    }),
  };

  function pick(column: number, node: string) {
    const { [column]: _former, ...others } = picked;

    onChange(node === none.id ? others : { ...others, [column]: node });
  }

  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-1 text-sm font-medium text-fg">
        <Trans comment="Heading above the columns of an imported file, each with the field of the form it fills in">
          Fill in other fields
        </Trans>
      </legend>
      <p className={muted}>
        {targets.length > 0 ? (
          <Trans>
            Picking an option fills in these fields with what its row has. Only the fields that take what a column has
            are offered, and cells that can't be read are ignored.
          </Trans>
        ) : (
          <Trans>
            The other columns can fill in the fields that come after this one. Add those fields to the form first.
          </Trans>
        )}
      </p>
      {targets.length > 0 && (
        <div className="grid grid-cols-2 gap-3">
          {columns.map((column) => (
            <Select
              key={column.index}
              label={nameOf(column.index, column.header)}
              selectedKey={picked[column.index] ?? none.id}
              onSelectionChange={(key) => pick(column.index, String(key))}
              options={[
                none,
                ...targetsFor(column, targets, picked).map(({ node, path }) => ({
                  id: node.id,
                  name: [...path, node.label].join(' › '),
                })),
              ]}
            />
          ))}
        </div>
      )}
    </fieldset>
  );
}

/** The first thing the server refuses of each field. */
function firstOf(refusals: Refusals): Record<string, string> {
  return Object.fromEntries(
    Object.entries(refusals).flatMap(([field, messages]) => {
      const [first] = [messages ?? []].flat();

      return first === undefined ? [] : [[field, first]];
    }),
  );
}

/** What the server refuses that is told neither under a field nor of an option the form lists. */
function withoutField(refusals: Refusals): string[] {
  return Object.entries(refusals)
    .filter(([field]) => !['text', 'file', 'fills'].includes(field) && !field.startsWith('listed.'))
    .flatMap(([, messages]) => messages ?? []);
}

/** What the server refuses of a list or of a file: each line that has something wrong is told of. */
function Messages({ messages }: { messages: string | string[] | undefined }) {
  const all = messages === undefined ? [] : [messages].flat();

  if (all.length === 0) return null;

  return (
    <ul role="alert" className="flex flex-col gap-1 text-sm text-error">
      {all.map((message) => (
        <li key={message}>{message}</li>
      ))}
    </ul>
  );
}
