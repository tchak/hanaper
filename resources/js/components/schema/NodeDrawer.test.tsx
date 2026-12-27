import { describe, expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp, slowServer } from '../../testing/app';
import { nodesById } from './conditions';
import { type SetOptions, SetOptionsContext } from './conditionWording';
import { createFolding } from './folding';
import { NodeDrawer } from './NodeDrawer';
import type { DrawerTarget } from './nodeForm';
import { sectionNumbers } from './numbering';
import type { StagedImport } from './optionImport';
import { SchemaContext, type SchemaEditor, SchemaEditorContext } from './SchemaEditorContext';
import { catalogue, limits, node, ratios } from './testFixtures';
import type { NeverMet, NodeType, SchemaNode } from './types';

const button = (name: string | RegExp) => page.getByRole('button', { name });
const field = (name: string) => page.getByRole('textbox', { name });
/** A tab by its title, whether or not something in it has to be corrected. */
const tab = (name: string) => page.getByRole('tab', { name: new RegExp(`^${name}( \\(to correct\\))?$`) });
const toggle = (name: string) => page.getByText(name).click();

async function pick(select: RegExp, option: string) {
  await button(select).click();
  await page.getByRole('option', { name: option }).click();
}

interface DrawerProps {
  nodes: SchemaNode[];
  target: DrawerTarget | null;
  onClose: () => void;
  setOptions: SetOptions;
  neverMet: NeverMet | undefined;
  approvesOnSubmission?: boolean;
}

/** The drawer, in the editor of a schema made of the nodes. */
function Drawer({ nodes, setOptions, neverMet, approvesOnSubmission = false, ...props }: DrawerProps) {
  const editor: SchemaEditor = {
    repositoryId: 'repo',
    limits,
    isFull: false,
    approvesOnSubmission,
    add: vi.fn(),
    edit: vi.fn(),
    move: vi.fn(),
    followed: { current: null },
    folding: createFolding(),
    onHttpException: vi.fn(),
  };

  return (
    <SetOptionsContext.Provider value={setOptions}>
      <SchemaEditorContext.Provider value={editor}>
        <SchemaContext.Provider
          value={{
            nodes,
            byId: nodesById(nodes),
            numbers: sectionNumbers(nodes),
            hasConditionToComplete: () => false,
            neverMet: (node) => (node.id === neverMet?.id ? neverMet : undefined),
          }}
        >
          <NodeDrawer conditions={catalogue} units={ratios} {...props} />
        </SchemaContext.Provider>
      </SchemaEditorContext.Provider>
    </SetOptionsContext.Provider>
  );
}

/**
 * Opens the drawer on the target, in a schema made of the nodes, with what the page is told of their option sets and
 * of a condition that is never met.
 */
async function open(target: DrawerTarget, nodes: SchemaNode[] = [], setOptions: SetOptions = {}, neverMet?: NeverMet) {
  const onClose = vi.fn();

  await renderInApp(
    <Drawer nodes={nodes} target={target} onClose={onClose} setOptions={setOptions} neverMet={neverMet} />,
  );

  return { onClose };
}

/**
 * Stands for the server where the options of a choice are looked up, until the test ends: it finds those whose label
 * has what is searched, or those that are asked for by their ids, or by their value or label. Returns what it was
 * asked, as it comes.
 */
function serveOptions(options: { id: string; label: string; value?: string }[], perPage = 20): string[] {
  const asked: string[] = [];
  const fetched = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
    const { pathname, search, searchParams } = new URL(input instanceof Request ? input.url : input, location.href);
    const ids = searchParams.getAll('ids[]');
    const named = searchParams.getAll('named[]');
    const text = searchParams.get('search') ?? '';
    const found = options
      .filter(({ id, label, value }) => {
        if (ids.length > 0) return ids.includes(id);
        if (named.length > 0) return named.includes(label) || (value !== undefined && named.includes(value));

        return label.toLowerCase().includes(text.toLowerCase());
      })
      .map((option) => ({ value: null, ...option }));
    const page = Number(searchParams.get('page'));

    asked.push(pathname + search);

    // Whoever goes through the options a page at a time is told how many there are.
    return Response.json(
      page > 0
        ? { options: found.slice((page - 1) * perPage, page * perPage), total: found.length, per_page: perPage }
        : { options: found },
    );
  });
  onTestFinished(() => fetched.mockRestore());

  return asked;
}

function adding(type: NodeType, after: string | null = null): DrawerTarget {
  return { mode: 'add', type, parent: null, after, lock: null };
}

function editing(edited: SchemaNode, retypes: NodeType[] = []): DrawerTarget {
  return {
    mode: 'edit',
    node: edited,
    retypes,
    published: null,
    publishedUnit: null,
    publishedOptions: [],
    publishedFills: [],
    optionSet: null,
    lock: null,
  };
}

describe('a read-only field', () => {
  test('has no rules, and tells what fills it in', async () => {
    const requests = fakeServer();
    const region = node('region', 'text', { label: 'Region', required: true, max_length: 20 });
    await open(editing(region), [node('town', 'choice', { label: 'Town' }), region]);

    await toggle('Read-only');
    await expect.element(page.getByText('No choice fills it in yet.', { exact: false })).toBeVisible();
    await expect.element(page.getByRole('switch', { name: 'Applicants have to fill it in' })).not.toBeInTheDocument();
    await expect.element(field('Maximum length')).not.toBeInTheDocument();

    await button('Save').click();
    await expect.poll(() => requests).toMatchObject([{ data: { read_only: true, required: false, max_length: null } }]);
  });

  test('is told the choice that fills it in, and is only one for everyone', async () => {
    fakeServer();
    const region = node('region', 'text', { label: 'Region', read_only: true });
    const fills = [{ node: 'region', column: { index: 1, header: null } }];
    const town = node('town', 'choice', {
      label: 'Town',
      options: { source: 'option_set', option_set_id: 'towns', version: 1, fills },
    });
    await open(editing(region), [town, region]);

    await expect.element(page.getByText('The option picked in “Town” fills it in.')).toBeVisible();
    await toggle('For reviewers only');
    await expect.element(page.getByRole('switch', { name: 'Read-only' })).not.toBeInTheDocument();
    await expect.element(page.getByRole('switch', { name: 'Reviewers have to fill it in' })).toBeVisible();
  });
});

describe('saving', () => {
  test('adds a node at its place, then closes', async () => {
    const requests = fakeServer();
    const { onClose } = await open({ mode: 'add', type: 'text', parent: 'household', after: 'name', lock: null }, [
      node('household', 'section', { children: [node('name', 'text')] }),
    ]);

    await field('Label').fill('First name');
    await button('Save').click();

    await expect.poll(() => onClose).toHaveBeenCalledOnce();
    expect(requests).toMatchObject([
      {
        method: 'post',
        url: '/repositories/repo/nodes?parent=household&after=name',
        data: { kind: 'text', label: 'First name' },
      },
    ]);
  });

  test('holds a change to the node as it was when it was opened', async () => {
    const requests = fakeServer();
    const name = node('name', 'text', { edits: 3 });
    await open(editing(name), [name]);

    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ method: 'put', url: '/repositories/repo/nodes/name?edits=3' }]);
  });

  test('sends the node once, however many times Enter is pressed', async () => {
    const { requests, answer } = slowServer();
    const { onClose } = await open(adding('section'));

    await field('Label').fill('Household');
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('{Enter}');
    answer();

    await expect.poll(() => onClose).toHaveBeenCalledOnce();
    expect(requests).toHaveLength(1);
  });

  test('takes no change while it is saved, which would be lost', async () => {
    const { requests, answer } = slowServer({ label: 'The label is taken.' });
    const age = node('age', 'integer', { label: 'Age' });
    await open(editing(age, ['float']), [age]);

    await field('Label').fill('Agee');
    await userEvent.keyboard('{Enter}');
    await expect.element(page.getByText('Saving…')).toBeVisible();
    await expect.element(field('Label')).toHaveFocus();
    await userEvent.keyboard('{Backspace}');
    await toggle('Allow decimals');
    await expect.element(field('Label')).toHaveValue('Agee');
    await expect.element(page.getByRole('switch', { name: 'Allow decimals' })).not.toBeChecked();

    answer();
    await expect.element(page.getByText('The label is taken.')).toBeVisible();
    await field('Label').fill('Age');
    await button('Save').click();
    await expect.poll(() => requests).toMatchObject([{ data: { label: 'Agee' } }, { data: { label: 'Age' } }]);
  });

  test('stays open and says so until the server answers, then shows what it refuses', async () => {
    const { answer } = slowServer({ label: 'The label is too long.' });
    const name = node('name', 'text');
    const { onClose } = await open(editing(name), [name]);
    const status = page.getByRole('status');
    await expect.element(status).toHaveTextContent('');

    await button('Save').click();

    await expect.element(status).toHaveTextContent('Saving…');
    await expect.element(button('Cancel')).toBeDisabled();
    await userEvent.keyboard('{Escape}');
    expect(onClose).not.toHaveBeenCalled();

    answer();

    await expect.element(field('Label')).toHaveAccessibleDescription('The label is too long.');
    await expect.element(status).toHaveTextContent('');
    await userEvent.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledOnce();
  });
});

describe('what the server refuses', () => {
  const country = node('country', 'choice', {
    options: {
      source: 'inline',
      items: [
        { id: 'fr', label: 'France', value: 'same' },
        { id: 'be', label: 'Belgium', value: 'same' },
      ],
    },
  });

  test('opens the tab of the first field to correct, until it is corrected', async () => {
    fakeServer({ options: 'Two options share a value.' });
    const { onClose } = await open(editing(country), [country]);
    await expect.element(tab('General')).toHaveAttribute('aria-selected', 'true');

    await button('Save').click();

    await expect.element(tab('Options')).toHaveAttribute('aria-selected', 'true');
    await expect.element(page.getByText('Two options share a value.')).toBeVisible();
    expect(onClose).not.toHaveBeenCalled();

    await field('Value (optional)').first().fill('fr');

    await expect.element(page.getByText('Two options share a value.')).not.toBeInTheDocument();
  });

  test('is shown on its field, and stays while another tab is corrected', async () => {
    fakeServer({ label: 'The label is too long.', 'options.1.value': 'The value is taken.' });
    await open(editing(country), [country]);

    await button('Save').click();

    await expect.element(field('Label')).toHaveAccessibleDescription('The label is too long.');
    await expect.element(field('Label')).toHaveFocus();

    await tab('Options').click();
    await expect.element(field('Value (optional)').nth(1)).toHaveAccessibleDescription('The value is taken.');
    await field('Value (optional)').nth(1).fill('be');
    await expect.element(page.getByText('The value is taken.')).not.toBeInTheDocument();

    await tab('General').click();
    await expect.element(page.getByText('The label is too long.')).toBeVisible();
  });

  test('is told above the tabs when no field can correct it, and leaves the tab open', async () => {
    fakeServer({ node: 'The element has changed since.' });
    await open(editing(country), [country]);
    await tab('Options').click();

    await button('Save').click();

    await expect.element(page.getByRole('alert')).toHaveTextContent('The element has changed since.');
    await expect.element(tab('Options')).toHaveAttribute('aria-selected', 'true');
  });
});

describe('what the server refuses where no field shows it', () => {
  test('is told of the type of a published field', async () => {
    fakeServer({ kind: 'The type can no longer change that way.' });
    const age = node('age', 'integer');
    await open({ ...editing(age, ['float', 'text']), published: 'integer' } as DrawerTarget, [age]);

    await toggle('Allow decimals');
    await button('Save').click();
    await expect.element(page.getByRole('alert')).toHaveTextContent('The type can no longer change that way.');

    await toggle('Allow decimals');
    await expect.element(page.getByRole('alert')).not.toBeInTheDocument();
  });

  test('is told of the options a list was imported over, until it is discarded', async () => {
    const requests = fakeServer({ 'options.0.label': 'The label is required.', options: 'Two options share a value.' });
    fakeEndpoint('/repositories/repo/option-imports', () => ({
      data: {
        id: 'staged',
        count: 1,
        first: ['Paris'],
        replace: { kept: 0, added: 1, removed: 1 },
        add: { added: 1, skipped: 0 },
        fills: [],
      },
    }));
    await open(adding('choice'));

    // The first option is left blank, and isn't sent: the one that is refused is the second.
    await tab('Options').click();
    await button('Add option').click();
    await field('Value (optional)').nth(1).fill('FR');
    await button('Import a list').click();
    await field('Options').fill('Paris');
    await page.getByRole('button', { name: 'Import', exact: true }).click();
    await button('Save').click();

    await expect.element(page.getByText('FR: The label is required.')).toBeVisible();
    await expect.element(page.getByText('Two options share a value.')).toBeVisible();
    expect(requests).toMatchObject([{ data: { options: [{ label: '', value: 'FR' }] } }]);

    await button('Discard the list').click();

    await expect.element(field('Label').nth(1)).toBeVisible();
    await expect.element(page.getByText('The label is required.')).not.toBeInTheDocument();
  });

  test('is told of an option that is on another page of its list', async () => {
    fakeServer({ 'changed_options.0.label': 'The label is required.' });
    serveOptions(
      [
        { id: 'paris', label: 'Paris' },
        { id: 'lyon', label: 'Lyon' },
      ],
      1,
    );
    const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
    const target = { ...editing(town), optionSet: { count: 2, first: ['Paris', 'Lyon'] } };
    await open(target, [town]);

    await tab('Options').click();
    await field('Label').fill('');
    await button('Next').click();
    await expect.element(button('Remove Lyon')).toBeVisible();
    await button('Save').click();
    await expect.element(page.getByText('Paris: The label is required.')).toBeVisible();

    // Once the option is shown, its field tells it.
    await button('Previous').click();
    await expect.element(field('Label')).toHaveAccessibleDescription('The label is required.');
    await expect.element(page.getByText('Paris: The label is required.')).not.toBeInTheDocument();
  });
});

describe('the settings of a field', () => {
  test('count its bounds in the unit that is picked', async () => {
    const requests = fakeServer();
    await open(adding('integer'));

    await field('Label').fill('Height');
    await toggle('Allow decimals');
    await pick(/Unit$/, 'Metres (m)');
    await toggle('Limit the number to a range');
    await field('Minimum (optional) (m)').fill('0.07');
    await field('Maximum (optional) (m)').fill('2.5');
    await pick(/Unit$/, 'Centimetres (cm)');

    await expect.element(field('Minimum (optional) (cm)')).toHaveValue('7');
    await expect.element(field('Maximum (optional) (cm)')).toHaveValue('250');

    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { kind: 'float', unit: 'cm', min: 7, max: 250 } }]);
  });

  test('keep the bounds of a number that has to be positive from going below zero', async () => {
    const requests = fakeServer({ min: 'This is negative.' }, {});
    const balance = node('balance', 'integer', { min: -5 });
    await open(editing(balance), [balance]);

    await toggle('The number has to be positive or zero');
    await button('Save').click();

    await expect.element(field('Minimum (optional)')).toHaveAccessibleDescription('This is negative.');

    // The range is no longer wrong once the number can be negative again.
    await toggle('The number has to be positive or zero');
    await expect.element(page.getByText('This is negative.')).not.toBeInTheDocument();

    await toggle('The number has to be positive or zero');
    await field('Minimum (optional)').fill('');
    await field('Minimum (optional)').click();
    await userEvent.keyboard('-3');
    await button('Save').click();

    await expect.poll(() => requests).toHaveLength(2);
    expect(requests).toMatchObject([{ data: { positive: true, min: -5 } }, { data: { positive: true, min: 3 } }]);
  });

  test('are no longer wrong once either end of the range is corrected', async () => {
    fakeServer({ min: 'The minimum is above the maximum.' });
    const age = node('age', 'integer', { min: 20, max: 10 });
    await open(editing(age), [age]);
    await button('Save').click();
    await expect.element(page.getByText('The minimum is above the maximum.')).toBeVisible();

    await field('Maximum (optional)').fill('30');
    await userEvent.keyboard('{Tab}');

    await expect.element(page.getByText('The minimum is above the maximum.')).not.toBeInTheDocument();
  });

  test('follow the type it is given, and come back with the one it had', async () => {
    const age = node('age', 'integer', { min: 18 });
    await open(editing(age, ['text']), [age]);

    await pick(/Type$/, 'Text');

    await expect.element(field('Maximum length (optional)')).toBeVisible();
    await expect.element(field('Minimum (optional)')).not.toBeInTheDocument();

    await pick(/Type$/, 'Number');

    await expect.element(field('Minimum (optional)')).toHaveValue('18');
  });

  test('show the days of a range that had times, once it comes back through another type as a date', async () => {
    const arrival = node('arrival', 'datetime', { min: '2024-05-01T10:00:00' });
    await open(editing(arrival, ['text', 'date']), [arrival]);

    await pick(/Type$/, 'Text');
    await pick(/Type$/, 'Date');

    await expect.element(page.getByRole('spinbutton', { name: /^year, Earliest/ })).toHaveTextContent('2024');
  });
});

describe('the focus', () => {
  const score = node('score', 'integer', { audience: 'reviewers' });

  test('starts on the label, and stays on the tabs when they are gone through', async () => {
    const country = node('country', 'choice', {
      options: { source: 'inline', items: [{ id: 'fr', label: 'France', value: null }] },
    });
    await open(editing(country), [country]);
    await expect.element(field('Label')).toHaveFocus();

    await tab('Options').click();
    await userEvent.keyboard('{ArrowLeft}');

    await expect.element(field('Label')).toBeVisible();
    await expect.element(tab('General')).toHaveFocus();
  });

  test('stays on the setting that brings another tab', async () => {
    await open(adding('text', 'score'), [score]);
    await expect.element(tab('General')).not.toBeInTheDocument();

    await toggle('For reviewers only');

    await expect.element(tab('Condition')).toBeVisible();
    await expect.element(page.getByRole('switch', { name: 'For reviewers only' })).toHaveFocus();
  });
});

describe('a field the reviewers have to fill in', () => {
  const warning = page.getByRole('note');
  const openWhere = (approvesOnSubmission: boolean) =>
    renderInApp(
      <Drawer
        nodes={[]}
        target={adding('text')}
        onClose={vi.fn()}
        setOptions={{}}
        neverMet={undefined}
        approvesOnSubmission={approvesOnSubmission}
      />,
    );

  test('comes with a warning where applications are approved as they are submitted', async () => {
    await openWhere(true);
    await expect.element(page.getByRole('switch', { name: 'Applicants have to fill it in' })).toBeChecked();
    await expect.element(warning).not.toBeInTheDocument();

    await toggle('For reviewers only');
    await expect.element(page.getByRole('switch', { name: 'Reviewers have to fill it in' })).not.toBeChecked();
    await expect.element(warning).not.toBeInTheDocument();

    await toggle('Reviewers have to fill it in');
    await expect.element(warning).toBeVisible();
  });

  test('is told apart when what applicants pick can fill it in', async () => {
    const desk = node('desk', 'text', { audience: 'reviewers', required: true });
    const fills = [{ node: 'desk', column: { index: 1, header: null } }];
    const town = node('town', 'choice', {
      options: { source: 'option_set', option_set_id: 'towns', version: 1, fills },
    });
    await renderInApp(
      <Drawer
        nodes={[town, desk]}
        target={editing(desk)}
        onClose={vi.fn()}
        setOptions={{}}
        neverMet={undefined}
        approvesOnSubmission
      />,
    );

    await expect.element(warning).toMatchTextContent('One whose applicant picks no option');
  });

  test('comes without one elsewhere', async () => {
    await openWhere(false);

    await toggle('For reviewers only');
    await toggle('Reviewers have to fill it in');

    await expect.element(page.getByRole('switch', { name: 'Reviewers have to fill it in' })).toBeChecked();
    await expect.element(warning).not.toBeInTheDocument();
  });
});

describe('the options of a choice', () => {
  test('are sent in the order they were put in', async () => {
    const requests = fakeServer();
    await open(adding('choice'));

    await field('Label').fill('Country');
    await tab('Options').click();
    await field('Label').fill('France');
    for (const [index, label] of ['Belgium', 'Spain'].entries()) {
      await button('Add option').click();
      await field('Label')
        .nth(index + 1)
        .fill(label);
    }
    await button('Move option 3 up').click();
    await button('Remove option 1').click();
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ data: { options: [{ label: 'Spain' }, { label: 'Belgium' }] } }]);
  });
});

describe('the focus, among the options of a choice', () => {
  const items = ['France', 'Belgium', 'Spain'].map((label) => ({ id: label, label, value: null }));
  const country = node('country', 'choice', { options: { source: 'inline', items } });

  test('stays on the buttons of the option that is moved', async () => {
    await open(editing(country), [country]);
    await tab('Options').click();

    button('Move option 1 down').element().focus();
    await userEvent.keyboard('{Enter}');
    await expect.element(button('Move option 2 down')).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect.element(button('Move option 3 up')).toHaveFocus();
  });

  test('goes to what takes the place of the option that is removed', async () => {
    await open(editing(country), [country]);
    await tab('Options').click();

    await button('Remove option 2').click();
    await expect.element(field('Label').nth(1)).toHaveFocus();
    await expect.element(field('Label').nth(1)).toHaveValue('Spain');

    await button('Remove option 2').click();
    await expect.element(field('Label')).toHaveFocus();

    await button('Remove option 1').click();
    await expect.element(button('Add option')).toHaveFocus();
  });
});

describe('the condition of a node', () => {
  test('is only offered once a field is ahead of it', async () => {
    await open(adding('text'), [node('age', 'integer')]);

    await expect.element(field('Label')).toBeVisible();
    await expect.element(tab('Condition')).not.toBeInTheDocument();
  });

  test('gives way to the other properties once it is turned off with no field to look at', async () => {
    const name = node('name', 'text', { condition: [null, null] });
    await open(editing(name), [name]);

    await tab('Condition').click();
    await toggle('Show it only under a condition');

    await expect.element(field('Label')).toBeVisible();
  });

  test('leaves the other properties open once it can be given one again', async () => {
    const [score, name] = [
      node('score', 'integer', { audience: 'reviewers' }),
      node('name', 'text', { condition: [null, null] }),
    ];
    await open(editing(name), [score, name]);
    await tab('Condition').click();
    await toggle('Show it only under a condition');
    await expect.element(field('Label')).toBeVisible();

    await toggle('For reviewers only');

    await expect.element(tab('Condition')).toBeVisible();
    await expect.element(field('Label')).toBeVisible();
  });

  test('is sent with the field, the comparison and the value that are picked', async () => {
    const requests = fakeServer();
    await open(adding('text', 'age'), [node('age', 'integer')]);

    await field('Label').fill('Licence number');
    await tab('Condition').click();
    await toggle('Show it only under a condition');
    await expect.element(page.getByText('To complete')).toBeVisible();

    await pick(/Field$/, 'age');
    await pick(/Comparison$/, 'is at least');
    await field('Number').fill('18');
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { condition: ['>=', 'node:age', 18] } }]);
  });

  test('keeps the decimals of a number that a whole one is compared to', async () => {
    const requests = fakeServer();
    const score = node('score', 'integer');
    const notes = node('notes', 'text', { condition: ['>', 'node:score', 17.5] });
    await open(editing(notes), [score, notes]);

    await tab('Condition').click();
    await expect.element(field('Number')).toHaveValue('17.5');
    await field('Number').click();
    await userEvent.keyboard('{Tab}');
    await button('Save').click();

    await expect.poll(() => requests).toHaveLength(1);
    expect(requests[0].data).not.toHaveProperty('condition');
  });

  test('gives the focus to the rule that takes the place of the one removed', async () => {
    const age = node('age', 'integer');
    const notes = node('notes', 'text', {
      condition: ['or', ['=', 'node:age', 1], ['=', 'node:age', 2], ['=', 'node:age', 3]],
    });
    await open(editing(notes), [age, notes]);
    await tab('Condition').click();

    button('Remove rule 2').element().focus();
    await userEvent.keyboard('{Enter}');

    await expect.element(button('Remove rule 3')).not.toBeInTheDocument();
    await expect.poll(() => document.activeElement?.closest('fieldset')).not.toBeNull();
  });

  test('tells under its rules what keeps them from ever being met, until it is changed', async () => {
    const age = node('age', 'integer');
    const notes = node('notes', 'text', { condition: ['and', ['>=', 'node:age', 65], ['<', 'node:age', 18]] });
    const contradictions = [{ column: 'node:age', rules: [[0], [1]], others: [], limited: false }];
    await open(editing(notes), [age, notes], {}, { issue: 'never_shown', id: 'notes', label: 'notes', contradictions });

    await tab('Condition').click();

    const never = page.getByText('These rules can never be met: the element is never shown.');
    const told = page.getByText("Rules 1 and 2 can never be met together. age can't be all of that at once.");

    await expect.element(never).toBeVisible();
    await expect.element(told.first()).toBeVisible();
    expect(told.elements()).toHaveLength(2);

    await button('Remove rule 2').click();

    await expect.element(never).not.toBeInTheDocument();
    await expect.element(told).not.toBeInTheDocument();
  });

  test('picks among the options an option set keeps by searching them', async () => {
    const requests = fakeServer();
    const asked = serveOptions([
      { id: 'paris', label: 'Paris' },
      { id: 'lyon', label: 'Lyon' },
      { id: 'orleans', label: 'Orleans' },
    ]);
    const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
    const street = node('street', 'text', { condition: ['in', 'node:town', 'lyon', 'paris'] });

    // The page was told what one of the options the condition names is called, and asks for the other.
    await open(editing(street), [town, street], { 'towns@1': { lyon: 'Lyon' } });
    await tab('Condition').click();

    await expect.element(button(/Lyon, Paris Options$/)).toBeVisible();
    expect(asked).toContain('/repositories/repo/nodes/town/options?ids%5B%5D=paris');

    await button(/Options$/).click();
    await page.getByRole('searchbox', { name: 'Search' }).fill('orl');

    await expect.element(page.getByRole('option', { name: 'Orleans' })).toBeVisible();
    await expect.element(page.getByRole('option', { name: 'Paris' })).not.toBeInTheDocument();
    expect(asked).toContain('/repositories/repo/nodes/town/options?search=orl');

    // The options the search left out are still picked.
    await page.getByRole('option', { name: 'Orleans' }).click();
    // Once to empty the search, and once more to close the list.
    await userEvent.keyboard('{Escape}{Escape}');

    await expect.element(button(/Lyon, Paris, Orleans Options$/)).toBeVisible();
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ data: { condition: ['in', 'node:town', 'lyon', 'paris', 'orleans'] } }]);
  });
});

test('the options a rule picks from are told not to be had, until they are', async () => {
  let isOffline = true;
  const fetched = vi.spyOn(globalThis, 'fetch').mockImplementation(async () => {
    if (isOffline) throw new TypeError('Offline');

    return Response.json({ options: [{ id: 'lyon', label: 'Lyon', value: null }] });
  });
  onTestFinished(() => fetched.mockRestore());
  const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
  const street = node('street', 'text', { condition: ['in', 'node:town'] });
  await open(editing(street), [town, street]);
  await tab('Condition').click();

  await expect.poll(() => fetched.mock.settledResults.some(({ type }) => type === 'rejected')).toBe(true);
  await button(/Options$/).click();
  await expect.element(page.getByText(/^The options couldn't be loaded\./)).toBeVisible();
  await expect.element(page.getByText('No option found.')).not.toBeInTheDocument();

  isOffline = false;
  await page.getByRole('searchbox', { name: 'Search' }).fill('ly');

  await expect.element(page.getByRole('option', { name: 'Lyon' })).toBeVisible();
  await expect.element(page.getByText(/^The options couldn't be loaded\./)).not.toBeInTheDocument();
});

test('an option that is yet to be named still is once another is picked', async () => {
  const { promise: isNamed, resolve: nameIt } = Promise.withResolvers<void>();
  const fetched = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
    const url = input instanceof Request ? input.url : input;
    const isNaming = new URL(url, location.href).searchParams.has('ids[]');
    if (isNaming) await isNamed;

    return Response.json({
      options: [isNaming ? { id: 'paris', label: 'Paris', value: null } : { id: 'lyon', label: 'Lyon', value: null }],
    });
  });
  onTestFinished(() => fetched.mockRestore());
  const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
  const street = node('street', 'text', { condition: ['in', 'node:town', 'paris'] });
  await open(editing(street), [town, street]);
  await tab('Condition').click();

  await button(/… Options$/).click();
  await page.getByRole('option', { name: 'Lyon' }).click();
  await userEvent.keyboard('{Escape}');
  await expect.element(button(/…, Lyon Options$/)).toBeVisible();

  nameIt();

  await expect.element(button(/Paris, Lyon Options$/)).toBeVisible();
});

describe('importing the options of a choice', () => {
  const imports = '/repositories/repo/option-imports';
  const staged: StagedImport = {
    id: 'staged',
    count: 3,
    first: ['Paris', 'Lyon', 'Nice'],
    replace: { kept: 0, added: 3, removed: 0 },
    add: { added: 3, skipped: 0 },
    fills: [],
  };
  const importButton = () => page.getByRole('button', { name: 'Import', exact: true });

  test('reads a pasted list, which the choice takes once it is saved', async () => {
    const requests = fakeServer();
    const imported = fakeEndpoint(imports, () => ({ data: staged }));
    await open(adding('choice'));

    await field('Label').fill('Town');
    await tab('Options').click();
    await button('Import a list').click();
    await field('Options').fill('Paris\nLyon\nNice');
    await importButton().click();

    await expect.element(page.getByText(/^3 options: Paris, Lyon, Nice$/)).toBeVisible();
    expect(imported).toMatchObject([{ method: 'post', data: { text: 'Paris\nLyon\nNice', listed: [] } }]);

    await button('Save').click();

    // The option a new choice starts with was left blank, and gives way to the list.
    await expect.poll(() => requests).toMatchObject([{ data: { kind: 'choice', options: [], import: 'staged' } }]);
  });

  test('reads a file by the columns that are picked', async () => {
    fakeServer();
    const previewed = fakeEndpoint('/repositories/repo/option-import-preview', () => ({
      data: {
        columns: 2,
        rows: [
          ['Code', 'Town'],
          ['75', 'Paris'],
        ],
        types: { first: [['text'], ['text']], others: [['text', 'integer'], ['text']] },
      },
    }));
    const imported = fakeEndpoint(imports, () => ({ data: staged }));
    await open(adding('choice'));

    await tab('Options').click();
    await field('Label').fill('Lille');
    await page.getByRole('textbox', { name: /^Value/ }).fill('59');
    await button('Add option').click();
    await page.getByRole('textbox', { name: 'Label' }).nth(1).fill('Nice');
    await button('Import a list').click();
    await tab('Upload a file').click();
    await expect.element(importButton()).toBeDisabled();

    const file = new File(['Code;Town\n75;Paris\n'], 'towns.csv', { type: 'text/csv' });
    await userEvent.upload(document.querySelector('input[type="file"]') as HTMLInputElement, file);

    await expect.element(page.getByRole('cell', { name: 'Paris' })).toBeVisible();
    expect(previewed).toHaveLength(1);

    await pick(/Labels$/, 'Town');
    await pick(/Values$/, 'Code');
    await importButton().click();

    await expect.element(page.getByText(/^3 options: Paris, Lyon, Nice$/)).toBeVisible();
    expect(imported).toMatchObject([{ data: { label_column: '1', value_column: '0', has_header: '1' } }]);
    expect(imported[0].data).toHaveProperty('file');
    // Each option the form lists keeps its label with its value, which a request with a file would part.
    expect(imported[0].data).toMatchObject({
      'listed[0][label]': 'Lille',
      'listed[0][value]': '59',
      'listed[1][label]': 'Nice',
      'listed[1][value]': '',
    });
  });

  test('tells what the server refuses of the options the form lists', async () => {
    fakeServer();
    fakeEndpoint(imports, () => ({
      status: 422,
      data: { errors: { 'listed.0.label': ['The label is too long.'], node: ['The element is no longer a choice.'] } },
    }));
    await open(adding('choice'));

    await tab('Options').click();
    await field('Label').fill('Town');
    await button('Import a list').click();
    await field('Options').fill('Paris');
    await importButton().click();

    await expect.element(page.getByText('Town: The label is too long.')).toBeVisible();
    await expect.element(page.getByText('The element is no longer a choice.')).toBeVisible();
  });

  test('takes nothing of an import that was cancelled while it was under way', async () => {
    fakeServer();
    const { promise, resolve } = Promise.withResolvers<void>();
    const imported = fakeEndpoint(imports, async () => {
      await promise;

      return { data: staged };
    });
    await open(adding('choice'));

    await tab('Options').click();
    await field('Label').fill('Lille');
    await button('Import a list').click();
    await field('Options').fill('Paris');
    await importButton().click();
    await expect.poll(() => imported).toHaveLength(1);
    await page.getByRole('dialog', { name: 'Import options' }).getByRole('button', { name: 'Cancel' }).click();
    resolve();

    await new Promise((resolve) => setTimeout(resolve, 100));
    await expect.element(field('Label')).toHaveValue('Lille');
    expect(page.getByText(/^3 options/).elements()).toHaveLength(0);
  });

  test('shows the last file that was picked, whichever is read first', async () => {
    const { promise: isLate, resolve: answerFirst } = Promise.withResolvers<void>();
    const previewOf = (town: string) => ({
      data: { columns: 1, rows: [['Town'], [town]], types: { first: [['text']], others: [['text']] } },
    });
    let answered = 0;
    const previewed = fakeEndpoint('/repositories/repo/option-import-preview', async () => {
      answered += 1;
      if (answered > 1) return previewOf('Lyon');

      await isLate;

      return { status: 422, data: { errors: { file: 'The file is empty.' } } };
    });
    await open(adding('choice'));
    await tab('Options').click();
    await button('Import a list').click();
    await tab('Upload a file').click();

    const input = document.querySelector('input[type="file"]') as HTMLInputElement;
    await userEvent.upload(input, new File([''], 'empty.csv', { type: 'text/csv' }));
    await userEvent.upload(input, new File(['Town\nLyon\n'], 'towns.csv', { type: 'text/csv' }));
    await expect.element(page.getByRole('cell', { name: 'Lyon' })).toBeVisible();

    answerFirst();
    await new Promise((resolve) => setTimeout(resolve, 100));

    expect(previewed).toHaveLength(2);
    await expect.element(page.getByRole('cell', { name: 'Lyon' })).toBeVisible();
    await expect.element(page.getByText('The file is empty.')).not.toBeInTheDocument();
  });

  test('says what the server refuses of a file', async () => {
    fakeEndpoint('/repositories/repo/option-import-preview', () => ({
      status: 422,
      data: { errors: { file: ['The file is empty.'] } },
    }));
    await open(adding('choice'));
    await tab('Options').click();
    await button('Import a list').click();
    await tab('Upload a file').click();

    const input = document.querySelector('input[type="file"]') as HTMLInputElement;
    await userEvent.upload(input, new File([''], 'empty.csv', { type: 'text/csv' }));

    await expect.element(page.getByText('The file is empty.')).toBeVisible();
  });

  test('fills in the fields after the choice from the other columns of a file', async () => {
    const requests = fakeServer();
    const fills = [{ node: 'inhabitants', column: { index: 1, header: 'Population' }, unread: 2 }];
    fakeEndpoint('/repositories/repo/option-import-preview', () => ({
      data: {
        columns: 3,
        rows: [
          ['Town', 'Population', 'Mayor'],
          ['Paris', '2133111', 'A name'],
        ],
        types: { first: [['text'], ['text'], ['text']], others: [['text'], ['text', 'integer'], ['text']] },
      },
    }));
    const imported = fakeEndpoint(imports, () => ({ data: { ...staged, fills } }));
    await open(adding('choice', 'name'), [node('name', 'text'), node('inhabitants', 'integer'), node('notes', 'text')]);

    await tab('Options').click();
    await button('Import a list').click();
    await tab('Upload a file').click();
    const file = new File(['Town;Population;Mayor\n'], 'towns.csv', { type: 'text/csv' });
    await userEvent.upload(document.querySelector('input[type="file"]') as HTMLInputElement, file);

    // A column is offered the fields that take what it has, and none of those ahead of the choice.
    await button(/Mayor$/).click();
    await expect.element(page.getByRole('option', { name: 'notes' })).toBeVisible();
    await expect.element(page.getByRole('option', { name: 'inhabitants' })).not.toBeInTheDocument();
    await expect.element(page.getByRole('option', { name: 'name', exact: true })).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');

    await pick(/Population$/, 'inhabitants');
    await importButton().click();

    await expect.element(page.getByText('inhabitants, from the column “Population”')).toBeVisible();
    await expect.element(page.getByText(/^2 cells can't be read/)).toBeVisible();
    expect(imported[0].data).toMatchObject({ 'fills[0][column]': '1', 'fills[0][node]': 'inhabitants' });

    await tab('General').click();
    await field('Label').fill('Town');
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { import: 'staged' } }]);
  });

  test('no longer fills in a field once it is saved', async () => {
    const requests = fakeServer();
    serveOptions([{ id: 'paris', label: 'Paris' }]);
    const fills = [
      { node: 'inhabitants', column: { index: 1, header: 'Population' } },
      { node: 'notes', column: { index: 2, header: null } },
    ];
    const town = node('town', 'choice', {
      options: { source: 'option_set', option_set_id: 'towns', version: 1, fills },
    });
    const target = { ...editing(town), optionSet: { count: 1, first: ['Paris'] } };
    await open(target, [town, node('inhabitants', 'integer'), node('notes', 'text')]);

    await tab('Options').click();
    await expect.element(page.getByText('notes, from column 3')).toBeVisible();
    await button('Stop filling in inhabitants').click();
    await button('Stop filling in notes').click();
    await button('Keep filling in notes').click();
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { removed_fills: ['inhabitants'] } }]);
  });

  test('still fills in the other fields from the options it lists', async () => {
    const requests = fakeServer({ 'options.0.cells.notes': 'This has to be shorter.' });
    const cells = { inhabitants: '2133111', notes: 'By the river' };
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [{ id: 'paris', label: 'Paris', value: null, cells }],
        fills: [
          { node: 'inhabitants', column: { index: 1, header: 'Population' } },
          { node: 'notes', column: null },
        ],
      },
    });
    await open(editing(town), [town, node('inhabitants', 'integer'), node('notes', 'text')]);

    await tab('Options').click();
    await expect.element(page.getByText('notes', { exact: true })).toBeVisible();
    await button('Stop filling in inhabitants').click();
    await button('Add option').click();
    await field('Label').nth(1).fill('Lyon');
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([
        {
          data: {
            fills: ['notes'],
            options: [
              { id: 'paris', cells },
              { label: 'Lyon', cells: {} },
            ],
          },
        },
      ]);
    await expect.element(page.getByText('This has to be shorter.')).toBeVisible();
    await expect.element(field('notes (optional)').first()).toHaveFocus();
    await expect.element(field('notes (optional)').first()).toHaveValue('By the river');
  });

  test('fill in the fields that are picked, each with what is typed for it', async () => {
    const requests = fakeServer();
    await open(adding('choice', 'name'), [
      node('name', 'text'),
      node('inhabitants', 'integer'),
      node('coastal', 'boolean'),
      node('notes', 'text'),
    ]);
    const add = async (name: string) => {
      await button('Fill in a field').click();
      await page.getByRole('menuitem', { name }).click();
    };

    await field('Label').fill('Town');
    await tab('Options').click();
    await field('Label').fill('Brest');

    // The fields ahead of the choice aren't offered.
    await button('Fill in a field').click();
    await expect.element(page.getByRole('menuitem', { name: 'notes' })).toBeVisible();
    await expect.element(page.getByRole('menuitem', { name: 'name' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');

    await add('inhabitants');
    await add('coastal');
    await add('notes');
    await expect.element(button('Fill in a field')).not.toBeInTheDocument();

    await field('inhabitants (optional)').fill('139619');
    await pick(/^Nothing/, 'Yes');
    await field('notes (optional)').fill('By the sea');
    await button('Stop filling in notes').click();
    await expect.element(field('notes (optional)')).not.toBeInTheDocument();
    await expect.element(button('Fill in a field')).toHaveFocus();
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([
        {
          data: {
            fills: ['inhabitants', 'coastal'],
            options: [{ label: 'Brest', cells: { inhabitants: '139619', coastal: 'true' } }],
          },
        },
      ]);
  });

  test('show what a field no longer takes as it was written, to be corrected', async () => {
    const requests = fakeServer({ 'options.0.cells.inhabitants': 'This has to be a whole number.' });
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [{ id: 'paris', label: 'Paris', value: null, cells: { inhabitants: 'Two million' } }],
        fills: [{ node: 'inhabitants', column: null }],
      },
    });
    await open(editing(town), [town, node('inhabitants', 'integer')]);

    await button('Save').click();
    await expect.element(page.getByText('This has to be a whole number.')).toBeVisible();
    await expect.element(field('inhabitants (optional)')).toHaveValue('Two million');

    await field('inhabitants (optional)').fill('2133111');
    await button('Save').click();
    await expect
      .poll(() => requests.at(-1))
      .toMatchObject({ data: { options: [{ cells: { inhabitants: '2133111' } }] } });
  });

  test('fill in another choice with one of the options it lists, named by its value or else its label', async () => {
    const requests = fakeServer();
    const ward = node('ward', 'choice', {
      options: {
        source: 'inline',
        items: [
          { id: 'n', label: 'North', value: 'N' },
          { id: 's', label: 'South', value: null },
        ],
      },
    });
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [
          { id: 'paris', label: 'Paris', value: null, cells: { ward: 'N' } },
          { id: 'lyon', label: 'Lyon', value: null },
          { id: 'nice', label: 'Nice', value: null, cells: { ward: 'East' } },
        ],
        fills: [{ node: 'ward', column: null }],
      },
    });
    await open(editing(town), [town, ward]);
    await tab('Options').click();

    // The option a cell names is told by its label, and what names none as it is written.
    await expect.element(button(/^North ward$/)).toBeVisible();
    await expect.element(button(/^Nothing ward$/)).toBeVisible();
    await expect.element(field('ward (optional)')).toHaveValue('East');

    await pick(/^North ward$/, 'South');
    await pick(/^Nothing ward$/, 'North');
    await field('ward (optional)').fill('');
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([
        {
          data: {
            options: [
              { id: 'paris', cells: { ward: 'South' } },
              { id: 'lyon', cells: { ward: 'N' } },
              { id: 'nice', cells: {} },
            ],
          },
        },
      ]);
  });

  test('fill in another choice with an option that is searched among those an option set keeps', async () => {
    const requests = fakeServer({ 'options.1.cells.ward': 'This has to be the value or the label of an option.' });
    const asked = serveOptions([
      { id: 'n', label: 'North', value: 'N' },
      { id: 's', label: 'South' },
      { id: 'w', label: 'West' },
    ]);
    const ward = node('ward', 'choice', { options: { source: 'option_set', option_set_id: 'wards', version: 1 } });
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [
          { id: 'paris', label: 'Paris', value: null, cells: { ward: 'N' } },
          { id: 'nice', label: 'Nice', value: null, cells: { ward: 'East' } },
        ],
        fills: [{ node: 'ward', column: null }],
      },
    });
    await open(editing(town), [town, ward]);
    await tab('Options').click();

    // The page asks what the option a cell names is called. What names none is told as it is written.
    await expect.element(button(/^North ward/)).toBeVisible();
    await expect.element(button(/^East ward/)).toBeVisible();
    expect(asked).toContain('/repositories/repo/nodes/ward/options?named%5B%5D=N');

    await button(/^North ward/).click();
    await page.getByRole('searchbox', { name: 'Search' }).fill('ou');
    await expect.element(page.getByRole('option', { name: 'North' })).not.toBeInTheDocument();
    await page.getByRole('option', { name: 'South' }).click();
    expect(asked).toContain('/repositories/repo/nodes/ward/options?search=ou');
    await expect.element(button(/^South ward/)).toBeVisible();

    await button('Save').click();
    await expect
      .poll(() => requests)
      .toMatchObject([{ data: { options: [{ cells: { ward: 'South' } }, { cells: { ward: 'East' } }] } }]);
    await expect.element(page.getByText('This has to be the value or the label of an option.')).toBeVisible();

    // Nothing is among the options until something is searched.
    await button(/^East ward/).click();
    await page.getByRole('option', { name: 'Nothing' }).click();
    await button('Save').click();
    await expect
      .poll(() => requests.at(-1))
      .toMatchObject({ data: { options: [{ cells: { ward: 'South' } }, { cells: {} }] } });
  });

  test('ask what an option is called whatever names it, as what every object has does', async () => {
    fakeServer();
    const asked = serveOptions([{ id: 't', label: 'Text', value: 'toString' }]);
    const ward = node('ward', 'choice', { options: { source: 'option_set', option_set_id: 'wards', version: 1 } });
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [{ id: 'paris', label: 'Paris', value: null, cells: { ward: 'toString' } }],
        fills: [{ node: 'ward', column: null }],
      },
    });
    await open(editing(town), [town, ward]);
    await tab('Options').click();

    await expect.element(button(/^Text ward/)).toBeVisible();
    expect(asked).toContain('/repositories/repo/nodes/ward/options?named%5B%5D=toString');
  });

  test('tells that a field can no longer be filled in, until it is given up', async () => {
    fakeServer({ fills: 'One of the fields comes before the choice.' });
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [{ id: 'paris', label: 'Paris', value: null }],
        fills: [{ node: 'notes', column: null }],
      },
    });
    await open(editing(town), [node('notes', 'text'), town]);

    await button('Save').click();
    const refusal = page.getByText('One of the fields comes before the choice.');
    await expect.element(refusal).toBeVisible();

    await button('Stop filling in notes').click();
    await expect.element(refusal).not.toBeInTheDocument();
  });

  test('shows what a node that was a choice goes back to filling in', async () => {
    const requests = fakeServer();
    serveOptions([{ id: 'paris', label: 'Paris' }]);
    const town = node('town', 'text');
    const target = {
      ...editing(town, ['choice']),
      published: 'choice' as const,
      publishedFills: [{ node: 'notes', column: { index: 2, header: null } }],
      optionSet: { count: 1, first: ['Paris'] },
    };
    await open(target, [town, node('notes', 'text')]);

    await toggle('Turn it into a text field');
    await tab('Options').click();
    await button('Stop filling in notes').click();
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { kind: 'choice', removed_fills: ['notes'] } }]);
  });

  test('tells of every line the server refuses, and stays open', async () => {
    fakeServer();
    fakeEndpoint(imports, () => ({
      status: 422,
      data: { errors: { text: ['Lines 1 and 2 have the same label, `Paris`.', 'Line 3 has a value and no label.'] } },
    }));
    await open(adding('choice'));

    await tab('Options').click();
    await button('Import a list').click();
    await field('Options').fill('Paris\nParis');
    await importButton().click();

    await expect.element(page.getByText('Lines 1 and 2 have the same label, `Paris`.')).toBeVisible();
    await expect.element(page.getByText('Line 3 has a value and no label.')).toBeVisible();
  });

  test('is told apart from the options the choice has, which it replaces or adds to', async () => {
    const requests = fakeServer();
    const imported = fakeEndpoint(imports, () => ({
      data: { ...staged, replace: { kept: 1, added: 2, removed: 1 }, add: { added: 2, skipped: 1 } },
    }));
    const town = node('town', 'choice', {
      options: {
        source: 'inline',
        items: [
          { id: 'paris', label: 'Paris', value: '75' },
          { id: 'lille', label: 'Lille', value: null },
        ],
      },
    });
    await open(editing(town), [town]);

    await tab('Options').click();
    await button('Import a list').click();
    await field('Options').fill('Paris\nLyon\nNice');
    await importButton().click();

    await expect.element(page.getByText(/^1 option stays · 2 are added · 1 is removed$/)).toBeVisible();
    expect(imported).toMatchObject([
      {
        data: {
          node: 'town',
          listed: [
            { label: 'Paris', value: '75' },
            { label: 'Lille', value: '' },
          ],
        },
      },
    ]);

    await page.getByRole('radio', { name: /^Add to the options/ }).click({ force: true });
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { import: 'staged', import_mode: 'add' } }]);
    expect(requests[0].data).toMatchObject({ options: [{ id: 'paris' }, { id: 'lille' }] });
  });

  test('changes the options an option set keeps, which the choice lists none of', async () => {
    const requests = fakeServer();
    const imported = fakeEndpoint(imports, () => ({ data: staged }));
    const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
    const target = { ...editing(town), optionSet: { count: 34_970, first: ['Paris', 'Lyon', 'Nice'] } };
    await open(target, [town]);

    await tab('Options').click();
    await expect.element(page.getByText(/^34,970 options: Paris, Lyon, Nice…$/)).toBeVisible();
    await expect.element(button('Add option')).not.toBeInTheDocument();

    await button('Import a list').click();
    await field('Options').fill('Paris');
    await importButton().click();
    await expect.element(button('Discard the list')).toBeVisible();

    expect(imported).toMatchObject([{ data: { node: 'town' } }]);
    expect(imported[0].data).not.toHaveProperty('listed');

    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ data: { import: 'staged' } }]);
    expect(requests[0].data).not.toHaveProperty('options');
  });

  test('says so when the options of an option set are not to be had, until they are', async () => {
    const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
    const fetched = vi.spyOn(globalThis, 'fetch').mockRejectedValueOnce(new TypeError('Offline'));
    onTestFinished(() => fetched.mockRestore());
    fetched.mockResolvedValue(
      Response.json({ options: [{ id: 'paris', label: 'Paris', value: null }], total: 1, per_page: 20 }),
    );
    const target = { ...editing(town), optionSet: { count: 1, first: ['Paris'] } };
    await open(target, [town]);

    await tab('Options').click();

    await expect.element(page.getByText(/^The options couldn't be loaded\./)).toBeVisible();
    await expect.element(page.getByText('Loading the options…')).not.toBeInTheDocument();

    await page.getByRole('searchbox', { name: 'Search the options' }).fill('par');

    await expect.element(button('Remove Paris')).toBeVisible();
    await expect.element(page.getByText(/^The options couldn't be loaded\./)).not.toBeInTheDocument();
  });

  test('changes and removes the options of an option set one at a time, once it is saved', async () => {
    const requests = fakeServer(
      { 'changed_options.0.label': 'The label is too long.', options: 'Two options share the label `Paname`.' },
      {},
    );
    const asked = serveOptions(
      [
        { id: 'paris', label: 'Paris' },
        { id: 'lyon', label: 'Lyon' },
        { id: 'orleans', label: 'Orleans' },
      ],
      2,
    );
    const town = node('town', 'choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } });
    const target = { ...editing(town), optionSet: { count: 3, first: ['Paris', 'Lyon', 'Orleans'] } };
    await open(target, [town]);
    await tab('Options').click();

    // The options come a page at a time.
    await expect.element(page.getByText(/^Page 1 of 2$/)).toBeVisible();
    await expect.element(button('Remove Orleans')).not.toBeInTheDocument();
    await button('Remove Lyon').click();
    await button('Next').click();
    await expect.element(button('Remove Orleans')).toBeVisible();
    expect(asked).toContain('/repositories/repo/nodes/town/options?page=2&search=');

    // Searching goes back to the first page of what is found, and Enter doesn't save the element.
    await page.getByRole('searchbox', { name: 'Search the options' }).fill('par');
    await userEvent.keyboard('{Enter}');
    await expect.element(button('Remove Paris')).toBeVisible();
    await expect.element(button('Remove Orleans')).not.toBeInTheDocument();
    expect(asked).toContain('/repositories/repo/nodes/town/options?page=1&search=par');
    expect(requests).toEqual([]);

    await field('Label').fill('Paname');
    await expect.element(page.getByText(/^1 option changed · 1 removed\./)).toBeVisible();
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([
        {
          data: { changed_options: [{ id: 'paris', label: 'Paname', value: '' }], removed_options: ['lyon'] },
        },
      ]);
    expect(requests[0].data).not.toHaveProperty('options');

    // What the server refuses is shown with the options, and under the field of the one it is about.
    await expect.element(page.getByText('The label is too long.')).toBeVisible();
    await expect.element(page.getByText('Two options share the label `Paname`.')).toBeVisible();

    // An option that is written back as it was, and one that is kept after all, are left alone.
    await field('Label').fill('Paris');
    await expect.element(page.getByText('Two options share the label `Paname`.')).not.toBeInTheDocument();
    await page.getByRole('searchbox', { name: 'Search the options' }).fill('lyo');
    await button('Keep Lyon').click();
    await expect.element(button('Discard the changes')).not.toBeInTheDocument();
    await button('Save').click();

    await expect.poll(() => requests).toHaveLength(2);
    expect(requests[1].data).not.toHaveProperty('changed_options');
    expect(requests[1].data).not.toHaveProperty('removed_options');
  });
});
