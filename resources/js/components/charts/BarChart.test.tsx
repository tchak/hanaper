import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { renderInApp } from '../../testing/app';
import { BarChart } from './BarChart';

const chart = (
  <BarChart
    label="Applications each month"
    categoriesName="Month"
    categories={[
      { key: '2026-01', label: 'Jan', name: 'January 2026' },
      { key: '2026-02', label: 'Feb', name: 'February 2026' },
    ]}
    series={[
      { name: 'Submitted', tone: 'neutral', values: [3, 1200] },
      { name: 'Decided on', tone: 'primary', values: [2, 7] },
    ]}
    format={(value) => `${value} in all`}
  />
);

test('tells every value of a category from the keyboard', async () => {
  await renderInApp(chart);
  await userEvent.tab();
  await expect.element(page.getByRole('img', { name: 'Applications each month' })).toHaveFocus();

  await userEvent.keyboard('{End}');

  await expect
    .element(page.getByRole('status'))
    .toHaveTextContent('February 2026 Submitted: 1200 in all Decided on: 7 in all');
});

test('has the same values in a table', async () => {
  await renderInApp(chart);
  await page.getByRole('button', { name: 'Show as a table' }).click();

  await expect.element(page.getByRole('row', { name: 'February 2026 1200 in all 7 in all' })).toBeVisible();
});

test('marks no fraction of what is counted, and names every category on a phone', async () => {
  const days = ['1', '2–3', '4–7', '8–14', '15–30', '31–60', '61–90', '> 90'];

  await renderInApp(
    <div style={{ width: 220 }}>
      <BarChart
        label="Applications by time"
        categoriesName="Time"
        categories={days.map((day) => ({ key: day, label: day, name: day }))}
        series={[{ name: 'Applications', tone: 'primary', values: days.map((_, index) => index % 3) }]}
        format={(value) => `n${value}`}
      />
    </div>,
  );
  const labels = () =>
    [...page.getByRole('img', { name: 'Applications by time' }).element().querySelectorAll('text')].map(
      ({ textContent }) => textContent,
    );

  await expect.poll(() => labels().filter((text) => text?.startsWith('n'))).toEqual(['n0', 'n1', 'n2']);
  await expect.poll(() => days.filter((day) => !labels().includes(day))).toEqual([]);
});
