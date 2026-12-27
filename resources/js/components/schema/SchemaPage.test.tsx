import { useState } from 'react';
import { describe, expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { nodeTypes } from './nodeTypes';
import { catalogue, limits, node, ratios } from './testFixtures';
import type { SchemaIssue, SchemaNode } from './types';
import { failingServer, fakeServer, renderInApp, slowServer } from '../../testing/app';
import Schema from '../../pages/Repositories/Schema';

const button = (name: string) => page.getByRole('button', { name });
/** A tab by its title, whether or not something in it has to be corrected. */
const tab = (name: string) => page.getByRole('tab', { name: new RegExp(`^${name}( \\(to correct\\))?$`) });

/** A form of a single page that holds the nodes. */
const onPage = (nodes: SchemaNode[]) => [node('page', 'page', { children: nodes })];

/** Opens the page on a form of a single page that holds the nodes: see `openPages`. */
async function open(nodes: SchemaNode[], issues: SchemaIssue[] = []) {
  const { change } = await openPages(onPage(nodes), issues);

  return { change: (nodes: SchemaNode[]) => change(onPage(nodes)) };
}

/** Opens the page on the pages of a form. Returns what gives it others, as the server does once they were changed. */
async function openPages(initial: SchemaNode[], issues: SchemaIssue[] = []) {
  let change: (nodes: SchemaNode[]) => void = () => {};

  function Page() {
    const [nodes, setNodes] = useState(initial);
    change = setNodes;

    return (
      <Schema
        repository={{ id: 'repo', name: 'Grants', state: 'draft', on_submission: 'wait' }}
        organization={{ id: 'org', name: 'Council' }}
        nodes={nodes}
        kept_to_reviewers={[]}
        retypes={{}}
        published_types={{}}
        published_units={{}}
        published_options={{}}
        published_option_sets={{}}
        published_fills={{}}
        option_sets={{}}
        set_options={{}}
        units={ratios}
        has_history={false}
        limits={limits}
        issues={issues}
        conditions={catalogue}
      />
    );
  }

  await renderInApp(<Page />);

  return { change: (nodes: SchemaNode[]) => change(nodes) };
}

/** The requests that move a node, apart from those that load the form again. */
const moves = (requests: { method: string }[]) => requests.filter(({ method }) => method.toLowerCase() === 'put');

describe('moving a node', () => {
  const [name, age, notes] = [node('name', 'text'), node('age', 'integer'), node('notes', 'text')];

  test('sends where it goes, one move at a time', async () => {
    const { requests } = slowServer();
    await open([name, age, notes]);

    await button('Move notes up').click();
    await button('Move name down').click();

    expect(requests).toMatchObject([
      { method: 'put', url: '/repositories/repo/nodes/notes/position', data: { parent: 'page', after: 'name' } },
    ]);
  });

  test('keeps the focus on its button, then on the other one once it can go no further', async () => {
    const requests = fakeServer();
    const { change } = await open([name, age, notes]);

    button('Move name down').element().focus();
    await userEvent.keyboard('{Enter}');
    await expect.element(button('Move name down')).toHaveFocus();

    change([age, name, notes]);
    await expect.element(button('Move name up')).toBeEnabled();
    await expect.element(button('Move name down')).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect.poll(() => requests).toHaveLength(2);
    change([age, notes, name]);
    await expect.element(button('Move name up')).toHaveFocus();
  });

  test('sends the place picked from its menu, and has the focus follow it there', async () => {
    const { requests } = slowServer();
    const contact = node('contact', 'section', { children: [age] });
    const { change } = await open([name, contact]);

    await button('Move name elsewhere').click();
    await expect
      .poll(() =>
        page
          .getByRole('menuitem')
          .elements()
          .map((item) => item.textContent),
      )
      .toEqual(['At the start of 1. contactcontact', 'After ageage', 'After 1. contactcontact']);
    await page.getByRole('menuitem', { name: 'After age age' }).click();

    await expect
      .poll(() => requests)
      .toMatchObject([
        { method: 'put', url: '/repositories/repo/nodes/name/position', data: { parent: 'contact', after: 'age' } },
      ]);

    change([{ ...contact, children: [age, name] }]);
    await expect.element(button('Move name elsewhere')).toHaveFocus();
  });

  test('unfolds where it goes, for the focus to follow it there', async () => {
    slowServer();
    const address = node('address', 'section', { children: [age] });
    const contact = node('contact', 'section', { children: [address] });
    const { change } = await open([name, contact]);
    await button('Fold address').click();
    await button('Fold contact').click();

    await button('Move name elsewhere').click();
    await page.getByRole('menuitem', { name: 'After age age' }).click();
    change([{ ...contact, children: [{ ...address, children: [age, name] }] }]);

    await expect.element(button('Move name elsewhere')).toHaveFocus();
    await expect.element(button('Fold contact')).toBeVisible();
    await expect.element(button('Fold address')).toBeVisible();
  });

  test('leaves the focus where the user took it while it was on its way', async () => {
    fakeServer();
    const { change } = await open([name, age, notes]);

    button('Move age up').element().focus();
    await userEvent.keyboard('{Enter}');
    button('Properties of notes').element().focus();
    change([age, name, notes]);

    await expect.element(button('Move age up')).toBeDisabled();
    await expect.element(button('Properties of notes')).toHaveFocus();
  });

  test('leaves the focus alone once it failed, and can be tried again', async () => {
    const requests = failingServer(409);
    const { change } = await open([name, age, notes]);

    await button('Move age up').click();
    await expect.poll(() => moves(requests)).toHaveLength(1);
    await button('Move age up').click();
    await expect.poll(() => moves(requests)).toHaveLength(2);

    button('Properties of notes').element().focus();
    // Age comes first all the same, as what was ahead of it is gone.
    change([age, notes]);

    await expect.element(button('Move age up')).toBeDisabled();
    await expect.element(button('Properties of notes')).toHaveFocus();
  });

  test('stays in the editor, and says so, when the form was changed meanwhile', async () => {
    const requests = failingServer(409);
    await open([name, age, notes]);

    await button('Move age up').click();

    await expect
      .element(page.getByRole('alert'))
      .toHaveTextContent('The form was changed meanwhile, so it was loaded again. Try again if you still need to.');
    await expect.poll(() => requests.filter(({ method }) => method.toLowerCase() === 'get')).toHaveLength(1);
    await expect.element(button('Properties of age')).toBeVisible();
  });

  test('no longer says that the form was changed meanwhile once it is changed again', async () => {
    failingServer(409);
    await open([name, age, notes]);
    const changed = page.getByText(/^The form was changed meanwhile/);

    await button('Move age up').click();
    await expect.element(changed).toBeVisible();

    const requests = fakeServer();
    await button('Remove notes').click();
    await button('Remove element').click();

    await expect.poll(() => requests).toMatchObject([{ method: 'delete' }]);
    await expect.element(changed).not.toBeInTheDocument();
  });

  test('says so when there is nowhere else for it to go', async () => {
    await open([name]);

    await button('Move name elsewhere').click();

    await expect.element(page.getByText('There is nowhere else to move it.')).toBeVisible();
  });
});

test('the focus goes to what takes the place of an element that is removed', async () => {
  slowServer();
  const [name, age] = [node('name', 'text'), node('age', 'integer')];
  const { change } = await open([name, age]);

  await button('Remove name').click();
  await button('Remove element').click();
  change([age]);
  await expect.element(button('Add an element after age')).toHaveFocus();

  await button('Remove age').click();
  await button('Remove element').click();
  change([]);
  await expect.element(page.getByRole('button', { name: 'Add element', exact: true })).toHaveFocus();
});

test('a section is told its new number when another goes ahead of it', async () => {
  const [contact, project] = [node('contact', 'section'), node('project', 'section')];
  const { change } = await open([contact, project]);
  await expect.element(page.getByText('2. project')).toBeVisible();

  change([project, contact]);

  await expect.element(page.getByText('1. project')).toBeVisible();
  await expect.element(page.getByText('2. contact')).toBeVisible();
});

describe('adding a node', () => {
  const add = page.getByRole('button', { name: 'Add element', exact: true });

  test('leaves the focus on the first of what held nothing', async () => {
    fakeServer();
    const { change } = await open([]);

    add.element().focus();
    await userEvent.keyboard('{Enter}');
    await page.getByRole('menuitem').first().click();
    await page.getByRole('textbox', { name: 'Label' }).fill('name');
    await userEvent.keyboard('{Enter}');
    await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
    change([node('name', 'text')]);

    await expect.element(button('Properties of name')).toBeVisible();
    await expect.poll(() => document.activeElement).not.toBe(document.body);
  });

  test('is offered in what holds nothing, and only there', async () => {
    await open([node('name', 'text'), node('contact', 'section')]);

    await expect.element(add).toBeVisible();
    expect(add.elements()).toHaveLength(1);
  });

  test('is of a field or a notice only in a field set', async () => {
    await open([node('address', 'field_set')]);
    const section = page.getByRole('menuitem', { name: 'Section' });

    await add.click();
    await expect.element(page.getByRole('menuitem', { name: 'Notice' })).toBeVisible();
    await expect.element(section).not.toBeInTheDocument();
    await expect.element(page.getByRole('menuitem', { name: 'Field set' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');

    await button('Add an element after address').click();
    await expect.element(section).toBeVisible();
  });

  test('is offered after each node', async () => {
    const { requests } = slowServer();
    await open([node('name', 'text'), node('age', 'integer')]);
    expect(add.elements()).toHaveLength(0);

    await button('Add an element after name').click();
    await page.getByRole('menuitem').first().click();
    await page.getByRole('textbox', { name: 'Label' }).fill('Email');
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ method: 'post', url: '/repositories/repo/nodes?parent=page&after=name' }]);
  });
});

test('a field set can leave what it holds in the form when it is removed', async () => {
  const requests = fakeServer();
  await open([node('address', 'field_set', { children: [node('city', 'text')] })]);

  await button('Remove address').click();
  await expect.element(page.getByRole('radio', { name: 'Keep it in the form' })).toBeChecked();
  await button('Remove element').click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'delete', url: '/repositories/repo/nodes/address?children=lift' }]);
});

test('a change to an element leaves the others of its section as they were drawn', async () => {
  const dates = ['birth', 'arrival', 'departure', 'return'].map((id) => node(id, 'date'));
  const contact = node('contact', 'section', { children: dates });
  const { change } = await open([contact]);
  // Every card looks up the type of its node as it is drawn.
  const { date } = nodeTypes;
  const drawn = vi.fn(() => date);
  Object.defineProperty(nodeTypes, 'date', { configurable: true, get: drawn });
  onTestFinished(() => {
    Object.defineProperty(nodeTypes, 'date', { configurable: true, enumerable: true, writable: true, value: date });
  });

  change(structuredClone([{ ...contact, children: [{ ...dates[0], label: 'Date of birth' }, ...dates.slice(1)] }]));
  await expect.element(button('Properties of Date of birth')).toBeVisible();

  expect(drawn).toHaveBeenCalledOnce();
});

test('a condition follows the field it looks at, though its own node did not change', async () => {
  const age = node('age', 'integer');
  const notes = node('notes', 'text', { condition: ['>=', 'node:age', 18] });
  const { change } = await open([age, notes]);
  await expect.element(page.getByText(/^age is at least 18$/)).toBeVisible();

  change(structuredClone([{ ...age, label: 'Years', edits: 1 }, notes]));

  await expect.element(page.getByText(/^Years is at least 18$/)).toBeVisible();
});

test('an element whose condition can never be met is marked, and opens on what keeps it from being', async () => {
  const age = node('age', 'integer');
  const notes = node('notes', 'text', { condition: ['or', ['<', 'node:age', 0], ['>=', 'node:age', 18]] });
  const contradictions = [{ column: 'node:age', rules: [[0]], others: [], limited: true }];
  await open(
    [age, notes],
    [{ issue: 'rules_never_hold', id: 'notes', label: 'notes', rules: [{ place: [0], contradictions }] }],
  );

  await expect.element(page.getByText('Rule never met')).toBeVisible();
  await expect.element(page.getByText(/^1 element has a condition that can never be met/)).toBeVisible();

  await button('Properties of notes').click();
  await tab('Condition').click();

  await expect.element(page.getByText("Rule 1 can never be met. age doesn't take such an answer.")).toBeVisible();
});

test('an element with more than one thing wrong is shown', async () => {
  await open(
    [node('contact', 'section', { condition: [null, null] })],
    [
      { issue: 'empty_container', id: 'contact', label: 'contact' },
      { issue: 'incomplete_condition', id: 'contact', label: 'contact' },
    ],
  );

  await expect.element(page.getByText('Condition to complete')).toBeVisible();
});

describe('the pages of a form', () => {
  const [age, salary] = [node('age', 'integer'), node('salary', 'integer')];
  const contact = node('contact', 'page', { children: [age] });
  const work = node('work', 'page', { children: [salary] });

  test('start with one to name', async () => {
    const { requests } = slowServer();
    const { change } = await openPages([]);

    await page.getByRole('textbox', { name: 'Page label' }).fill('contact');
    await button('Add page').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ method: 'post', url: '/repositories/repo/nodes', data: { kind: 'page', label: 'contact' } }]);

    change([contact]);
    await expect.element(tab('contact')).toHaveAttribute('aria-selected', 'true');
    await expect.element(tab('contact')).toHaveFocus();
  });

  test('are shown one at a time', async () => {
    await openPages([contact, work]);
    await expect.element(button('Properties of age')).toBeVisible();

    await tab('work').click();

    await expect.element(button('Properties of salary')).toBeVisible();
    expect(button('Properties of age').elements()).toHaveLength(0);
  });

  test('take another after the last, which is then shown', async () => {
    const { requests } = slowServer();
    const { change } = await openPages([contact, work]);

    await button('Add a page').click();
    await page.getByRole('textbox', { name: 'Label' }).fill('review');
    expect(page.getByRole('switch', { name: 'For reviewers only' }).elements()).toHaveLength(0);
    await button('Save').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ method: 'post', url: '/repositories/repo/nodes?after=work', data: { kind: 'page' } }]);

    change([contact, work, node('review', 'page')]);
    await expect.element(tab('review')).toHaveAttribute('aria-selected', 'true');
  });

  test('are moved among themselves', async () => {
    const { requests } = slowServer();
    const { change } = await openPages([contact, work]);

    button('Move page contact later').element().focus();
    await userEvent.keyboard('{Enter}');

    await expect
      .poll(() => requests)
      .toMatchObject([
        { method: 'put', url: '/repositories/repo/nodes/contact/position', data: { parent: null, after: 'work' } },
      ]);

    change([work, contact]);
    await expect.element(tab('contact')).toHaveAttribute('aria-selected', 'true');
    await expect.element(button('Move page contact earlier')).toHaveFocus();
  });

  test('leave what they hold to the one ahead when they are removed', async () => {
    const { requests } = slowServer();
    const { change } = await openPages([contact, work]);

    await tab('work').click();
    await button('Remove work').click();
    await expect.element(page.getByText('Move it to contact')).toBeVisible();
    await button('Remove page').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ method: 'delete', url: '/repositories/repo/nodes/work?children=lift' }]);

    change([{ ...contact, children: [age, salary] }]);
    await expect.element(tab('contact')).toHaveAttribute('aria-selected', 'true');
  });

  test('are removed with what they were seen to hold', async () => {
    const requests = fakeServer();
    await openPages([contact, { ...work, children: [node('jobs', 'section', { children: [salary] })] }]);

    await tab('work').click();
    await button('Remove work').click();
    await page.getByText('Remove it too').click();
    await button('Remove page').click();

    await expect
      .poll(() => requests)
      .toMatchObject([{ method: 'delete', url: '/repositories/repo/nodes/work?children=remove&held=2' }]);
  });

  test('are not removed with what they hold because it was picked, then cancelled, before', async () => {
    await openPages([contact, work]);
    const lift = page.getByRole('radio', { name: 'Move it to contact' });
    await tab('work').click();

    await button('Remove work').click();
    await page.getByText('Remove it too').click();
    await expect.element(lift).not.toBeChecked();
    await button('Cancel').click();
    await button('Remove work').click();

    await expect.element(lift).toBeChecked();
  });

  test('leave the focus to the one shown in their place when they are removed, or to what names the first', async () => {
    slowServer();
    const { change } = await openPages([contact, work]);

    await tab('work').click();
    await button('Remove work').click();
    await button('Remove page').click();
    change([contact]);
    await expect.element(tab('contact')).toHaveFocus();

    await button('Remove contact').click();
    await button('Remove page').click();
    change([]);
    await expect.element(page.getByRole('textbox', { name: 'Page label' })).toHaveFocus();
  });

  test('are followed by a node that is sent to another', async () => {
    slowServer();
    const { change } = await openPages([contact, work]);

    await button('Move age elsewhere').click();
    await page.getByRole('menuitem', { name: 'After salary salary' }).click();
    change([
      { ...contact, children: [] },
      { ...work, children: [salary, age] },
    ]);

    await expect.element(tab('work')).toHaveAttribute('aria-selected', 'true');
    await expect.element(button('Move age elsewhere')).toHaveFocus();
  });

  test('are not left for a node that could not be sent to another', async () => {
    const requests = failingServer(409);
    const { change } = await openPages([contact, work]);

    await button('Move age elsewhere').click();
    await page.getByRole('menuitem', { name: 'After salary salary' }).click();
    await expect.poll(() => moves(requests)).toHaveLength(1);
    await tab('work').click();

    change([contact, { ...work, children: [{ ...salary, label: 'pay' }] }]);

    await expect.element(button('Properties of pay')).toBeVisible();
    await expect.element(tab('work')).toHaveAttribute('aria-selected', 'true');
  });

  test('come back with their sections folded as they were', async () => {
    const [address, phone] = [node('address', 'section', { children: [age] }), node('phone', 'section')];
    await openPages([node('contact', 'page', { children: [address, phone] }), work]);

    await button('Fold address').click();
    await tab('work').click();
    await tab('contact').click();

    await expect.element(button('Unfold address')).toBeVisible();
    await expect.element(button('Fold phone')).toBeVisible();
    await button('Unfold address').click();
    await expect.element(button('Properties of age')).toBeVisible();
  });

  test('depend on the pages ahead of them, and not on their own nodes', async () => {
    await openPages([contact, work]);

    await button('Properties of page contact').click();
    await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveValue('contact');
    expect(tab('Condition').elements()).toHaveLength(0);
    await button('Cancel').click();

    await tab('work').click();
    await button('Properties of page work').click();
    await tab('Condition').click();
    await page.getByText('Show it only under a condition').click();
    await page.getByRole('button', { name: /Field$/ }).click();

    await expect
      .poll(() =>
        page
          .getByRole('option')
          .elements()
          .map((option) => option.textContent),
      )
      .toEqual(['contact › age']);
  });
});

test('a link to a node opens its page', async () => {
  const address = location.href;
  history.replaceState(null, '', '?node=salary');
  onTestFinished(() => history.replaceState(null, '', address));

  await openPages([node('contact', 'page'), node('work', 'page', { children: [node('salary', 'integer')] })]);

  await expect.element(tab('work')).toHaveAttribute('aria-selected', 'true');
});
