import { http } from '@inertiajs/react';

import type { Outcome, Request } from './autosave';

interface Response {
  status: number;
  data: string;
}

/** Sends a write with the client Inertia sends its own requests with, which signs them as the session's. */
export async function send({ method, url, data }: Request): Promise<Outcome> {
  try {
    const response = await http.getClient().request({ method, url, data, headers: { Accept: 'application/json' } });

    return outcomeOf(response);
  } catch (error) {
    // The client throws on a refusal, with the response; on anything else, nothing reached the server.
    return isRefusal(error) ? outcomeOf(error.response) : { status: 'unreachable' };
  }
}

function isRefusal(error: unknown): error is { response: Response } {
  return typeof error === 'object' && error !== null && 'response' in error;
}

function outcomeOf({ status, data }: Response): Outcome {
  if (status < 400) return { status: 'saved' };

  const error = messageOf(data);

  switch (status) {
    case 422:
      return { status: 'refused', error };
    // Signed out, no longer the owner, the page outlived the session, or the application was submitted.
    case 401:
    case 403:
    case 404:
    case 409:
    case 419:
      return { status: 'stopped', error };
    default:
      return { status: 'unreachable' };
  }
}

/** What the server said was wrong: the first error of the first field it refused, or its message. */
function messageOf(data: string): string {
  try {
    const { message, errors } = JSON.parse(data) as { message?: string; errors?: Record<string, string[]> };
    const [first] = Object.values(errors ?? {}).flat();

    return first ?? message ?? '';
  } catch {
    return '';
  }
}
