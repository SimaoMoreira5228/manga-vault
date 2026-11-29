import { expect, test } from '@playwright/test';
import { PASSWORD, signIn } from './fixtures/sign_in';

test.describe('updates', () => {
	test('lists chapters found after import, grouped by day', async ({ page }) => {
		await signIn(page, 'library_reader');
		await page.goto('/updates');

		await expect(page.getByRole('heading', { level: 1, name: 'Updates' })).toBeVisible();
		await expect(page.getByRole('heading', { level: 2, name: 'Today' })).toBeVisible();
		await expect(page.locator('a[href^="/reader/"]').first()).toBeVisible();
	});

	test('shows an empty state for a library with no new chapters', async ({ page }) => {
		const username = `updates_${Date.now()}_${Math.floor(Math.random() * 1e6)}`;
		const registered = await page.request.post('/api/auth/register', {
			data: { username, password: PASSWORD },
		});
		expect(registered.ok()).toBeTruthy();

		await page.goto('/updates');
		await expect(page.getByText('Nothing new yet')).toBeVisible();
	});

	test('queues a refresh of the whole library', async ({ page }) => {
		await signIn(page, 'reader');
		await page.goto('/updates');

		await page.getByRole('button', { name: 'Check all for updates' }).click();
		await expect(page.getByRole('button', { name: 'Queued' })).toBeVisible();
	});
});
