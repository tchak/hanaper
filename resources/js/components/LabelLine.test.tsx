import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { renderInApp } from '../testing/app';
import type { Label } from './LabelBadge';
import { LabelLine } from './LabelLine';

const labels = ['Waiting for the budget', 'Outside of the region', 'Needs a second opinion', 'Late'].map(
  (name): Label => ({ id: name, name, color: 'blue' }),
);

const line = (width: number, shown = labels) => (
  <div style={{ width }} data-testid="cell">
    <LabelLine labels={shown} />
  </div>
);

test('keeps the labels on one line, and names those that have no room', async () => {
  await renderInApp(line(200));

  const more = page.getByRole('button', { name: '3 more labels' });
  await expect.element(more).toBeVisible();
  expect(page.getByTestId('cell').element().getBoundingClientRect().height).toBeLessThan(30);

  await userEvent.tab();
  await expect
    .element(page.getByRole('tooltip'))
    .toHaveTextContent('Outside of the region, Needs a second opinion, Late');
});

test('says nothing of labels that all fit, and counts again once they no longer do', async () => {
  await renderInApp(line(900));

  await expect.element(page.getByText('Late')).toBeVisible();
  await expect.element(page.getByRole('button')).not.toBeInTheDocument();

  page.getByTestId('cell').element().setAttribute('style', 'width: 400px');
  await expect.element(page.getByRole('button', { name: /more label/ })).toBeVisible();

  page.getByTestId('cell').element().setAttribute('style', 'width: 900px');
  await expect.element(page.getByRole('button')).not.toBeInTheDocument();
});

test('cuts a label that is wider than the line by itself', async () => {
  await renderInApp(line(100, labels.slice(0, 1)));

  await expect.element(page.getByText('Waiting for the budget')).toBeVisible();
  expect(page.getByText('Waiting for the budget').element().getBoundingClientRect().width).toBeLessThanOrEqual(100);
  await expect.element(page.getByRole('button')).not.toBeInTheDocument();
});
