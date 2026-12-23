import { useState } from 'react';
import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { renderInApp } from '../testing/app';
import { PageButtons } from './Pagination';

function List() {
  const [current, setCurrent] = useState(1);

  return <PageButtons current={current} last={3} onChange={setCurrent} />;
}

test('keeps the focus on its buttons at both ends, and tells the page', async () => {
  await renderInApp(<List />);
  const [previous, next] = ['Previous', 'Next'].map((name) => page.getByRole('button', { name }));

  await userEvent.tab();
  await userEvent.keyboard('{Enter}');
  await expect.element(page.getByRole('status')).toHaveTextContent('Page 2 of 3');
  await expect.element(next).toHaveFocus();

  await userEvent.keyboard('{Enter}');
  await expect.element(previous).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  await expect.element(previous).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  await expect.element(page.getByRole('status')).toHaveTextContent('Page 1 of 3');
  await expect.element(next).toHaveFocus();
});
