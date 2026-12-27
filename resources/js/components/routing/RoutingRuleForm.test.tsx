import { describe, expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import type { ConditionCatalogue } from '../schema/conditions';
import { catalogue, node } from '../schema/testFixtures';
import type { SchemaNode } from '../schema/types';
import { RoutingRuleForm, type RoutingRuleFormProps } from './RoutingRuleForm';

const button = (name: string | RegExp) => page.getByRole('button', { name });

const nodes = [
  node('identity', 'page', {
    children: [
      node('name', 'text'),
      node('age', 'integer'),
      node('arrival', 'date'),
      node('country', 'choice', {
        options: { source: 'option_set', option_set_id: 'countries', version: 2 } as SchemaNode['options'],
      }),
    ],
  }),
];

function open(props: Partial<RoutingRuleFormProps> = {}) {
  return renderInApp(
    <RoutingRuleForm
      repositoryId="repo"
      team={{ id: 'juniors', name: 'Juniors' }}
      condition={null}
      issue={null}
      nodes={nodes}
      sources={['age', 'country']}
      conditions={catalogue}
      set_options={{}}
      decimals={3}
      {...props}
    />,
  );
}

async function pick(select: RegExp, option: string) {
  await button(select).click();
  await page.getByRole('option', { name: option }).click();
}

describe('saving', () => {
  test('sends the condition as it is written', async () => {
    const requests = fakeServer();
    await open();

    await pick(/Field$/, 'identity › age');
    await pick(/Comparison$/, 'is less than');
    await page.getByRole('textbox', { name: 'Number' }).fill('30');
    await button('Save condition').click();

    await expect
      .poll(() => requests)
      .toEqual([
        {
          method: 'put',
          url: '/repositories/repo/teams/juniors/routing-rule',
          data: { condition: ['<', 'node:age', 30] },
        },
      ]);
  });

  test('offers the fields the server names, and no other', async () => {
    await open();

    await button(/Field$/).click();

    await expect.element(page.getByRole('option', { name: 'identity › age' })).toBeVisible();
    await expect.element(page.getByRole('option', { name: 'identity › name' })).not.toBeInTheDocument();
  });

  test('tells what is refused of a rule under it, until it is changed', async () => {
    fakeServer({ 'condition.0': 'No application can meet this rule.' });
    await open({ condition: ['<', 'node:age', 30] });

    await button('Save condition').click();
    const refusal = page.getByText('No application can meet this rule.');
    await expect.element(refusal).toBeVisible();

    await pick(/Comparison$/, 'is more than');
    await expect.element(refusal).not.toBeInTheDocument();
  });
});

test('looks the options of a choice up in the form that applications are answering', async () => {
  const asked: string[] = [];
  const fetched = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
    asked.push(String(input instanceof Request ? input.url : input).replace(location.origin, ''));

    return Response.json({ options: [{ id: 'fr', label: 'France', value: null }] });
  });
  onTestFinished(() => fetched.mockRestore());
  await open({ condition: ['=', 'node:country', 'fr'] });

  await expect
    .poll(() => asked)
    .toEqual(
      expect.arrayContaining([
        '/repositories/repo/nodes/country/options?active=true&search=',
        '/repositories/repo/nodes/country/options?active=true&ids%5B%5D=fr',
      ]),
    );
});

test('says why there is nothing to send applications by', async () => {
  await open({ sources: [] });

  await expect.element(page.getByText(/The form has no field to send applications to a team by/)).toBeVisible();
  await expect.element(button('Save condition')).not.toBeInTheDocument();
});

test('keeps a condition on a field that is gone at hand', async () => {
  await open({ condition: ['<', 'node:name', 30], sources: ['age'], issue: { issue: 'broken' } });

  await expect
    .element(page.getByText("Applications can't be sent to a team by the answer to this field."))
    .toBeVisible();
});

describe('a date that its field no longer takes', () => {
  const conditions: ConditionCatalogue = {
    ...catalogue,
    fields: [...catalogue.fields, { type: 'date', value_type: 'date', operators: ['=', '<', '>'] }],
  };
  const day = page.getByRole('spinbutton', { name: /^day/ });

  test.each(['paris', '2024-05-10T14:30'])('leaves the date to be picked again in place of %s', async (kept) => {
    await open({
      condition: ['=', 'node:arrival', kept],
      sources: ['arrival'],
      conditions,
      issue: { issue: 'broken' },
    });

    await expect.element(day).toHaveTextContent('dd');
  });

  test('shows the date that it does take', async () => {
    await open({ condition: ['=', 'node:arrival', '2024-05-10'], sources: ['arrival'], conditions });

    await expect.element(day).toHaveTextContent('10');
  });
});
