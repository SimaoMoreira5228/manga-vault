<script lang="ts">
import { goto } from '$app/navigation';
import type { TrackerAccount, WorkTrackLink } from '$lib/api';
import {
	api,
	type Category,
	type Chapter,
	type LibraryEntry,
	proxied,
	type SourceInfo,
	type Work,
} from '$lib/api';
import Skeleton from '$lib/components/Skeleton.svelte';
import { onWorkRefreshed } from '$lib/events.svelte';
import IconArrowBack from '~icons/material-symbols/arrow-back';
import IconBookmarkAdd from '~icons/material-symbols/bookmark-add';
import IconBookmarkAdded from '~icons/material-symbols/bookmark-added';
import IconBrush from '~icons/material-symbols/brush';
import IconCheckCircle from '~icons/material-symbols/check-circle';
import IconEdit from '~icons/material-symbols/edit';
import IconMenuBook from '~icons/material-symbols/menu-book';
import IconOpenInNew from '~icons/material-symbols/open-in-new';
import IconPublic from '~icons/material-symbols/public';
import IconSync from '~icons/material-symbols/sync';

let { params }: { params: { id: string } } = $props();

let work = $state<Work | null>(null);
let chapters = $state<Chapter[]>([]);
let readIds = $state<Set<string>>(new Set());
const CHUNK_SIZE = 250;
let renderedCount = $state(CHUNK_SIZE);
let newestFirst = $state(false);
let unreadOnly = $state(false);
let sentinel: HTMLDivElement | undefined = $state();

function persistListPrefs() {
	try {
		localStorage.setItem('mv-chapter-list', JSON.stringify({ newestFirst, unreadOnly }));
	} catch {}
}

{
	const saved = (() => {
		try {
			return JSON.parse(localStorage.getItem('mv-chapter-list') ?? '{}');
		} catch {
			return {};
		}
	})();
	newestFirst = saved.newestFirst === true;
	unreadOnly = saved.unreadOnly === true;
}
let libraryEntry = $state<LibraryEntry | null>(null);
let categories = $state<Category[]>([]);
let actionError = $state<string | null>(null);
let refreshQueued = $state(false);
let freshChapters = $state(false);
let trackAccounts = $state<TrackerAccount[]>([]);
let trackLinks = $state<WorkTrackLink[]>([]);
let trackPicked = $state<string>('');
let trackTrackerId = $state<string>('');
let trackBusy = $state(false);
let expandedDescription = $state(false);
let busy = $state<string | null>(null);
let loading = $state(true);
let loadError = $state<string | null>(null);

let sources = $state<SourceInfo[]>([]);
let showMigrate = $state(false);
let migrateTarget = $state('');
let migrateCandidates: { title: string; remote_url: string }[] = $state([]);
let migratePicked = $state('');
let migrateBusy = $state(false);
let migrateMessage = $state<string | null>(null);

const nextChapter = $derived(chapters.find((chapter) => !readIds.has(chapter.id)) ?? null);
const uniqueGenres = $derived([...new Set(work?.genres ?? [])]);

$effect(() => {
	load(params.id);
});

$effect(() => {
	return onWorkRefreshed((workId) => {
		if (workId !== params.id) return;
		freshChapters = true;
		load(params.id).catch(() => undefined);
	});
});

async function load(id: string) {
	freshChapters = false;
	loadError = null;
	try {
		const data = await api.getWork(id);
		work = data.work;
		chapters = data.chapters;
		readIds = new Set(data.read_chapter_ids);
		renderedCount = CHUNK_SIZE;

		libraryEntry = data.library_entry;

		const [libraryCategories, accounts, links] = await Promise.all([
			api.categories().catch(() => [] as Category[]),
			api.myTrackerAccounts().catch(() => [] as TrackerAccount[]),
			api.workTracks(id).catch(() => [] as WorkTrackLink[]),
		]);
		categories = libraryCategories;
		trackAccounts = accounts;
		trackLinks = links;
		trackTrackerId ||= accounts[0]?.tracker_id ?? '';
	} catch (cause) {
		loadError = cause instanceof Error ? cause.message : 'Failed to load this work';
	} finally {
		loading = false;
	}
}

async function toggleLibrary() {
	if (!work) return;
	busy = 'library';
	actionError = null;
	try {
		if (libraryEntry) {
			await api.removeFromLibrary(work.id);
			libraryEntry = null;
		} else {
			libraryEntry = await api.addToLibrary(work.id);
		}
	} catch (cause) {
		actionError = cause instanceof Error ? cause.message : 'Could not update your library';
	} finally {
		busy = null;
	}
}

async function changeCategory(categoryId: string | null) {
	if (!libraryEntry) return;
	actionError = null;
	try {
		await api.setEntryCategory(libraryEntry.id, categoryId);
		libraryEntry = { ...libraryEntry, category_id: categoryId };
	} catch (cause) {
		actionError = cause instanceof Error ? cause.message : 'Could not change the category';
	}
}

async function queueRefresh() {
	if (!work) return;
	actionError = null;
	try {
		await api.requestRefresh(work.id);
		refreshQueued = true;
		setTimeout(() => (refreshQueued = false), 4000);
	} catch (cause) {
		actionError = cause instanceof Error ? cause.message : 'Could not queue a refresh';
	}
}

async function bindTrack() {
	if (!trackPicked.trim() || !trackTrackerId) return;
	trackBusy = true;
	try {
		const link = await api.bindWorkTrack(params.id, trackTrackerId, trackPicked.trim());
		trackLinks = [...trackLinks, link];
		trackPicked = '';
	} finally {
		trackBusy = false;
	}
}

async function unbindTrack(linkId: string) {
	await api.deleteWorkTrack(params.id, linkId);
	trackLinks = trackLinks.filter((link) => link.id !== linkId);
}

async function refreshTrack(linkId: string) {
	await api.refreshWorkTrack(params.id, linkId);
	trackLinks = await api.workTracks(params.id);
}

const orderedChapters = $derived(newestFirst ? [...chapters].reverse() : chapters);
const filteredChapters = $derived(
	unreadOnly ? orderedChapters.filter((chapter) => !readIds.has(chapter.id)) : orderedChapters,
);
const visibleChapters = $derived(filteredChapters.slice(0, renderedCount));
const firstUnreadIndex = $derived(chapters.findIndex((chapter) => !readIds.has(chapter.id)));
const unreadCount = $derived(chapters.length - readIds.size);

function anchorHasWork(anchorIndex: number, read: boolean): boolean {
	const anchor = filteredChapters[anchorIndex];
	if (!anchor) return true;
	return !filteredChapters
		.slice(0, anchorIndex)
		.some((chapter) => readIds.has(chapter.id) !== read);
}

$effect(() => {
	if (!sentinel) return;
	const observer = new IntersectionObserver((entries) => {
		if (!entries[0]?.isIntersecting) return;
		renderedCount = Math.min(filteredChapters.length, renderedCount + CHUNK_SIZE);
	});
	observer.observe(sentinel);
	return () => observer.disconnect();
});

function setListPrefs(patch: { newestFirst?: boolean; unreadOnly?: boolean }) {
	if (patch.newestFirst !== undefined) newestFirst = patch.newestFirst;
	if (patch.unreadOnly !== undefined) unreadOnly = patch.unreadOnly;
	renderedCount = CHUNK_SIZE;
	persistListPrefs();
}

function jumpToChapter(chapterId: string) {
	const index = filteredChapters.findIndex((chapter) => chapter.id === chapterId);
	if (index < 0) return;
	if (index >= renderedCount)
		renderedCount = Math.min(filteredChapters.length, index + CHUNK_SIZE / 2);
	requestAnimationFrame(() => {
		document.getElementById(`chapter-${chapterId}`)?.scrollIntoView({ block: 'center' });
	});
}

function withReadState(ids: string[], read: boolean): Set<string> {
	const next = new Set(readIds);
	for (const id of ids) {
		if (read) next.add(id);
		else next.delete(id);
	}
	return next;
}

async function setChaptersRead(ids: string[], read: boolean) {
	if (ids.length === 0) return;
	const previous = readIds;
	readIds = withReadState(ids, read);
	actionError = null;
	try {
		if (ids.length === 1) {
			if (read) await api.markRead(ids[0]);
			else await api.markUnread(ids[0]);
		} else {
			await api.markChapters(params.id, ids, read);
		}
	} catch (cause) {
		readIds = previous;
		actionError = cause instanceof Error ? cause.message : 'Could not update read state';
	}
}

function markDirection(anchorIndex: number, read: boolean) {
	const pending = filteredChapters
		.slice(0, anchorIndex)
		.filter((chapter) => read !== readIds.has(chapter.id))
		.map((chapter) => chapter.id);
	return setChaptersRead(pending, read);
}

function markEverything(read: boolean) {
	const pending = chapters
		.filter((chapter) => read !== readIds.has(chapter.id))
		.map((chapter) => chapter.id);
	return setChaptersRead(pending, read);
}

async function openMigrate() {
	showMigrate = true;
	migrateTarget = '';
	migrateCandidates = [];
	migratePicked = '';
	migrateMessage = null;
	if (sources.length === 0) {
		sources = await api.sources().catch(() => []);
	}
}

async function findMigrateMatches() {
	if (!migrateTarget || !work) return;
	migrateBusy = true;
	migrateMessage = null;
	try {
		const result = await api.migrationCandidates(work.id, migrateTarget);
		migrateCandidates = result.candidates;
		migratePicked = result.candidates[0]?.remote_url ?? '';
		migrateMessage =
			migrateCandidates.length > 0
				? `${migrateCandidates.length} matches found`
				: 'No matches on that source';
	} catch (cause) {
		migrateMessage = cause instanceof Error ? cause.message : 'search failed';
	} finally {
		migrateBusy = false;
	}
}

async function applyMigrate() {
	if (!work || !migratePicked) return;
	migrateBusy = true;
	try {
		const result = await api.migrationApply(migrateTarget, [
			{ work_id: work.id, url: migratePicked },
		]);
		const mapped = result.results.find((entry) => entry.from === work?.id);
		if (mapped?.to) {
			goto(`/work/${mapped.to}`);
			return;
		}
		migrateMessage = 'Migration failed for this work';
	} catch (cause) {
		migrateMessage = cause instanceof Error ? cause.message : 'migration failed';
	} finally {
		migrateBusy = false;
	}
}

function goBack(event: MouseEvent) {
	if (window.history.length <= 1) return;
	event.preventDefault();
	window.history.back();
}

function chapterDate(chapter: Chapter): string {
	return chapter.released_at ? new Date(chapter.released_at).toLocaleDateString() : '';
}
</script>

<div class="px-4 py-6 md:px-10 md:py-10">
	<a
		href="/library"
		class="label-caps flex items-center gap-2 text-outline hover:text-primary"
		onclick={goBack}
	>
		<IconArrowBack class="size-4" />
		Back
	</a>

	{#if loading}
		<div class="mt-8">
			<Skeleton
				variant="chapters"
				count={8}
				label="Loading chapters"
				layout="divide-y divide-outline-variant/20 overflow-hidden rounded-card border border-outline-variant/40 bg-surface-low"
			/>
		</div>
	{:else if loadError}
		<div class="mt-8 rounded-xl border border-error/40 bg-surface-low p-6 text-center" role="alert">
			<p class="title-md text-error">Could not load this work</p>
			<p class="body-md mt-2 text-on-surface-variant">{loadError}</p>
			<button
				type="button"
				class="label-caps mt-4 rounded-card border border-primary/60 px-5 py-2.5 text-primary hover:border-primary"
				onclick={() => load(params.id)}
			>
				Retry
			</button>
		</div>
	{:else if work}
		<div
			class="mt-8 grid items-start gap-8 lg:grid-cols-[16rem_1fr] xl:grid-cols-[18rem_1fr_20rem]"
		>
			<div class="self-start overflow-hidden rounded-xl border border-outline-variant/40">
				{#if work.cover_url}
					<img
						src={proxied(work.cover_url, work.remote_url)}
						alt={work.title}
						class="aspect-2/3 w-full object-cover"
					>
				{:else}
					<div class="grid aspect-2/3 place-items-center bg-surface-high font-display text-xl">
						no cover
					</div>
				{/if}
			</div>

			<div class="min-w-0">
				<h1 class="font-display text-4xl font-bold md:text-5xl">{work.title}</h1>
				{#if work.alternative_names.length > 0}
					<p class="body-md mt-2 text-on-surface-variant">
						Also known as {work.alternative_names.slice(0, 3).join(' · ')}
					</p>
				{/if}
				<div class="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2">
					<span
						class={`label-caps rounded px-2.5 py-1 uppercase ${work.kind === 'novel'
							? 'bg-secondary-tint text-secondary'
							: 'bg-primary/15 text-primary'}`}
					>
						{work.kind}
					</span>
					{#if work.status}
						<span
							class="label-caps rounded bg-surface-highest px-2.5 py-1 text-on-surface-variant capitalize"
						>
							{work.status}
						</span>
					{/if}
					{#if work.authors.length > 0}
						<p class="label-caps flex items-center gap-1.5 text-outline-variant">
							<IconEdit class="size-3.5" />
							Author: <span class="text-on-surface">{work.authors.join(', ')}</span>
						</p>
					{/if}
					{#if work.artists.length > 0}
						<p class="label-caps flex items-center gap-1.5 text-outline-variant">
							<IconBrush class="size-3.5" />
							Artist: <span class="text-on-surface">{work.artists.join(', ')}</span>
						</p>
					{/if}
					<p class="label-caps flex items-center gap-1.5 text-outline-variant">
						<IconPublic class="size-3.5" />
						Source: <span class="text-on-surface">{work.source_id}</span>
					</p>
					<a
						href={work.remote_url}
						target="_blank"
						rel="noreferrer"
						class="label-caps flex items-center gap-1.5 text-outline-variant hover:text-primary"
					>
						<IconOpenInNew class="size-3.5" />
						Open original
					</a>
				</div>

				<div class="mt-6 flex flex-wrap items-center gap-3">
					{#if nextChapter}
						<a
							href="/reader/{nextChapter.id}?work={work.id}"
							class="label-caps flex items-center gap-2 rounded-card bg-primary-container px-6 py-3.5 font-semibold text-on-primary-container"
						>
							<IconMenuBook class="size-5" />
							Read Chapter {chapters.findIndex((chapter) => chapter.id === nextChapter.id) + 1}
						</a>
					{:else if chapters.length > 0}
						<button
							type="button"
							disabled
							class="label-caps flex items-center gap-2 rounded-card border border-outline-variant/40 px-6 py-3.5 text-on-surface-variant opacity-70"
						>
							<IconCheckCircle class="size-5" />
							All chapters read
						</button>
					{/if}
					<button
						type="button"
						class="label-caps flex items-center gap-2 rounded-card border border-outline-variant/60 px-6 py-3.5 transition-colors hover:border-outline disabled:opacity-50"
						onclick={toggleLibrary}
						disabled={busy === 'library'}
					>
						{#if libraryEntry}
							<IconBookmarkAdded class="size-5" />
						{:else}
							<IconBookmarkAdd class="size-5" />
						{/if}
						{libraryEntry ? 'In Library' : 'Add to Library'}
					</button>
					{#if libraryEntry && categories.length > 0}
						<select
							value={libraryEntry.category_id ?? ''}
							onchange={(event) => changeCategory(event.currentTarget.value || null)}
							aria-label="Library category"
							class="label-caps rounded-card border border-outline-variant/60 bg-surface-container px-3 py-3.5 outline-none focus:border-primary"
						>
							<option value="">No category</option>
							{#each categories as category (category.id)}
								<option value={category.id}>{category.name}</option>
							{/each}
						</select>
					{/if}
				</div>
				{#if actionError}
					<p class="body-md mt-3 text-error" role="alert">{actionError}</p>
				{/if}

				{#if uniqueGenres.length > 0}
					<ul class="mt-6 flex flex-wrap gap-2">
						{#each uniqueGenres as genre (genre)}
							<li
								class="mono-label rounded-full border border-outline-variant/60 px-3 py-1.5 uppercase"
							>
								{genre}
							</li>
						{/each}
					</ul>
				{/if}

				{#if work.description}
					<p
						class="body-lg mt-6 max-w-prose text-on-surface-variant"
						class:line-clamp-4={!expandedDescription}
					>
						{work.description}
					</p>
					{#if work.description.length > 240}
						<button
							type="button"
							class="label-caps mt-2 text-primary"
							onclick={() => (expandedDescription = !expandedDescription)}
						>
							{expandedDescription ? 'Show less' : 'Read more'}
						</button>
					{/if}
				{/if}
			</div>

			<aside class="lg:col-span-2 xl:col-span-1">
				<div class="rounded-xl border border-outline-variant/40 bg-surface-low p-5">
					<h2 class="title-md flex items-center gap-2">
						<IconSync class="size-5 text-primary" />
						Source Sync
					</h2>
					<p class="mono-label mt-3 text-on-surface-variant">
						Last checked {new Date(work.updated_at).toLocaleString()}
					</p>
					<button
						type="button"
						class="label-caps mt-4 w-full rounded-card border border-outline-variant/60 py-2.5 hover:border-outline"
						onclick={queueRefresh}
					>
						Check for updates
					</button>
					<button
						type="button"
						class="label-caps mt-2 w-full rounded-card border border-outline-variant/60 py-2.5 hover:border-outline"
						onclick={openMigrate}
					>
						Migrate to another source
					</button>
					{#if refreshQueued}
						<p class="label-caps mt-3 flex items-center gap-1 text-secondary">
							<IconCheckCircle class="size-3.5" />
							Queued
						</p>
					{/if}
					<div class="mt-6 rounded-card border border-outline-variant/40 bg-surface-low p-4">
						<h3 class="label-caps text-on-surface-variant">Tracking</h3>
						{#if trackAccounts.length === 0}
							<p class="body-md mt-3 text-on-surface-variant">
								No trackers linked. Link one in
								<a href="/settings" class="text-primary hover:underline">Settings</a>.
							</p>
						{:else}
							{#if trackLinks.length === 0}
								<p class="body-md mt-3 text-on-surface-variant">Not tracked on any service yet.</p>
							{:else}
								<ul class="mt-3 space-y-2">
									{#each trackLinks as link (link.id)}
										<li class="flex items-center justify-between gap-2">
											<span class="body-md">
												{link.tracker_id}: {link.remote_title}
												· ch. {link.last_chapters_synced ?? 0}
											</span>
											<span class="flex gap-2">
												<button
													type="button"
													class="mono-label hover:text-primary"
													onclick={() => refreshTrack(link.id)}
												>
													sync
												</button>
												<button
													type="button"
													class="mono-label uppercase text-error hover:underline"
													onclick={() => unbindTrack(link.id)}
												>
													unbind
												</button>
											</span>
										</li>
									{/each}
								</ul>
							{/if}
							<label class="body-md mt-3 block text-on-surface-variant">
								Tracker
								<select
									bind:value={trackTrackerId}
									class="mt-1 w-full rounded-card border border-outline-variant/60 bg-surface-container px-3 py-2 outline-none focus:border-primary"
								>
									{#each trackAccounts as account (account.tracker_id)}
										<option value={account.tracker_id}>{account.tracker_id}</option>
									{/each}
								</select>
							</label>
							<label class="body-md mt-3 block text-on-surface-variant">
								Remote media id
								<input
									bind:value={trackPicked}
									placeholder="e.g. 30013"
									class="mt-1 w-full rounded-card border border-outline-variant/60 bg-surface-container px-3 py-2 outline-none focus:border-primary"
								>
							</label>
							<button
								type="button"
								disabled={trackBusy || !trackPicked.trim() || !trackTrackerId}
								class="label-caps mt-2 w-full rounded-card border border-primary/60 py-2 text-primary hover:border-primary disabled:opacity-40"
								onclick={bindTrack}
							>
								Bind
							</button>
						{/if}
					</div>
					{#if freshChapters}
						<button
							type="button"
							class="label-caps mt-3 flex w-full items-center gap-1 rounded-card border border-secondary/60 px-3 py-2 text-secondary hover:border-secondary"
							onclick={() => load(params.id)}
						>
							<IconCheckCircle class="size-3.5" />
							New chapters available
						</button>
					{/if}
				</div>
			</aside>
		</div>

		<section class="mt-12 max-w-3xl" aria-labelledby="chapters-heading">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<h2 id="chapters-heading" class="title-lg">
					Chapters <span class="text-on-surface-variant">({chapters.length})</span>
					{#if unreadCount > 0}
						<span class="mono-label text-secondary">{unreadCount} unread</span>
					{/if}
				</h2>
				<div class="flex flex-wrap items-center gap-2">
					<button
						type="button"
						aria-pressed={newestFirst}
						class="label-caps rounded-card border px-3 py-1.5 {newestFirst
							? 'border-primary text-primary'
							: 'border-outline-variant/60 text-on-surface-variant hover:border-outline'}"
						onclick={() => setListPrefs({ newestFirst: !newestFirst })}
					>
						{newestFirst ? 'Newest first' : 'Oldest first'}
					</button>
					<button
						type="button"
						aria-pressed={unreadOnly}
						class="label-caps rounded-card border px-3 py-1.5 {unreadOnly
							? 'border-primary text-primary'
							: 'border-outline-variant/60 text-on-surface-variant hover:border-outline'}"
						onclick={() => setListPrefs({ unreadOnly: !unreadOnly })}
					>
						Unread only
					</button>
					{#if firstUnreadIndex >= 0}
						<button
							type="button"
							class="label-caps rounded-card border border-primary/60 px-3 py-1.5 text-primary hover:border-primary"
							onclick={() =>
								jumpToChapter(
									chapters[firstUnreadIndex]?.id ?? '',
								)}
						>
							First unread
						</button>
					{/if}
					<button
						type="button"
						class="label-caps rounded-card border border-outline-variant/60 px-3 py-1.5 text-on-surface-variant hover:border-outline"
						onclick={() => jumpToChapter(filteredChapters[filteredChapters.length - 1]?.id ?? '')}
					>
						Latest
					</button>
					{#if unreadCount > 0}
						<button
							type="button"
							class="label-caps rounded-card border border-outline-variant/60 px-3 py-1.5 text-on-surface-variant hover:border-outline"
							onclick={() => markEverything(true)}
						>
							Mark all read
						</button>
					{:else if chapters.length > 0}
						<button
							type="button"
							class="label-caps rounded-card border border-outline-variant/60 px-3 py-1.5 text-on-surface-variant hover:border-outline"
							onclick={() => markEverything(false)}
						>
							Mark all unread
						</button>
					{/if}
				</div>
			</div>
			{#if renderedCount < chapters.length}
				<p class="mono-label mt-2 text-on-surface-variant">
					Showing {renderedCount} of {filteredChapters.length}{unreadOnly ? ' unread' : ''}
					— scroll for more
				</p>
			{/if}

			<ol
				class="mt-4 divide-y divide-outline-variant/20 overflow-hidden rounded-card border border-outline-variant/40 bg-surface-low"
			>
				{#each visibleChapters as chapter, index (chapter.id)}
					<li
						id={`chapter-${chapter.id}`}
						class="group flex items-center gap-4 px-4 py-3 {index === firstUnreadIndex && nextChapter?.id === chapter.id
							? 'bg-surface-container'
							: ''}"
					>
						<span class="relative flex h-5 w-5 shrink-0 items-center justify-center">
							<input
								type="checkbox"
								checked={readIds.has(chapter.id)}
								aria-label={`${readIds.has(chapter.id) ? 'Mark as unread' : 'Mark as read'}: ${chapter.title}`}
								class="peer size-5 appearance-none rounded-full border border-outline-variant/60 checked:border-primary checked:bg-primary focus-visible:outline focus-visible:outline-2 focus-visible:outline-primary"
								onchange={(event) => setChaptersRead([chapter.id], event.currentTarget.checked)}
							>
							<IconCheckCircle
								class="pointer-events-none absolute inset-0 hidden size-5 text-on-primary peer-checked:block"
							/>
						</span>
						<a href="/reader/{chapter.id}?work={work.id}" class="min-w-0 flex-1 hover:text-primary">
							<span class="block truncate body-md">
								{chapter.title}
							</span>
							{#if chapter.scanlation_group || chapterDate(chapter)}
								<span class="mono-label block truncate text-on-surface-variant">
									{[chapter.scanlation_group, chapterDate(chapter)].filter(Boolean).join(' · ')}
								</span>
							{/if}
						</a>
						<a
							href={chapter.remote_url}
							target="_blank"
							rel="noreferrer"
							aria-label="Open {chapter.title} on the source site"
							class="shrink-0 text-outline-variant hover:text-primary"
						>
							<IconOpenInNew class="size-4" />
						</a>
						<span
							class="flex shrink-0 gap-3 md:hidden md:group-focus-within:flex md:group-hover:flex"
						>
							<button
								type="button"
								title="Mark all chapters above as read"
								class="mono-label items-center gap-1 text-primary uppercase hover:underline disabled:hidden"
								disabled={anchorHasWork(index, true)}
								onclick={() => markDirection(index, true)}
							>
								read ↑
							</button>
							<button
								type="button"
								title="Mark all chapters above as unread"
								class="mono-label items-center gap-1 text-error uppercase hover:underline disabled:hidden"
								disabled={anchorHasWork(index, false)}
								onclick={() => markDirection(index, false)}
							>
								unread ↑
							</button>
						</span>
					</li>
				{:else}
					<li class="mono-label px-4 py-6 text-center text-on-surface-variant">
						No chapters imported yet: check for updates
					</li>
				{/each}
			</ol>
			{#if renderedCount < filteredChapters.length}
				<div bind:this={sentinel} class="h-1" aria-hidden="true"></div>
			{/if}
		</section>
	{/if}

	{#if showMigrate && work}
		<div
			class="fixed inset-0 z-40 grid place-items-center bg-black/70 p-4"
			role="dialog"
			aria-modal="true"
			aria-labelledby="migration-title"
			tabindex="-1"
			onclick={(event) => {
				if (event.target === event.currentTarget) showMigrate = false;
			}}
			onkeydown={(e) => { if (e.key === 'Escape') showMigrate = false; }}
		>
			<div class="w-full max-w-xl rounded-xl border border-outline-variant/40 bg-surface-low p-6">
				<h2 id="migration-title" class="title-lg">Migrate “{work.title}”</h2>
				<p class="body-md mt-1 text-on-surface-variant">
					Pick a target source; read chapters carry over. The original entry is removed.
				</p>

				<div class="mt-5 flex flex-wrap gap-3">
					<select
						bind:value={migrateTarget}
						class="min-w-0 flex-1 rounded-card border border-outline-variant/60 bg-surface-container px-3 py-2 outline-none focus:border-primary"
					>
						<option value="">target source…</option>
						{#each sources.filter((source) => source.id !== work?.source_id) as source (source.id)}
							<option value={source.id}>{source.name}</option>
						{/each}
					</select>
					<button
						type="button"
						disabled={!migrateTarget || migrateBusy}
						class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline disabled:opacity-40"
						onclick={findMigrateMatches}
					>
						Find matches
					</button>
				</div>

				{#if migrateCandidates.length > 0}
					<ul class="mt-4 space-y-1.5">
						{#each migrateCandidates as candidate (candidate.remote_url)}
							<li>
								<label
									class="flex cursor-pointer items-center gap-3 rounded-card border px-3 py-2 {migratePicked ===
									candidate.remote_url
										? 'border-primary bg-surface-container'
										: 'border-outline-variant/40 hover:border-outline'}"
								>
									<input
										type="radio"
										name="migration-candidate"
										value={candidate.remote_url}
										bind:group={migratePicked}
									>
									<span class="body-md min-w-0 flex-1 truncate">{candidate.title}</span>
								</label>
							</li>
						{/each}
					</ul>
				{/if}

				{#if migrateMessage}
					<p class="mono-label mt-3 text-on-surface-variant">{migrateMessage}</p>
				{/if}

				<div class="mt-6 flex justify-end gap-3">
					<button
						type="button"
						class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline"
						onclick={() => (showMigrate = false)}
					>
						Cancel
					</button>
					<button
						type="button"
						disabled={!migratePicked || migrateBusy}
						class="label-caps rounded-card bg-primary-container px-5 py-2 font-semibold text-on-primary-container disabled:opacity-40"
						onclick={applyMigrate}
					>
						{migrateBusy ? 'Migrating…' : 'Migrate'}
					</button>
				</div>
			</div>
		</div>
	{/if}
</div>
