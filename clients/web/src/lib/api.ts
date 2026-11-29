import * as buildEnv from '$env/static/public';
import { cachedRequest } from './etag_cache';
import { MAX_PAGE_SIZE, PAGE_SIZE, pageQuery } from './page';

export type WorkKind = 'manga' | 'novel';
export type ChapterContentKind = 'images' | 'html';

export interface Work {
	id: string;
	kind: WorkKind;
	source_id: string;
	remote_url: string;
	title: string;
	cover_url: string | null;
	alternative_names: string[];
	authors: string[];
	artists: string[];
	status: string | null;
	release_date: string | null;
	description: string | null;
	genres: string[];
	created_at: string;
	updated_at: string;
}

export interface Chapter {
	id: string;
	work_id: string;
	title: string;
	remote_url: string;
	sort_index: number;
	content_kind: ChapterContentKind;
	scanlation_group: string | null;
	released_at: string | null;
	created_at: string;
}

export interface RemoteWorkSummary {
	title: string;
	remote_url: string;
	cover_url: string | null;
	in_library: boolean;
}

export interface WorkDetail {
	work: Work;
	chapters: Chapter[];
	read_chapter_ids: string[];
	library_entry: LibraryEntry | null;
}

export interface SourceInfo {
	id: string;
	name: string;
	version: string;
	kind: WorkKind;
	icon_url: string | null;
	referer_url: string | null;
	base_url: string | null;
}

export interface PublicUser {
	id: string;
	username: string;
	created_at: string;
	is_admin: boolean;
}

export interface Session {
	token: string;
	user_id: string;
	device_label: string | null;
	created_at: string;
	last_seen_at: string;
}

export interface DeviceSession extends Session {
	current: boolean;
}

export interface LibraryEntry {
	id: string;
	user_id: string;
	work_id: string;
	category_id: string | null;
	created_at: string;
	updated_at: string;
	removed_at: string | null;
}

export interface Category {
	id: string;
	user_id: string;
	name: string;
	created_at: string;
}

export interface Page<T> {
	items: T[];
	total: number;
	offset: number;
	limit: number;
}

export interface LibraryPage {
	entries: [LibraryEntry, Work][];
	total: number;
	limit: number;
	next_cursor: string | null;
	categories: Category[];
}

export interface LibraryFilter {
	kind?: WorkKind;
	categoryId?: string;
	q?: string;
	sort?: LibrarySort;
}

export type LibrarySort = 'added' | 'updated' | 'title' | 'unread-most' | 'unread-least';

export interface HistoryItem {
	read_at: string;
	chapter_id: string;
	chapter_title: string;
	work_id: string;
	work_title: string;
	kind: string;
}

export interface HistoryPage {
	history: HistoryItem[];
	total: number;
	offset: number;
	limit: number;
}

export interface UpdateItem {
	chapter: Chapter;
	work: Work;
	read: boolean;
}

export interface UpdatesPage {
	items: UpdateItem[];
	has_more: boolean;
}

export interface ReadingStats {
	total_read: number;
	daily_counts: [string, number][];
	streak: number;
	works_started: number;
}

export interface ReadingPosition {
	id: string;
	user_id: string;
	chapter_id: string;
	page: number;
	updated_at: string;
}

export interface ContinueReadingItem {
	work: Work;
	last_read: Chapter;
	next_chapter: Chapter | null;
	chapters_read: number;
	chapters_total: number;
	page: number | null;
}

export type ChapterContent = { Images: string[] } | { Html: string };

export type PluginBackend = 'lua' | 'wasm';

export interface StoredRepo {
	id: string;
	name: string;
	url: string;
}

export interface CatalogEntry {
	id: string;
	backend: PluginBackend;
	repo_id: string;
	repo_name: string;
	available_version: string;
	installed_version: string | null;
	update_available: boolean;
}

export type RegistrationMode = 'open' | 'closed' | 'invite';

export interface TrackerInfo {
	id: string;
	auth: 'paste' | 'oauth' | 'credentials';
}

export interface TrackerAccount {
	user_id: string;
	tracker_id: string;
	account_label: string | null;
}

export interface WorkTrackLink {
	id: string;
	work_id: string;
	tracker_id: string;
	remote_id: string;
	remote_title: string;
	remote_status: string | null;
	score: number | null;
	last_chapters_synced: number | null;
}

export interface GlossaryMeaning {
	id: string;
	meaning: string;
	votes: number;
	voted_by_me: boolean;
}

export interface GlossaryEntry {
	id: string;
	term: string;
	language: string;
	romanization: string | null;
	meanings: GlossaryMeaning[];
}

export interface InviteInfo {
	code: string;
	created_by: string;
	created_at: string;
	used_by: string | null;
}

export type ApiErrorCode =
	| 'not_found'
	| 'bad_credentials'
	| 'wrong_password'
	| 'too_many_attempts'
	| 'registration_closed'
	| 'invite_required'
	| 'invalid_invite'
	| 'username_taken'
	| 'conflict'
	| 'source_unavailable'
	| 'plugin_not_found'
	| 'bad_plugin_artifact'
	| 'upstream_failed'
	| 'internal'
	| 'bad_request'
	| 'forbidden'
	| 'too_many_requests';

const apiErrorCodes: ReadonlySet<string> = new Set<ApiErrorCode>([
	'not_found',
	'bad_credentials',
	'wrong_password',
	'too_many_attempts',
	'registration_closed',
	'invite_required',
	'invalid_invite',
	'username_taken',
	'conflict',
	'source_unavailable',
	'plugin_not_found',
	'bad_plugin_artifact',
	'upstream_failed',
	'internal',
	'bad_request',
	'forbidden',
	'too_many_requests',
]);

export function isApiErrorCode(value: unknown): value is ApiErrorCode {
	return typeof value === 'string' && apiErrorCodes.has(value);
}

export class ApiError extends Error {
	constructor(
		public status: number,
		message: string,
		public code: ApiErrorCode | null = null,
		public retryAfterSeconds: number | null = null,
	) {
		super(message);
	}
}

export const API_BASE = (buildEnv as Record<string, string | undefined>).PUBLIC_API_URL ?? '';

let onUnauthorized: (() => void) | null = null;
export function setUnauthorizedHandler(handler: () => void) {
	onUnauthorized = handler;
}

const chapterContentCache = new Map<string, ChapterContent>();
function stashContent(chapterId: string, content: ChapterContent) {
	if (chapterContentCache.size >= 6) {
		const oldest = chapterContentCache.keys().next().value;
		if (oldest !== undefined) chapterContentCache.delete(oldest);
	}
	chapterContentCache.set(chapterId, content);
}

function retryAfterSeconds(response: Response): number | null {
	const header = response.headers.get('retry-after');
	if (header === null) return null;
	const seconds = Number.parseInt(header, 10);
	return Number.isNaN(seconds) ? null : seconds;
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
	const headers = new Headers(init?.headers);
	if (init?.body !== undefined && !headers.has('content-type')) {
		headers.set('content-type', 'application/json');
	}
	const { response, body, notModified } = await cachedRequest(`${API_BASE}${path}`, init, headers);
	if (notModified) return body as T;
	if (!response.ok) {
		const body = (await response.json().catch(() => ({
			error: response.statusText,
		}))) as {
			error?: string;
			code?: unknown;
		};
		if (response.status === 401 && !path.startsWith('/api/auth/')) onUnauthorized?.();
		throw new ApiError(
			response.status,
			body.error ?? 'request failed',
			isApiErrorCode(body.code) ? body.code : null,
			retryAfterSeconds(response),
		);
	}
	if (response.status === 204) return undefined as T;
	return body as T;
}

function get<T>(path: string) {
	return request<T>(path);
}
function post<T>(path: string, body?: unknown) {
	return request<T>(path, {
		method: 'POST',
		body: body === undefined ? undefined : JSON.stringify(body),
	});
}
function put<T>(path: string, body?: unknown) {
	return request<T>(path, {
		method: 'PUT',
		body: body === undefined ? undefined : JSON.stringify(body),
	});
}
function del<T>(path: string) {
	return request<T>(path, { method: 'DELETE' });
}

export function proxied(url: string, referer?: string): string {
	const query = new URLSearchParams({ url });
	if (referer) query.set('referer', referer);
	return `${API_BASE}/api/proxy?${query}`;
}

export interface TachiyomiImportReport {
	total: number;
	imported: number;
	chapters_marked_read: number;
	skipped: { title: string; reason: string }[];
}

export const api = {
	register: (username: string, password: string, inviteCode?: string) =>
		post<Session>('/api/auth/register', {
			username,
			password,
			...(inviteCode ? { invite_code: inviteCode } : {}),
		}),
	login: (username: string, password: string) =>
		post<Session>('/api/auth/login', { username, password }),
	logout: () => post('/api/auth/logout'),
	me: () => get<PublicUser>('/api/me'),
	sessions: (offset = 0, limit = PAGE_SIZE) =>
		get<Page<DeviceSession>>(`/api/me/sessions?${pageQuery(offset, limit)}`),
	revokeSession: (token: string) => del(`/api/me/sessions/${token}`),
	logoutEverywhere: () => del<{ ok: boolean; revoked_sessions: number }>('/api/me/sessions'),
	changePassword: (currentPassword: string, newPassword: string) =>
		post<{ ok: boolean; revoked_sessions: number }>('/api/me/password', {
			current_password: currentPassword,
			new_password: newPassword,
		}),
	resetUserPassword: (username: string, newPassword: string) =>
		post<{ ok: boolean; revoked_sessions: number }>('/api/admin/users/password', {
			username,
			new_password: newPassword,
		}),

	sources: () => get<SourceInfo[]>('/api/sources'),
	searchSource: (sourceId: string, query: string, page = 1) =>
		get<RemoteWorkSummary[]>(
			`/api/sources/${sourceId}/search?q=${encodeURIComponent(query)}&page=${page}`,
		),
	latestFromSource: (sourceId: string, page = 1) =>
		get<RemoteWorkSummary[]>(`/api/sources/${sourceId}/latest?page=${page}`),
	trendingFromSource: (sourceId: string, page = 1) =>
		get<RemoteWorkSummary[]>(`/api/sources/${sourceId}/trending?page=${page}`),

	importWork: (sourceId: string, remoteUrl: string) =>
		post<Work>('/api/works', { source_id: sourceId, remote_url: remoteUrl }),
	getWork: (workId: string) => get<WorkDetail>(`/api/works/${workId}`),
	requestRefresh: (workId: string) => post<{ queued: boolean }>(`/api/works/${workId}/refresh`),
	chapterContent: (chapterId: string) => {
		const cached = chapterContentCache.get(chapterId);
		if (cached) {
			return Promise.resolve(cached);
		}
		return get<ChapterContent>(`/api/chapters/${chapterId}`).then((content) => {
			stashContent(chapterId, content);
			return content;
		});
	},
	preloadChapter: (chapterId: string) => {
		if (chapterContentCache.has(chapterId)) return;
		api.chapterContent(chapterId).catch(() => undefined);
	},

	translationMode: () =>
		get<{ translation: { mode: string } }>('/api/me/capabilities').then((r) => r.translation.mode),
	saveTranslationSettings: (payload: { api_key: string; base_url?: string; model?: string }) =>
		put('/api/me/translation-settings', payload),
	clearTranslationSettings: () => del('/api/me/translation-settings'),
	translateChapter: (chapterId: string, to: string, from?: string) =>
		post<{ content: string; cached: boolean; matches: GlossaryEntry[] }>(
			`/api/chapters/${chapterId}/translate`,
			{ to, ...(from ? { from } : {}) },
		),

	trackersRegistry: () => get<{ trackers: TrackerInfo[] }>('/api/trackers'),
	myTrackerAccounts: () =>
		get<{ accounts: TrackerAccount[] }>('/api/me/trackers').then((r) => r.accounts),
	linkTracker: (id: string, payload: { token?: string; username?: string; password?: string }) =>
		put(`/api/me/trackers/${id}`, payload),
	unlinkTracker: (id: string) => del(`/api/me/trackers/${id}`),
	startTrackerOauth: (id: string, redirectUri: string) =>
		post<{ authorize_url: string }>(`/api/me/trackers/${id}/oauth/start`, {
			redirect_uri: redirectUri,
		}),

	workTracks: (workId: string) => get<WorkTrackLink[]>(`/api/works/${workId}/track`),
	bindWorkTrack: (workId: string, trackerId: string, remoteId: string) =>
		post<WorkTrackLink>(`/api/works/${workId}/track`, {
			tracker_id: trackerId,
			remote_id: remoteId,
		}),
	deleteWorkTrack: (workId: string, linkId: string) => del(`/api/works/${workId}/track/${linkId}`),
	refreshWorkTrack: (workId: string, linkId: string) =>
		put<WorkTrackLink>(`/api/works/${workId}/track/${linkId}`, null),

	glossaryForLanguage: (language: string) => get<GlossaryEntry[]>(`/api/glossary?lang=${language}`),
	createGlossaryEntry: (payload: {
		term: string;
		language: string;
		meaning: string;
		romanization?: string;
	}) => post<GlossaryEntry>('/api/glossary', payload),
	addGlossaryMeaning: (entryId: string, meaning: string) =>
		post<GlossaryMeaning>(`/api/glossary/${entryId}/meanings`, { meaning }),
	toggleGlossaryVote: (meaningId: string) =>
		put<{ voted: boolean }>(`/api/glossary/meanings/${meaningId}/vote`, null),

	markRead: (chapterId: string) => put<{ id: string }>(`/api/chapters/${chapterId}/read`),
	markUnread: (chapterId: string) => del(`/api/chapters/${chapterId}/read`),
	markChapters: (workId: string, chapterIds: string[], read: boolean) =>
		post<{ ok: boolean; chapters_read: number }>(`/api/works/${workId}/chapters/read`, {
			chapter_ids: chapterIds,
			read,
		}),
	furthestPosition: (workId: string) =>
		get<ReadingPosition | null>(`/api/works/${workId}/position`),
	positionsForWork: (workId: string) =>
		get<{ positions: ReadingPosition[] }>(`/api/works/${workId}/positions`),
	savePosition: (chapterId: string, page: number) =>
		put<{ chapter_id: string; page: number }>(`/api/chapters/${chapterId}/position`, { page }),
	clearPosition: (chapterId: string) =>
		del<{ chapter_id: string; cleared: boolean }>(`/api/chapters/${chapterId}/position`),

	continueReading: () => get<ContinueReadingItem[]>('/api/me/continue-reading'),

	library: async (
		after: string | null = null,
		limit = PAGE_SIZE,
		filter?: LibraryFilter,
	): Promise<LibraryPage> => {
		const query = new URLSearchParams(`limit=${limit}`);
		if (after) query.set('after', after);
		if (filter?.kind) query.set('kind', filter.kind);
		if (filter?.categoryId) query.set('category_id', filter.categoryId);
		const q = filter?.q?.trim();
		if (q) query.set('q', q);
		if (filter?.sort) query.set('sort', filter.sort);
		return get<LibraryPage>(`/api/library?${query}`);
	},
	allLibrary: async (): Promise<{ entries: [LibraryEntry, Work][]; categories: Category[] }> => {
		const entries: [LibraryEntry, Work][] = [];
		let categories: Category[] = [];
		let after: string | null = null;
		for (;;) {
			const page = await api.library(after, MAX_PAGE_SIZE);
			entries.push(...page.entries);
			categories = page.categories;
			if (page.next_cursor === null) return { entries, categories };
			after = page.next_cursor;
		}
	},
	setEntryCategory: (entryId: string, categoryId: string | null) =>
		put(`/api/library-entries/${entryId}/category`, { category_id: categoryId }),
	createCategory: (name: string) => post<Category>('/api/categories', { name }),
	deleteCategory: (categoryId: string) => del(`/api/categories/${categoryId}`),
	categories: () => get<Category[]>('/api/categories'),
	refreshAllLibrary: () => post<{ queued: number }>('/api/me/library/refresh-all', null),
	importBackup: (data: Record<string, unknown>) =>
		post<{ ok: boolean }>('/api/me/backup/import', data),
	importTachiyomiBackup: (file: File, sourceId: string) =>
		request<TachiyomiImportReport>(
			`/api/me/import/tachiyomi?${new URLSearchParams({ source_id: sourceId })}`,
			{ method: 'POST', body: file, headers: { 'content-type': 'application/octet-stream' } },
		),
	migrationPlan: (fromSource: string, toSource: string) =>
		post<{
			suggestions: {
				work_id: string;
				work_title: string;
				candidates: { title: string; remote_url: string }[];
			}[];
		}>('/api/me/migration/plan', { from_source: fromSource, to_source: toSource }),
	migrationApply: (
		toSource: string,
		pairs: { work_id: string; url: string }[],
		categoryId?: string | null,
	) =>
		post<{ moved: number; results: { from: string; to: string | null }[] }>(
			'/api/me/migration/apply',
			{
				to_source: toSource,
				category_id: categoryId ?? null,
				pairs,
			},
		),
	migrationCandidates: (workId: string, toSource: string) =>
		post<{ work_title: string; candidates: { title: string; remote_url: string }[] }>(
			'/api/me/migration/candidates',
			{ work_id: workId, to_source: toSource },
		),
	libraryOverview: () =>
		get<{ overview: { work_id: string; chapters_read: number; chapters_total: number }[] }>(
			'/api/me/library-overview',
		),
	history: (offset = 0, limit = PAGE_SIZE) =>
		get<HistoryPage>(`/api/me/history?${pageQuery(offset, limit)}`),
	updates: (offset = 0, limit = PAGE_SIZE) =>
		get<UpdatesPage>(`/api/me/updates?${pageQuery(offset, limit)}`),
	readingStats: () => get<ReadingStats>('/api/me/stats'),
	addToLibrary: (workId: string, categoryId?: string | null) =>
		put<LibraryEntry>('/api/library', { work_id: workId, category_id: categoryId ?? null }),
	removeFromLibrary: (workId: string) => del(`/api/library/${workId}`),

	pluginRepos: () => get<StoredRepo[]>('/api/plugin-repos'),
	addPluginRepo: (url: string) => post<StoredRepo>('/api/plugin-repos', { url }),
	removePluginRepo: (repoId: string) => del(`/api/plugin-repos/${repoId}`),
	pluginCatalog: () => get<CatalogEntry[]>('/api/plugins/catalog'),
	installPlugin: (pluginId: string, repoId?: string) =>
		put<unknown>(`/api/plugins/${pluginId}/install`, repoId ? { repo_id: repoId } : null),
	uninstallPlugin: (pluginId: string) => del(`/api/plugins/${pluginId}`),

	registrationMode: () => get<{ mode: RegistrationMode }>('/api/registration').then((r) => r.mode),
	setRegistrationMode: (mode: RegistrationMode) =>
		put<{ mode: RegistrationMode }>('/api/registration', { mode }),
	registrationAdminView: () =>
		get<{ mode: RegistrationMode; invites: InviteInfo[] }>('/api/registration/invites'),
	createInvite: () => post<InviteInfo>('/api/registration/invites'),
	deleteInvite: (code: string) => del(`/api/registration/invites/${code}`),
};
