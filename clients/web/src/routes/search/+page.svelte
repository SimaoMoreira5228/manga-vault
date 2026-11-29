<script lang="ts">
import { goto } from '$app/navigation';
import { api, type RemoteWorkSummary, type SourceInfo } from '$lib/api';
import ImportProgress from '$lib/components/ImportProgress.svelte';
import SeriesCard from '$lib/components/SeriesCard.svelte';
import Skeleton from '$lib/components/Skeleton.svelte';
import { SEARCH_INPUT_ID } from '$lib/keyboard_shortcuts';

let sources = $state<SourceInfo[]>([]);
let sourcesState = $state<'loading' | 'ready' | 'error'>('loading');
let sourcesError = $state<string | null>(null);
let sourcesPromise: Promise<void> | null = null;
let selected = $state<string | null>(null);
let query = $state('');
let page = $state(1);
let results = $state<RemoteWorkSummary[]>([]);
let grouped = $state<{ source: SourceInfo; hits: RemoteWorkSummary[] }[]>([]);
let busy = $state<string | null>(null);
let searched = $state(false);
let searching = $state(false);
let error = $state<string | null>(null);

const isAllSources = $derived(selected === 'all');
const selectedKind = $derived(sources.find((source) => source.id === selected)?.kind ?? null);

function ensureSources(): Promise<void> {
	sourcesPromise ??= api
		.sources()
		.then((all) => {
			sources = all;
			selected ??= all[0]?.id ?? null;
			sourcesState = 'ready';
		})
		.catch((cause) => {
			sourcesPromise = null;
			sourcesState = 'error';
			sourcesError = cause instanceof Error ? cause.message : 'Could not load the source list';
		});
	return sourcesPromise;
}

$effect(() => {
	ensureSources();
});

async function submit(event: SubmitEvent) {
	event.preventDefault();
	const text = query.trim();
	if (!text) {
		error = 'Enter something to search for';
		return;
	}
	error = null;
	searching = true;
	await ensureSources();
	if (sourcesState !== 'ready') {
		searching = false;
		error = sourcesError ?? 'Could not load the source list';
		return;
	}
	if (!selected) {
		searching = false;
		error =
			sources.length === 0
				? 'No sources are configured on this server'
				: 'Choose a source to search';
		return;
	}
	page = 1;
	await runSearch();
}

async function changePage(delta: number) {
	if (!selected) return;
	page += delta;
	await runSearch();
}

async function runSearch() {
	error = null;
	searched = false;
	results = [];
	grouped = [];
	const text = query.trim();
	searching = true;
	try {
		if (isAllSources) {
			const settled = await Promise.allSettled(
				sources.map(async (source) => ({
					source,
					hits: await api.searchSource(source.id, text, page),
				})),
			);
			grouped = settled
				.flatMap((entry) => (entry.status === 'fulfilled' ? [entry.value] : []))
				.filter((group) => group.hits.length > 0)
				.sort((a, b) => b.hits.length - a.hits.length);
			results = [];
			const failures = settled.filter((entry) => entry.status === 'rejected').length;
			if (failures > 0 && grouped.length === 0) {
				error = `all ${failures} sources failed to respond`;
			}
			searched = true;
			return;
		}
		results = await api.searchSource(selected as string, query.trim(), page);
		searched = true;
	} catch (cause) {
		results = [];
		error = cause instanceof Error ? cause.message : 'search failed';
		searched = true;
	} finally {
		searching = false;
	}
}

async function importAndOpen(remoteUrl: string) {
	if (!selected) return;
	busy = remoteUrl;
	error = null;
	try {
		const sourceId = isAllSources
			? (grouped.find((group) => group.hits.some((hit) => hit.remote_url === remoteUrl))?.source
					.id ?? selected)
			: selected;
		const work = await api.importWork(sourceId as string, remoteUrl);
		await goto(`/work/${work.id}`);
	} catch (cause) {
		error = cause instanceof Error ? cause.message : 'import failed';
	} finally {
		busy = null;
	}
}
</script>

<div class="px-4 py-6 md:px-10 md:py-10" inert={busy !== null}>
	<h1 class="font-display text-3xl font-bold md:text-4xl">Search archive</h1>

	<form class="mt-6 flex flex-wrap gap-3" onsubmit={submit}>
		<input
			type="search"
			id={SEARCH_INPUT_ID}
			placeholder="Search archive…"
			bind:value={query}
			class="min-w-0 flex-1 rounded-card border border-outline-variant/60 bg-surface-container px-4 py-3 outline-none focus:border-primary"
		>
		<select
			bind:value={selected}
			class="rounded-card border border-outline-variant/60 bg-surface-container px-4 py-3 outline-none focus:border-primary"
		>
			<option value="all">All sources</option>
			{#each sources as source (source.id)}
				<option value={source.id}>{source.name} · {source.kind}</option>
			{/each}
		</select>
		<button
			type="submit"
			class="label-caps rounded-card bg-primary-container px-6 py-3 font-semibold text-on-primary-container"
		>
			Search
		</button>
	</form>

	{#if searching}
		<div class="mt-8">
			<Skeleton
				variant="cards"
				count={12}
				label={`Searching ${sources.length} sources`}
				layout="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-5"
			/>
		</div>
	{/if}

	{#if sourcesState === 'loading'}
		<p class="mono-label mt-4 text-on-surface-variant" role="status">Loading sources…</p>
	{:else if sourcesState === 'error'}
		<p class="body-md mt-4 text-error" role="alert">
			{sourcesError}
			<button
				type="button"
				class="ml-2 text-primary uppercase underline hover:no-underline"
				onclick={() => {
					sourcesState = 'loading';
					ensureSources().catch(() => undefined);
				}}
			>
				Retry
			</button>
		</p>
	{/if}

	{#if error}
		<p class="body-md mt-4 text-error" role="alert">{error}</p>
	{/if}

	{#if isAllSources}
		{#each grouped as group (group.source.id)}
			<section class="mt-10">
				<h2 class="title-md flex items-center gap-3">
					{group.source.name}
					<span class="mono-label text-on-surface-variant">{group.hits.length} hits</span>
					<button
						type="button"
						class="mono-label text-primary uppercase hover:underline"
						onclick={() => {
							selected = group.source.id;
							page = 1;
							runSearch();
						}}
					>
						open source
					</button>
				</h2>
				<div class="mt-4 grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-5">
					{#each group.hits as item (item.remote_url)}
						<SeriesCard
							work={{ id: '', title: item.title, cover_url: item.cover_url, remote_url: item.remote_url, source_id: group.source.id }}
							kind={group.source.kind}
							label={busy === item.remote_url ? 'OPENING…' : item.in_library ? 'IN LIBRARY' : null}
							onclick={() => importAndOpen(item.remote_url)}
						/>
					{/each}
				</div>
			</section>
		{:else}
			{#if searched && !searching}
				<p class="body-md mt-8 text-on-surface-variant">
					No results for “{query}” across {sources.length} sources.
				</p>
			{/if}
		{/each}
	{:else}
		<div class="mt-8 grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-5">
			{#each results as item (item.remote_url)}
				<SeriesCard
					work={{ id: '', title: item.title, cover_url: item.cover_url, remote_url: item.remote_url, source_id: selected ?? '' }}
					kind={selectedKind}
					label={busy === item.remote_url ? 'OPENING…' : item.in_library ? 'IN LIBRARY' : null}
					onclick={() => importAndOpen(item.remote_url)}
				/>
			{:else}
				{#if searched}
					<p class="body-md col-span-full text-on-surface-variant">No results for “{query}”.</p>
				{/if}
			{/each}
		</div>

		{#if searched && !error}
			<nav class="mt-8 flex items-center gap-4" aria-label="Search pagination">
				<button
					type="button"
					class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline disabled:opacity-40"
					disabled={page <= 1}
					onclick={() => changePage(-1)}
				>
					Previous
				</button>
				<span class="mono-label text-on-surface-variant">Page {page}</span>
				<button
					type="button"
					class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline disabled:opacity-40"
					onclick={() => changePage(1)}
				>
					Next
				</button>
			</nav>
		{/if}
	{/if}
</div>

{#if busy}
	<ImportProgress />
{/if}
