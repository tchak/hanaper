import { useState } from 'react';
import { describe, expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { catalogue, limits, node, ratios } from './testFixtures';
import type { SchemaIssue, SchemaNode } from './types';
import { renderInApp, slowServer } from '../../testing/app';
import Schema from '../../pages/Repositories/Schema';

const button = (name: string) => page.getByRole('button', { name });

/** Opens the page on the nodes. Returns what gives it others, as the server does once they were changed. */
async function open(initial: SchemaNode[], issues: SchemaIssue[] = []) {
  let change: (nodes: SchemaNode[]) => void = () => {};

  function Page() {
    const [nodes, setNodes] = useState(initial);
    change = setNodes;

    return (
      <Schema
        repository={{ id: 'repo', name: 'Grants', state: 'draft' }}
        organization={{ id: 'org', name: 'Council' }}
        nodes={nodes}
        kept_to_reviewers={[]}
        retypes={{}}
        published_types={{}}
        published_units={{}}
        published_options={{}}
        published_option_sets={{}}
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

describe('moving a node', () => {
  const [name, age, notes] = [node('name', 'text'), node('age', 'integer'), node('notes', 'text')];

  test('sends where it goes, one move at a time', async () => {
    const { requests } = slowServer();
    await open([name, age, notes]);

    await button('Move notes up').click();
    await button('Move name down').click();

    expect(requests).toMatchObject([
      { method: 'put', url: '/repositories/repo/nodes/notes/position', data: { parent: null, after: 'name' } },
    ]);
  });

  test('keeps the focus on its button, then on the other one once it can go no further', async () => {
    slowServer();
    const { change } = await open([name, age, notes]);

    button('Move name down').element().focus();
    await userEvent.keyboard('{Enter}');
    await expect.element(button('Move name down')).toHaveFocus();

    change([age, name, notes]);
    await expect.element(button('Move name up')).toBeEnabled();
    await expect.element(button('Move name down')).toHaveFocus();

    await userEvent.keyboard('{Enter}');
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

  test('says so when there is nowhere else for it to go', async () => {
    await open([name]);

    await button('Move name elsewhere').click();

    await expect.element(page.getByText('There is nowhere else to move it.')).toBeVisible();
  });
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

  test('is offered in what holds nothing, and only there', async () => {
    await open([node('name', 'text'), node('contact', 'section')]);

    await expect.element(add).toBeVisible();
    expect(add.elements()).toHaveLength(1);
  });

  test('is offered after each node', async () => {
    const { requests } = slowServer();
    await open([node('name', 'text'), node('age', 'integer')]);
    expect(add.elements()).toHaveLength(0);

    await button('Add an element after name').click();
    await page.getByRole('menuitem').first().click();
    await page.getByRole('textbox', { name: 'Label' }).fill('Email');
    await button('Save').click();

    await expect.poll(() => requests).toMatchObject([{ method: 'post', url: '/repositories/repo/nodes?after=name' }]);
  });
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
  await page.getByRole('tab', { name: 'Condition' }).click();

  await expect.element(page.getByText("Rule 1 can never be met. age doesn't take such an answer.")).toBeVisible();
});
