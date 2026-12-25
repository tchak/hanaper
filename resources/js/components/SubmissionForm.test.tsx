import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { SubmissionForm } from './SubmissionForm';

const approve = page.getByRole('radio', { name: 'It is approved at once, without a review' });
const review = page.getByRole('radio', { name: /It goes under review at once/ });
const save = page.getByRole('button', { name: 'Save' });
const warning = page.getByRole('note');

test('sends what is picked', async () => {
  const requests = fakeServer();
  await renderInApp(<SubmissionForm path="/repositories/1" onSubmission="wait" requiresReview={false} />);

  await approve.click({ force: true });
  await expect.element(warning).not.toBeInTheDocument();
  await save.click();

  await expect
    .poll(() => requests)
    .toEqual([{ method: 'patch', url: '/repositories/1/submission', data: { on_submission: 'approve' } }]);
});

test('warns that the fields for the reviewers keep an application from being approved', async () => {
  await renderInApp(<SubmissionForm path="/repositories/1" onSubmission="approve" requiresReview />);

  await expect.element(warning).toBeVisible();
  await review.click({ force: true });
  await expect.element(warning).not.toBeInTheDocument();
});
