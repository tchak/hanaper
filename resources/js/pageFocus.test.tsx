import { http } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { beforeEach, expect, onTestFinished, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { Link } from './components/Link';
import { Menu, MenuItem } from './components/Menu';
import { AppLayout } from './layouts/AppLayout';
import { focusPages } from './pageFocus';
import { renderInApp } from './testing/app';

const start = location.pathname;

const props = {
  errors: {},
  name: 'Test',
  locale: 'en-GB',
  title: 'Test page',
  auth: { user: null },
  navigation: {
    repositories: false,
    applications: false,
    invitations: { organizations: 0, teams: 0, applications: 0 },
  },
};

beforeEach(() => {
  const client = http.getClient();
  const stop = focusPages();

  // Any address is that of a page, which is the one the test renders, mounted again.
  http.setClient({
    request: async ({ url }) => {
      const { pathname, search } = new URL(url, location.href);

      return {
        status: 200,
        data: JSON.stringify({ component: 'Test', props, url: pathname + search, version: null, flash: {} }),
        headers: { 'x-inertia': 'true' },
      };
    },
  });
  onTestFinished(() => {
    stop();
    http.setClient(client);
    history.replaceState(history.state, '', start);
  });
});

const show = (children: ReactNode) => renderInApp(<AppLayout>{children}</AppLayout>);
const main = page.getByRole('main', { name: 'Test page' });

async function follow(name: string) {
  const link = page.getByRole('link', { name });
  (link.element() as HTMLElement).focus();
  await userEvent.keyboard('{Enter}');
}

test('focuses the page a link leads to, from which the keyboard goes on', async () => {
  await show(<Link href="/teams/1">First team</Link>);
  await expect.element(main).not.toHaveFocus();

  await follow('First team');

  await expect.poll(() => location.pathname).toBe('/teams/1');
  await expect.element(main).toHaveFocus();
  await userEvent.tab();
  await expect.element(page.getByRole('link', { name: 'First team' })).toHaveFocus();
});

test('focuses the page an item of a menu leads to', async () => {
  await show(
    <Menu label="More">
      <MenuItem href="/teams/2">Second team</MenuItem>
    </Menu>,
  );

  await page.getByRole('button', { name: 'More' }).click();
  await page.getByRole('menuitem', { name: 'Second team' }).click();

  await expect.poll(() => location.pathname).toBe('/teams/2');
  await expect.element(main).toHaveFocus();
  // Nor does the menu take it back as it closes.
  await new Promise((resolve) => setTimeout(resolve, 200));
  await expect.element(main).toHaveFocus();
});

test('leaves the focus to a page that puts it somewhere', async () => {
  await show(
    <>
      <Link href="/teams/3">Third team</Link>
      <input aria-label="Name" autoFocus />
    </>,
  );

  await follow('Third team');

  await expect.poll(() => location.pathname).toBe('/teams/3');
  await expect.element(page.getByRole('textbox', { name: 'Name' })).toHaveFocus();
});

test('leaves the focus alone when the same page is shown otherwise', async () => {
  await show(<Link href="?sort=name">By name</Link>);

  await follow('By name');

  await expect.poll(() => location.search).toBe('?sort=name');
  await expect.element(main).not.toHaveFocus();
});
