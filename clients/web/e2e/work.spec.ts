import { expect, type Page, test } from '@playwright/test';
import { PASSWORD } from './fixtures/sign_in';

const TITLE = 'Manga Seed 07';

async function openImportedWork(page: Page): Promise<string> {
	const username = `work_${Date.now()}_${Math.floor(Math.random() * 1e6)}`;
	const registered = await page.request.post('/api/auth/register', {
		data: { username, password: PASSWORD },
	});
	expect(registered.ok()).toBeTruthy();

	const imported = await page.request.post('/api/works', {
		data: { source_id: 'mv_e2e_manga', remote_url: 'e2e-manga://work/7' },
	});
	expect(imported.ok()).toBeTruthy();
	const work = (await imported.json()) as { id: string };

	await page.goto(`/work/${work.id}`);
	await expect(page.getByRole('heading', { level: 1, name: TITLE })).toBeVisible();
	return work.id;
}

test.describe('work page', () => {
	test('importing a work does not add it to the library', async ({ page }) => {
		await openImportedWork(page);
		await expect(page.getByRole('button', { name: 'Add to Library' })).toBeVisible();
		await expect(page.getByRole('link', { name: 'Open original' })).toBeVisible();
	});

	test('adding and removing a work toggles its library state', async ({ page }) => {
		await openImportedWork(page);
		await page.getByRole('button', { name: 'Add to Library' }).click();
		await expect(page.getByRole('button', { name: 'In Library' })).toBeVisible();

		await page.reload();
		await expect(page.getByRole('button', { name: 'In Library' })).toBeVisible();

		await page.getByRole('button', { name: 'In Library' }).click();
		await expect(page.getByRole('button', { name: 'Add to Library' })).toBeVisible();
		await expect(page.getByRole('heading', { level: 1, name: TITLE })).toBeVisible();
	});

	test('marking everything read flips the read action and back', async ({ page }) => {
		await openImportedWork(page);
		await page.getByRole('button', { name: 'Mark all read' }).click();
		await expect(page.getByRole('button', { name: 'All chapters read' })).toBeVisible();

		await page.getByRole('button', { name: 'Mark all unread' }).click();
		await expect(page.getByRole('link', { name: /Read Chapter 1/ })).toBeVisible();
	});
});
