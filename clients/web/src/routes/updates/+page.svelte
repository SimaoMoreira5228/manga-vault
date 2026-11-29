<script lang="ts">
import { api, proxied, type UpdateItem } from '$lib/api';
import Skeleton from '$lib/components/Skeleton.svelte';
import { dayLabel } from '$lib/day_label';
import { onWorkRefreshed } from '$lib/events.svelte';
import { PAGE_SIZE } from '$lib/page';

let items = $state<UpdateItem[]>([]);
let hasMore = $state(false);
let loading = $state(true);
let loadingMore = $state(false);
let loadError = $state<string | null>(null);
let refreshBusy = $state(false);
let refreshQueued = $state(false);

async function load() {
	loadError = null;
	loading = true;
	try {
		const page = await api.updates(0, PAGE_SIZE);
		items = page.items;
		hasMore = page.has_more;
	} catch (cause) {
		loadError = cause instanceof Error ? cause.message : 'Failed to load updates';
	} finally {
		loading = false;
	}
}

async function loadMore() {
	loadingMore = true;
	loadError = null;
	try {
		const page = await api.updates(items.length, PAGE_SIZE);
		items = [...items, ...page.items];
		hasMore = page.has_more;
	} catch (cause) {
		loadError = cause instanceof Error ? cause.message : 'Could not load more';
	} finally {
		loadingMore = false;
	}
}

async function checkAll() {
	refreshBusy = true;
	loadError = null;
	try {
		await api.refreshAllLibrary();
		refreshQueued = true;
		setTimeout(() => (refreshQueued = false), 4000);
	} catch (cause) {
		loadError = cause instanceof Error ? cause.message : 'Could not queue the refresh';
	} finally {
		refreshBusy = false;
	}
}

$effect(() => {
	load();
});

$effect(() => {
	return onWorkRefreshed(() => {
		load().catch(() => undefined);
	});
});
</script>

<div class="px-4 py-6 md:px-10 md:py-10">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<h1 class="font-display text-3xl font-bold md:text-4xl">Updates</h1>
		<button
			type="button"
			class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline disabled:opacity-50"
			disabled={refreshBusy}
			onclick={checkAll}
		>
			{refreshBusy ? 'Queuing…' : refreshQueued ? 'Queued' : 'Check all for updates'}
		</button>
	</div>
	<p class="body-md mt-2 text-on-surface-variant">
		New chapters found in your library after you added each work.
	</p>

	{#if loading}
		<div class="mt-8">
			<Skeleton
				variant="thumbs"
				count={8}
				label="Loading updates"
				layout="max-w-3xl divide-y divide-outline-variant/20 rounded-card border border-outline-variant/40 bg-surface-low"
			/>
		</div>
	{:else if loadError && items.length === 0}
		<div class="mt-16 text-center" role="alert">
			<p class="title-md text-error">Could not load updates</p>
			<p class="body-md mt-2 text-on-surface-variant">{loadError}</p>
			<button
				type="button"
				class="label-caps mt-4 rounded-card border border-primary/60 px-5 py-2.5 text-primary hover:border-primary"
				onclick={load}
			>
				Retry
			</button>
		</div>
	{:else}
		{#each items as item, index (item.chapter.id)}
			{@const day = dayLabel(item.chapter.created_at)}
			{#if index === 0 || dayLabel(items[index - 1].chapter.created_at) !== day}
				<h2
					class="title-md mt-10 max-w-3xl border-b border-outline-variant/30 pb-2 text-on-surface-variant"
				>
					{day}
				</h2>
			{/if}
			<a
				href="/reader/{item.chapter.id}?work={item.work.id}"
				class="mt-3 flex max-w-3xl items-center gap-4 rounded-card border border-outline-variant/40 bg-surface-low px-4 py-3 hover:border-outline {item.read
					? 'opacity-60'
					: ''}"
			>
				{#if item.work.cover_url}
					<img
						src={proxied(item.work.cover_url, item.work.remote_url)}
						alt=""
						loading="lazy"
						class="h-16 w-11 shrink-0 rounded object-cover"
					>
				{:else}
					<span class="h-16 w-11 shrink-0 rounded bg-surface-high"></span>
				{/if}
				<span class="min-w-0 flex-1">
					<p class="title-md truncate">{item.work.title}</p>
					<p class="body-md truncate text-on-surface-variant">{item.chapter.title}</p>
				</span>
				<span
					class={`label-caps shrink-0 rounded px-2 py-0.5 uppercase ${item.work.kind === 'novel'
						? 'bg-secondary-tint text-secondary'
						: 'bg-primary/15 text-primary'}`}
				>
					{item.read ? 'read' : item.work.kind}
				</span>
			</a>
		{:else}
			<p class="body-md mt-8 text-on-surface-variant">
				Nothing new yet: when a source publishes a chapter for a work in your library it shows up
				here.
			</p>
		{/each}

		{#if loadError}
			<p class="body-md mt-4 text-error" role="alert">{loadError}</p>
		{/if}

		{#if hasMore}
			<button
				type="button"
				class="label-caps mt-8 rounded-card border border-outline-variant/60 px-6 py-2.5 hover:border-outline disabled:opacity-50"
				disabled={loadingMore}
				onclick={loadMore}
			>
				{loadingMore ? 'Loading…' : 'Load more'}
			</button>
		{/if}
	{/if}
</div>
