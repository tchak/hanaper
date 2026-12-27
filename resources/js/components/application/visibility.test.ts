import { describe, expect, test } from 'vite-plus/test';

import vectors from '../../../../tests/fixtures/conditions.json';
import type { Condition, SchemaNode } from '../schema/types';
import type { Answers } from './answers';
import { conditionHolds, hiddenBy, operators, placed, withReadOnly } from './visibility';

interface Vector {
  name: string;
  condition: Condition;
  cases: { values: Record<string, string | number | boolean | string[]>; holds: boolean }[];
}

/** The nodes as the server sends them: with the children of every one, if only none. */
function complete(nodes: Partial<SchemaNode>[]): SchemaNode[] {
  return nodes.map((node) => ({ ...node, children: complete(node.children ?? []) }) as SchemaNode);
}

describe('a condition', () => {
  const fields = new Map(
    placed(complete(vectors.schema.nodes as Partial<SchemaNode>[])).map(({ node }) => [node.id, node]),
  );

  for (const vector of vectors.evaluate as unknown as Vector[]) {
    test(vector.name, () => {
      for (const { values, holds } of vector.cases) {
        expect(
          conditionHolds(
            vector.condition,
            (id) => fields.get(id),
            (id) => values[id] ?? null,
          ),
          JSON.stringify(values),
        ).toBe(holds);
      }
    });
  }

  test('takes the operators the server gives the answers of each type of field', () => {
    expect(operators).toEqual(vectors.operators);
  });

  test('that is in the making hides nothing', () => {
    expect(
      conditionHolds(
        [null, 'node:age'],
        (id) => fields.get(id),
        () => null,
      ),
    ).toBe(true);
    expect(
      conditionHolds(
        ['=', 'node:age'],
        (id) => fields.get(id),
        () => null,
      ),
    ).toBe(true);
    expect(
      conditionHolds(
        ['=', 'node:gone', 1],
        (id) => fields.get(id),
        () => null,
      ),
    ).toBe(true);
  });
});

function field(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return {
    id,
    type,
    label: id,
    description: null,
    audience: 'everyone',
    edits: 0,
    children: [],
    ...extra,
  };
}

const answers = (values: Answers['values'], rows: Answers['rows'] = {}): Answers => ({ values, rows });

describe('the nodes the answers hide', () => {
  const member = field('member', 'boolean');
  const why = field('why', 'text', { condition: ['=', 'node:member', false] });
  const household = field('household', 'section', {
    condition: ['present?', 'node:why'],
    children: [field('partner', 'text')],
  });
  const children = field('children', 'repetition', {
    children: [field('age', 'integer'), field('school', 'text', { condition: ['>=', 'node:age', 3] })],
  });
  const page = field('page', 'page', { children: [member, why, household, children] });

  test('a boolean that was never switched on is off', () => {
    // Asked why not, which is left blank, it hides the household.
    expect(hiddenBy([page], answers({}))).toEqual(new Set(['household', 'partner']));
  });

  test('hide what they hold, and count as unanswered for what comes after', () => {
    const hidden = hiddenBy(
      [page],
      answers({ member: { type: 'boolean', value: true }, why: { type: 'text', value: 'Moved' } }),
    );

    // The answer to a field that is hidden is kept, but nothing goes by it.
    expect(hidden).toEqual(new Set(['why', 'household', 'partner']));
  });

  test('are told in each row of a repetition, by the answers of that row', () => {
    const rows = {
      children: [
        { key: 'rbbb', position: 'a0' },
        { key: '0190-lid', position: 'a1' },
      ],
    };
    const hidden = hiddenBy(
      [page],
      answers(
        {
          why: { type: 'text', value: 'Moved' },
          'age:rbbb': { type: 'integer', value: 2 },
          'age:0190-lid': { type: 'integer', value: 7 },
        },
        rows,
      ),
    );

    expect(hidden).toEqual(new Set(['school:rbbb']));
  });
});

describe('read-only fields', () => {
  const [page] = complete([
    {
      id: 'page',
      type: 'page',
      children: [
        { id: 'abroad', type: 'boolean' },
        {
          id: 'town',
          type: 'choice',
          condition: ['=', 'node:abroad', false],
          options: {
            source: 'option_set',
            option_set_id: 'towns',
            version: 1,
            fills: ['region', 'note'].map((node) => ({ node, column: null })),
          },
        },
        { id: 'region', type: 'text', read_only: true },
        { id: 'note', type: 'text' },
      ] as SchemaNode[],
    },
  ]);
  const text = (value: string) => ({ type: 'text' as const, value });
  const filled = { region: text('Brittany'), note: text('By the sea') };
  const town = { type: 'choice' as const, value: { id: 'brest', label: 'Brest', value: null } };
  const answers: Answers = { values: { ...filled, town }, filled, rows: {} };

  test('are blank for as long as their choice is hidden or has no answer', () => {
    expect(withReadOnly([page], answers)).toEqual(answers);

    const abroad: Answers = { ...answers, values: { ...answers.values, abroad: { type: 'boolean', value: true } } };
    expect(Object.keys(withReadOnly([page], abroad).values)).toEqual(['note', 'town', 'abroad']);
    expect(withReadOnly([page], { ...answers, values: filled }).values).toEqual({ note: filled.note });
  });
});
