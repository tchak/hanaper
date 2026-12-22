import { usePage } from '@inertiajs/react';
import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { renderInApp } from '../testing/app';
import { Notice } from './Notice';

function Flashed({ notice }: { notice: string }) {
  usePage().flash.notice = notice;

  return <Notice />;
}

test('says what was done in a region that was there, empty, before', async () => {
  const seen: string[] = [];
  const observer = new MutationObserver(() => {
    const region = document.querySelector('[role=status]');
    if (region) seen.push(region.textContent);
  });
  observer.observe(document.body, { childList: true, subtree: true });

  await renderInApp(<Flashed notice="team_deleted" />);
  await expect.element(page.getByRole('status')).toHaveTextContent('The team has been deleted.');
  observer.disconnect();

  expect(seen[0]).toBe('');
});
