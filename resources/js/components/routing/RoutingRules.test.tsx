import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { node } from '../schema/testFixtures';
import { RoutingRules } from './RoutingRules';
import type { RoutingRule } from './types';

const button = (name: string) => page.getByRole('button', { name });

function rule(name: string, properties: Partial<RoutingRule> = {}): RoutingRule {
  return {
    team: { id: name.toLowerCase(), name },
    condition: { condition: ['<', 'node:age', 30], sources: [node('age', 'integer')] },
    issue: null,
    overlapped_by: [],
    ...properties,
  };
}

test('moves a condition ahead of the one before it', async () => {
  const requests = fakeServer();
  await renderInApp(
    <RoutingRules
      repositoryId="repo"
      rules={[rule('Juniors'), rule('Seniors')]}
      hasUncheckedOverlaps={false}
      setOptions={{}}
    />,
  );

  await expect.element(button('Move Juniors up')).toBeDisabled();
  await expect.element(button('Move Seniors down')).toBeDisabled();
  await button('Move Seniors up').click();

  await expect
    .poll(() => requests)
    .toEqual([{ method: 'put', url: '/repositories/repo/teams/seniors/routing-rule/position', data: { position: 0 } }]);
});

test('tells of the teams that come first for some of the same applications', async () => {
  const rules = [rule('Juniors'), rule('Seniors'), rule('Experts', { overlapped_by: ['Juniors', 'Seniors'] })];
  await renderInApp(<RoutingRules repositoryId="repo" rules={rules} hasUncheckedOverlaps={false} setOptions={{}} />);

  await expect
    .element(
      page.getByText('Some applications may also meet the condition of Juniors and Seniors, and go there first.'),
    )
    .toBeVisible();
});

test('leaves out a value that the field of a condition no longer takes', async () => {
  const kept = rule('Juniors', {
    condition: { condition: ['=', 'node:arrival', 'paris'], sources: [node('arrival', 'date')] },
    issue: { issue: 'broken' },
  });
  await renderInApp(<RoutingRules repositoryId="repo" rules={[kept]} hasUncheckedOverlaps={false} setOptions={{}} />);

  await expect.element(page.getByText('arrival is …')).toBeVisible();
});
