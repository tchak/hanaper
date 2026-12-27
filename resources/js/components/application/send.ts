import { http } from '@inertiajs/react';

import type { FilledFields } from './answers';
import type { Outcome, Request } from './autosave';

interface Response {
  status: number;
  data: string;
  /** By their names in lower case. */
  headers?: Record<string, unknown>;
}

/**
 * How long a request is waited for. Nothing else gives up on one that neither gets an answer nor fails, as on a
 * connection that stalls without dropping, and the writes that follow wait for it.
 */
const PATIENCE = 30_000;

/**
 * Sends a write with the client Inertia sends its own requests with, which signs them as the session's. One that gets
 * no answer didn't reach the server, as far as can be told: the server takes it again just the same if it did.
 */
export async function send({ method, url, data }: Request): Promise<Outcome> {
  try {
    const response = await http.getClient().request({
      method,
      url,
      data,
      headers: { Accept: 'application/json' },
      signal: AbortSignal.timeout(PATIENCE),
    });

    return outcomeOf(response);
  } catch (error) {
    // The client throws on a refusal, with the response; on anything else, nothing reached the server.
    return isRefusal(error) ? outcomeOf(error.response) : { status: 'unreachable' };
  }
}

/**
 * Whether the server shows the page at the path to whoever is signed in by now. It is asked for apart from Inertia,
 * which would leave for the page to sign in.
 */
export async function isShown(path: string): Promise<boolean> {
  try {
    const { status } = await http.getClient().request({
      method: 'get',
      url: path,
      headers: { Accept: 'application/json' },
      signal: AbortSignal.timeout(PATIENCE),
    });

    return status < 400;
  } catch {
    return false;
  }
}

function isRefusal(error: unknown): error is { response: Response } {
  return typeof error === 'object' && error !== null && 'response' in error;
}

/**
 * What became of a write, by the status the server answered with. Only what says the server couldn't take it then is
 * sent again: anything else would fail the same way each time, and hold up every write after it.
 */
export function outcomeOf({ status, data, headers }: Response): Outcome {
  if (status < 400) {
    const at = Number(headers?.['x-saved-at']);

    const { filled, id } = bodyOf<{ filled?: FilledFields; id?: string }>(data);

    return { status: 'saved', ...(!Number.isNaN(at) && { at }), ...(filled && { filled }), ...(id && { id }) };
  }

  switch (status) {
    case 408:
    case 429:
    case 502:
    case 503:
    case 504:
      return { status: 'unreachable' };
    // Signed out, or the page outlived the session: kept for once the user is signed in again.
    case 401:
    case 419:
      return { status: 'paused' };
    // No longer the owner.
    case 403:
    case 404:
      return { status: 'stopped', error: messageOf(data) };
    // A publication took the field or the repetition off the form: the other answers can still be saved.
    case 410:
      return { status: 'gone' };
    // The application was submitted meanwhile: the page loaded again tells so.
    case 409:
      return { status: 'stopped', error: messageOf(data), isOutdated: true };
    default:
      // The page shows what the application isn't: no write made from it can be taken.
      if ('sequence' in errorsOf(data)) return { status: 'stopped', error: messageOf(data) };

      return { status: 'refused', error: messageOf(data) };
  }
}

/** What the server said was wrong: the first error of the first field it refused, or its message. */
function messageOf(data: string): string {
  const [first] = Object.values(errorsOf(data)).flat();

  return first ?? bodyOf<Refusal>(data).message ?? '';
}

/** What the server refused, by the name of what was sent. */
function errorsOf(data: string): Record<string, string[]> {
  return bodyOf<Refusal>(data).errors ?? {};
}

interface Refusal {
  message?: string;
  errors?: Record<string, string[]>;
}

/** What the server answered with, or nothing when that is no JSON. */
function bodyOf<Body extends object>(data: string): Partial<Body> {
  try {
    return (JSON.parse(data) as Body | null) ?? {};
  } catch {
    return {};
  }
}
