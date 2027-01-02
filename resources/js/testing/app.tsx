import { App, http, router } from '@inertiajs/react';
import { I18nProvider } from '@lingui/react';
import type { ComponentProps, ReactNode } from 'react';
import { I18nProvider as AriaI18nProvider } from 'react-aria-components';
import { onTestFinished, vi } from 'vite-plus/test';
import { render } from 'vitest-browser-react';

import { loadLocale } from '../i18n';
import { sourceLocale } from '../i18n/locales';
import type { AuthUser } from '../types';

const i18n = await loadLocale(sourceLocale);

type Page = ComponentProps<typeof App>['initialPage'];

/** What the server refuses, by the field it is about. */
type Errors = Record<string, string>;

/** What an endpoint answers, with a status of its own when it refuses. */
interface EndpointAnswer {
  status?: number;
  data: unknown;
}

interface Request {
  method: string;
  /** The path, and the query when there is one. */
  url: string;
  data: unknown;
}

let shown: ReactNode = null;

/** The only page there is. Inertia keeps to the pages of the first app it renders, so every test shares this one. */
function Test() {
  return shown;
}

function pageWith(errors: Errors, flash: Page['flash'] = {}, user: AuthUser | null = null): Page {
  return {
    component: 'Test',
    props: {
      errors: errors as Page['props']['errors'],
      name: 'Test',
      locale: sourceLocale,
      title: 'Test page',
      auth: { user },
      navigation: {
        repositories: false,
        applications: false,
        invitations: { organizations: 0, teams: 0, applications: 0 },
      },
    },
    url: location.pathname + location.search,
    version: null,
    flash,
    rescuedProps: [],
    rememberedState: {},
  };
}

/**
 * Renders something as the only page of the app, for what it sends to the server to go through Inertia. The page may
 * come with what the server refused, as once it redirected back to it. A guest sees it, unless there is a user.
 */
export function renderInApp(children: ReactNode, { errors = {}, user }: { errors?: Errors; user?: AuthUser } = {}) {
  shown = children;

  return render(
    <I18nProvider i18n={i18n}>
      <AriaI18nProvider locale={i18n.locale}>
        <App initialPage={pageWith(errors, {}, user)} initialComponent={Test} resolveComponent={() => Test} />
      </AriaI18nProvider>
    </I18nProvider>,
  );
}

/**
 * Stands for the server until the test ends. It refuses the first requests with the errors it is given, one set for
 * each, then accepts any other. Returns the requests, as they come.
 */
export function fakeServer(...refusals: Errors[]): Request[] {
  return serve(Promise.resolve(), refusals);
}

/** Stands for a server that accepts every request, and says so each time with the notice, until the test ends. */
export function noticingServer(notice: { message: string; is_refusal: boolean }): Request[] {
  return serve(Promise.resolve(), [], { notice });
}

/** Stands for a server that takes its time: it does as `fakeServer`, but only answers once it is told to. */
export function slowServer(...refusals: Errors[]): { requests: Request[]; answer: () => void } {
  const { promise, resolve } = Promise.withResolvers<void>();

  return { requests: serve(promise, refusals), answer: resolve };
}

/** Stands for a server that fails every request with the status, the way it does when it has no page to answer with. */
export function failingServer(status: number): Request[] {
  const requests: Request[] = [];
  const client = http.getClient();

  http.setClient({
    request: async ({ method, url, data }) => {
      requests.push({ method, url, data });

      return { status, data: '', headers: {} };
    },
  });
  // Inertia would show the answer over the page.
  const showAgain = router.on('httpException', (event) => event.preventDefault());
  onTestFinished(() => {
    http.setClient(client);
    showAgain();
  });

  return requests;
}

/**
 * Stands for an endpoint that answers with JSON rather than with a page, until the test ends. The requests to its
 * path go to it, with what they send read as an object, and the others to what stood for the server until then: set
 * it up after `fakeServer`. Its answer may take its time. Returns the requests, as they come.
 */
export function fakeEndpoint(
  path: string,
  answer: (request: Request) => EndpointAnswer | Promise<EndpointAnswer>,
): Request[] {
  const requests: Request[] = [];
  const client = http.getClient();

  http.setClient({
    request: async (config) => {
      const { pathname, search } = new URL(config.url, location.href);

      if (pathname !== path) return client.request(config);

      const sent = config.data;
      const data =
        typeof sent === 'string' ? JSON.parse(sent) : sent instanceof FormData ? Object.fromEntries(sent) : sent;
      const request = { method: config.method, url: pathname + search, data };
      requests.push(request);
      const { status = 200, data: answered } = await answer(request);

      return { status, data: JSON.stringify(answered), headers: {} };
    },
  });
  onTestFinished(() => http.setClient(client));

  return requests;
}

/**
 * Stands for the checks a precognitive route makes of a form that is being filled in, until the test ends: says what
 * is wrong with the data, by field. Only what the form asks about is told. Returns the data that was checked, as it
 * comes. Inertia sends checks with `fetch`, apart from its other requests.
 */
export function fakeChecks(
  refuse: (data: Record<string, unknown>) => Partial<Errors> | Promise<Partial<Errors>>,
): Record<string, unknown>[] {
  const checked: Record<string, unknown>[] = [];

  const spy = vi.spyOn(window, 'fetch').mockImplementation(async (_url, init) => {
    const data = JSON.parse(init?.body as string) as Record<string, unknown>;
    const only = new Headers(init?.headers).get('Precognition-Validate-Only')?.split(',') ?? [];
    checked.push(data);

    const refused = await refuse(data);
    init?.signal?.throwIfAborted();
    const errors = Object.fromEntries(
      Object.entries(refused).filter(([field, error]) => error && only.includes(field)),
    );
    const headers = { Precognition: 'true' };

    return Object.keys(errors).length > 0
      ? Response.json({ errors }, { status: 422, headers })
      : new Response(null, { status: 204, headers: { ...headers, 'Precognition-Success': 'true' } });
  });
  onTestFinished(() => spy.mockRestore());

  return checked;
}

function serve(ready: Promise<void>, refusals: Errors[], flash: Page['flash'] = {}): Request[] {
  const requests: Request[] = [];
  const client = http.getClient();

  http.setClient({
    request: async ({ method, url, data }) => {
      const { pathname, search } = new URL(url, location.href);
      const errors = refusals.shift() ?? {};
      requests.push({ method, url: pathname + search, data });

      await ready;

      return { status: 200, data: JSON.stringify(pageWith(errors, flash)), headers: { 'x-inertia': 'true' } };
    },
  });
  onTestFinished(() => http.setClient(client));

  return requests;
}
