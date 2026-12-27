import { resetLocalTimeZone, setLocalTimeZone } from '@internationalized/date';
import { expect, onTestFinished, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { ClosingForm } from './ClosingForm';
import { asMoment } from './closingTime';

const automatic = page.getByRole('switch', { name: 'Close the repository automatically' });
const time = page.getByRole('group', { name: /Closing time/ });
const drafts = page.getByRole('switch', { name: 'Drafts can still be submitted once the repository is closed' });
const save = page.getByRole('button', { name: 'Save' });

const open = { path: '/repositories/1', closesAt: null, isClosed: false, acceptsDrafts: false };
const { timeZone } = Intl.DateTimeFormat().resolvedOptions();

test('sends the time that is picked as the moment it is for the user', async () => {
  const requests = fakeServer();
  await renderInApp(<ClosingForm {...open} />);

  await expect.element(time).not.toBeInTheDocument();
  await automatic.click({ force: true });
  await time.getByRole('spinbutton').first().click();
  await userEvent.keyboard('311220302359');
  await drafts.click({ force: true });
  await save.click();

  await expect
    .poll(() => requests)
    .toEqual([
      {
        method: 'patch',
        url: '/repositories/1/closing',
        data: {
          closes_automatically: true,
          closes_at: asMoment('2030-12-31T23:59:00', timeZone),
          accepts_drafts_once_closed: true,
        },
      },
    ]);
});

test('keeps the closing time it came with, and sends none once it is switched off', async () => {
  const closesAt = '2030-12-31T22:59:00.000Z';
  const requests = fakeServer();
  await renderInApp(<ClosingForm {...open} closesAt={closesAt} />);

  await save.click();
  await expect.poll(() => requests.length).toBe(1);
  await automatic.click({ force: true });
  await save.click();
  await expect.poll(() => requests.length).toBe(2);

  expect(requests.map(({ data }) => data)).toEqual([
    { closes_automatically: true, closes_at: closesAt, accepts_drafts_once_closed: false },
    { closes_automatically: false, closes_at: null, accepts_drafts_once_closed: false },
  ]);
});

test('sends a closing time that was left alone as it came, though clocks show that time twice', async () => {
  // Clocks in Paris go back an hour at 01:00 UTC that day: they show 02:30 at 00:30 UTC, and again at 01:30 UTC.
  setLocalTimeZone('Europe/Paris');
  onTestFinished(resetLocalTimeZone);
  const closesAt = '2026-10-25T01:30:00.000Z';
  const requests = fakeServer();
  await renderInApp(<ClosingForm {...open} closesAt={closesAt} />);

  await drafts.click({ force: true });
  await save.click();

  await expect
    .poll(() => requests.map(({ data }) => data))
    .toEqual([{ closes_automatically: true, closes_at: closesAt, accepts_drafts_once_closed: true }]);
});

test('shows what the server says of the closing time next to it', async () => {
  const refusal = 'Choose the day and the time the repository closes.';
  fakeServer({ closes_at: refusal });
  await renderInApp(<ClosingForm {...open} />);

  await automatic.click({ force: true });
  await save.click();

  await expect.element(time).toHaveAccessibleDescription(expect.stringContaining(refusal));
});

test('only asks about the drafts of a closed repository', async () => {
  const requests = fakeServer();
  await renderInApp(<ClosingForm {...open} isClosed />);

  await expect.element(automatic).not.toBeInTheDocument();
  await drafts.click({ force: true });
  await save.click();

  await expect
    .poll(() => requests.map(({ data }) => data))
    .toEqual([{ closes_automatically: false, closes_at: null, accepts_drafts_once_closed: true }]);
});
