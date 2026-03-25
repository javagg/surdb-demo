import { expect, test } from '@playwright/test';

type WorkerRequest =
  | { type: 'CreatePerson'; name: string; age: number }
  | { type: 'ListPersons' }
  | { type: 'DeletePerson'; id: string };

type Person = { id: string; name: string; age: number };

type WorkerResponse =
  | { type: 'Ready' }
  | { type: 'Success' }
  | { type: 'PersonList'; persons: Person[] }
  | { type: 'Error'; message: string };

test('worker CRUD end-to-end in browser', async ({ page }) => {
  await page.goto('/');

  for (const path of [
    '/static/worker_bootstrap.js',
    '/static/pkg/worker.js',
    '/static/pkg/worker_bg.wasm',
  ]) {
    const resp = await page.request.get(path);
    expect(resp.ok(), `Asset should be reachable: ${path}`).toBeTruthy();
  }

  const result = await page.evaluate(async () => {
    const waitForMessage = (
      worker: Worker,
      timeoutMs = 20000,
    ): Promise<WorkerResponse> => {
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          worker.removeEventListener('message', onMessage);
          reject(new Error('Timed out waiting for worker response'));
        }, timeoutMs);

        const onMessage = (event: MessageEvent<string>) => {
          clearTimeout(timer);
          worker.removeEventListener('message', onMessage);
          resolve(JSON.parse(event.data) as WorkerResponse);
        };

        worker.addEventListener('message', onMessage);
      });
    };

    const send = async (worker: Worker, req: WorkerRequest) => {
      worker.postMessage(JSON.stringify(req));
      const resp = await waitForMessage(worker);
      if (resp.type === 'Error') {
        throw new Error(resp.message);
      }
      return resp;
    };

    const worker = new Worker('/static/worker_bootstrap.js?backend=fallback', {
      type: 'module',
    });
    let lastWorkerError = '';
    worker.addEventListener('error', (event) => {
      lastWorkerError = event.message || 'unknown error at worker runtime';
    });

    const ready = await waitForMessage(worker, 20000);
    if (ready.type !== 'Ready') {
      const suffix = lastWorkerError ? ` (last worker error: ${lastWorkerError})` : '';
      throw new Error(`Expected Ready, got ${ready.type}${suffix}`);
    }

    const before = await send(worker, { type: 'ListPersons' });
    if (before.type !== 'PersonList') {
      throw new Error(`Expected PersonList before create, got ${before.type}`);
    }

    const uniqueName = `alice-${Date.now()}`;
    const created = await send(worker, {
      type: 'CreatePerson',
      name: uniqueName,
      age: 30,
    });
    if (created.type !== 'Success') {
      throw new Error(`Expected Success from create, got ${created.type}`);
    }

    const listed = await send(worker, { type: 'ListPersons' });
    if (listed.type !== 'PersonList') {
      throw new Error(`Expected PersonList after create, got ${listed.type}`);
    }

    const target = listed.persons.find((p) => p.name === uniqueName);
    if (!target) {
      throw new Error('Created person not found in list');
    }

    const deleted = await send(worker, { type: 'DeletePerson', id: target.id });
    if (deleted.type !== 'Success') {
      throw new Error(`Expected Success from delete, got ${deleted.type}`);
    }

    const finalList = await send(worker, { type: 'ListPersons' });
    if (finalList.type !== 'PersonList') {
      throw new Error(`Expected PersonList after delete, got ${finalList.type}`);
    }

    worker.terminate();

    return {
      beforeCount: before.persons.length,
      afterCreateCount: listed.persons.length,
      afterDeleteCount: finalList.persons.length,
      deletedNameStillPresent: finalList.persons.some((p) => p.name === uniqueName),
    };
  });

  expect(result.afterCreateCount).toBeGreaterThanOrEqual(result.beforeCount + 1);
  expect(result.afterDeleteCount).toBeGreaterThanOrEqual(0);
  expect(result.deletedNameStillPresent).toBeFalsy();
});
