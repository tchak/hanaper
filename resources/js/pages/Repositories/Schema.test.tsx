import { useState } from 'react';
import { describe, expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { catalogue, limits, node, ratios } from '../../components/schema/testFixtures';
import type { SchemaNode } from '../../components/schema/types';
import { renderInApp, slowServer } from '../../testing/app';
import Schema from './Schema';

const button = (name: string) => page.getByRole('button', { name });

/** Opens the page on the nodes. Returns what gives it others, as the server does once they were changed. */
async function open(initial: SchemaNode[]) {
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
        units={ratios}
        has_history={false}
        limits={limits}
        issues={[]}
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
});
