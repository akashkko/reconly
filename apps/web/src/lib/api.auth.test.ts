import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  ApiClientError,
  deleteImportTemplate,
  downloadReconciliationExport,
  getMe,
  setAuthTokenGetter,
  setUnauthorizedHandler,
} from './api';

let fetchMock: ReturnType<typeof vi.fn>;

function jsonResponse(payload: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    statusText: '',
    json: async () => payload,
    blob: async () => new Blob([JSON.stringify(payload)]),
  } as unknown as Response;
}

function blobResponse(blob: Blob): Response {
  return {
    ok: true,
    status: 200,
    statusText: '',
    blob: async () => blob,
    json: async () => {
      throw new Error('not json');
    },
  } as unknown as Response;
}

const me = {
  user: {
    id: 'user-1',
    clerk_user_id: 'user_clerk_1',
    email: 'owner@example.com',
    first_name: 'Ada',
    last_name: 'Lovelace',
    image_url: null,
  },
  organization: null,
};

beforeEach(() => {
  fetchMock = vi.fn();
  vi.stubGlobal('fetch', fetchMock);
  setAuthTokenGetter(null);
  setUnauthorizedHandler(null);
});

afterEach(() => {
  setAuthTokenGetter(null);
  setUnauthorizedHandler(null);
  vi.unstubAllGlobals();
});

describe('authenticated API requests', () => {
  it('attaches the current Clerk bearer token to every request', async () => {
    setAuthTokenGetter(async () => 'token-1');
    fetchMock.mockResolvedValue(jsonResponse(me));

    await getMe();

    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/me');
    expect(init.headers).toMatchObject({
      Accept: 'application/json',
      Authorization: 'Bearer token-1',
    });
  });

  it('refreshes the token once and retries after a 401', async () => {
    const getToken = vi
      .fn()
      .mockResolvedValueOnce('stale-token')
      .mockResolvedValueOnce('fresh-token');
    setAuthTokenGetter(getToken);
    fetchMock
      .mockResolvedValueOnce(
        jsonResponse({ error: { code: 'unauthorized', message: 'Token expired.' } }, 401),
      )
      .mockResolvedValueOnce(jsonResponse(me));

    const result = await getMe();

    expect(result.user.clerk_user_id).toBe('user_clerk_1');
    expect(getToken).toHaveBeenCalledTimes(2);
    expect(getToken).toHaveBeenNthCalledWith(2, { skipCache: true });
    expect(fetchMock).toHaveBeenCalledTimes(2);
    const [, retryInit] = fetchMock.mock.calls[1] as [string, RequestInit];
    expect(retryInit.headers).toMatchObject({ Authorization: 'Bearer fresh-token' });
  });

  it('notifies the session handler after a retry also returns 401', async () => {
    const getToken = vi
      .fn()
      .mockResolvedValueOnce('stale-token')
      .mockResolvedValueOnce('fresh-token');
    const onUnauthorized = vi.fn();
    setAuthTokenGetter(getToken);
    setUnauthorizedHandler(onUnauthorized);
    fetchMock.mockResolvedValue(
      jsonResponse({ error: { code: 'unauthorized', message: 'Token expired.' } }, 401),
    );

    const error = await getMe().catch((reason: unknown) => reason);

    expect(error).toBeInstanceOf(ApiClientError);
    expect((error as ApiClientError).status).toBe(401);
    expect(getToken).toHaveBeenCalledTimes(2);
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(onUnauthorized).toHaveBeenCalledTimes(1);
    expect(onUnauthorized.mock.calls[0]?.[0]).toBeInstanceOf(ApiClientError);
  });

  it('keeps 403 distinct and never refreshes the token or redirects', async () => {
    const getToken = vi.fn().mockResolvedValue('token-1');
    const onUnauthorized = vi.fn();
    setAuthTokenGetter(getToken);
    setUnauthorizedHandler(onUnauthorized);
    fetchMock.mockResolvedValue(
      jsonResponse(
        { error: { code: 'forbidden', message: 'You do not have permission.' } },
        403,
      ),
    );

    const error = await getMe().catch((reason: unknown) => reason);

    expect(error).toBeInstanceOf(ApiClientError);
    expect((error as ApiClientError).status).toBe(403);
    expect(getToken).toHaveBeenCalledTimes(1);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(onUnauthorized).not.toHaveBeenCalled();
  });

  it('downloads exports as authenticated blobs', async () => {
    const blob = new Blob(['invoice,amount\nINV-1,42'], { type: 'text/csv' });
    setAuthTokenGetter(async () => 'token-1');
    fetchMock.mockResolvedValue(blobResponse(blob));

    await expect(downloadReconciliationExport('run 1')).resolves.toBe(blob);

    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/reconciliations/run%201/export.csv');
    expect(init.headers).toMatchObject({ Authorization: 'Bearer token-1' });
  });

  it('uses the request pipeline for void 204 responses', async () => {
    setAuthTokenGetter(async () => 'token-1');
    fetchMock.mockResolvedValue({
      ok: true,
      status: 204,
      statusText: 'No Content',
      json: async () => {
        throw new Error('not json');
      },
    } as unknown as Response);

    await expect(deleteImportTemplate('template-1')).resolves.toBeUndefined();

    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/import-templates/template-1');
    expect(init.method).toBe('DELETE');
    expect(init.headers).toMatchObject({ Authorization: 'Bearer token-1' });
  });
});
