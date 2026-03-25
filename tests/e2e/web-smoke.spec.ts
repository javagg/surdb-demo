import { expect, test } from '@playwright/test';

test('web app loads and serves wasm assets', async ({ page }) => {
  await page.goto('/');

  await expect(page.locator('#the_canvas_id')).toBeVisible();

  for (const path of [
    '/static/worker_bootstrap.js',
    '/static/pkg/worker.js',
    '/static/pkg/worker_bg.wasm',
  ]) {
    const resp = await page.request.get(path);
    expect(resp.ok(), `Asset should be reachable: ${path}`).toBeTruthy();
  }
});
