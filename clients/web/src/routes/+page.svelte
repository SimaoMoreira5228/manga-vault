<script lang="ts">
import { goto } from '$app/navigation';
import {
	api,
	type ContinueReadingItem,
	proxied,
	type RemoteWorkSummary,
	type SourceInfo,
	type WorkKind,
} from '$lib/api';
import { auth } from '$lib/auth.svelte';
import ImportProgress from '$lib/components/ImportProgress.svelte';
import ProgressBar from '$lib/components/ProgressBar.svelte';
import SeriesCard from '$lib/components/SeriesCard.svelte';
import Skeleton from '$lib/components/Skeleton.svelte';
import IconClose from '~icons/material-symbols/close';
import IconHistory from '~icons/material-symbols/history';
import IconSearch from '~icons/material-symbols/search';
import IconTrendingUp from '~icons/material-symbols/trending-up';
import IconVerified from '~icons/material-symbols/verified';

let continueReading = $state<ContinueReadingItem[]>([]);
let sources = $state<SourceInfo[]>([]);
let latest = $state<
	{
		sourceId: string;
		sourceName: string;
		kind: WorkKind;
		items: RemoteWorkSummary[];
		status: 'loading' | 'ready' | 'error';
	}[]
>([]);
let trendingSourceId = $state<string | null>(null);
let trending = $state<{ rank: number; item: RemoteWorkSummary }[]>([]);
let loading = $state(true);
let trendingStatus = $state<'loading' | 'ready' | 'error'>('loading');
let sourcesError = $state(false);
let importError = $state<string | null>(null);
let importing = $state<string | null>(null);
let clearingChapterId = $state<string | null>(null);
let clearPositionError = $state<string | null>(null);

const trendingSource = $derived(sources.find((source) => source.id === trendingSourceId) ?? null);

$effect(() => {
	load();
});

async function load() {
	loading = true;
	sourcesError = false;
	const [shelfResult, sourcesResult] = await Promise.allSettled([
		api.continueReading(),
		api.sources(),
	]);
	continueReading = shelfResult.status === 'fulfilled' ? shelfResult.value : [];
	if (sourcesResult.status !== 'fulfilled') {
		sourcesError = true;
		loading = false;
		return;
	}

	sources = sourcesResult.value;
	trendingSourceId ??= sourcesResult.value[0]?.id ?? null;
	latest = sourcesResult.value.map((source) => ({
		sourceId: source.id,
		sourceName: source.name,
		kind: source.kind,
		items: [],
		status: 'loading',
	}));
	loading = false;

	for (const [index, source] of sourcesResult.value.entries()) {
		api.latestFromSource(source.id).then(
			(items) => (latest[index] = { ...latest[index], items, status: 'ready' }),
			() => (latest[index] = { ...latest[index], status: 'error' }),
		);
	}
	if (trendingSourceId) loadTrending(trendingSourceId);
}

async function loadTrending(sourceId: string) {
	trendingStatus = 'loading';
	trending = [];
	try {
		const results = await api.trendingFromSource(sourceId);
		if (trendingSourceId !== sourceId) return;
		trending = results.slice(0, 5).map((item, index) => ({ rank: index + 1, item }));
		trendingStatus = 'ready';
	} catch {
		if (trendingSourceId === sourceId) trendingStatus = 'error';
	}
}

async function switchTrending(sourceId: string) {
	if (!sourceId || trendingSourceId === sourceId) return;
	trendingSourceId = sourceId;
	await loadTrending(sourceId);
}

function retryLatest(sourceId: string) {
	const index = latest.findIndex((group) => group.sourceId === sourceId);
	if (index < 0) return;
	latest[index] = { ...latest[index], status: 'loading' };
	api.latestFromSource(sourceId).then(
		(items) => (latest[index] = { ...latest[index], items, status: 'ready' }),
		() => (latest[index] = { ...latest[index], status: 'error' }),
	);
}

async function importFrom(sourceId: string, remoteUrl: string): Promise<void> {
	importError = null;
	importing = remoteUrl;
	try {
		const work = await api.importWork(sourceId, remoteUrl);
		await goto(`/work/${work.id}`);
	} catch (cause) {
		importError = cause instanceof Error ? cause.message : 'Import failed';
	} finally {
		importing = null;
	}
}

async function clearSavedPosition(entry: ContinueReadingItem) {
	const chapterId = entry.last_read.id;
	clearPositionError = null;
	clearingChapterId = chapterId;
	try {
		await api.clearPosition(chapterId);
		continueReading = await api.continueReading();
	} catch (cause) {
		clearPositionError = `Could not clear position: ${cause instanceof Error ? cause.message : 'request failed'}`;
	} finally {
		clearingChapterId = null;
	}
}
</script>

<div class="px-4 py-6 md:px-10 md:py-10" inert={importing !== null}>
	<header class="flex flex-wrap items-center justify-between gap-4">
		<h1 class="font-display text-3xl font-bold md:text-4xl">
			Welcome back, {auth.user?.username ?? 'Reader'}
		</h1>
		<a
			href="/search"
			class="flex items-center gap-2 rounded-card border border-outline-variant/50 px-4 py-2.5 text-on-surface-variant hover:border-outline"
		>
			<IconSearch class="size-5" />
			<span class="label-caps hidden sm:inline">Search archive…</span>
		</a>
	</header>

	{#if loading}
		<div class="mt-10">
			<Skeleton
				variant="cards"
				count={8}
				label="Loading your archive"
				layout="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-6"
			/>
		</div>
	{:else}
		{#if importError}
			<p
				class="body-md mt-6 rounded-card border border-error/40 bg-surface-low px-4 py-3 text-error"
				role="alert"
			>
				{importError}
			</p>
		{/if}
		{#if sourcesError}
			<p class="body-md mt-10 text-error" role="alert">
				Could not load sources.
				<button type="button" class="ml-2 text-primary hover:underline" onclick={load}>
					retry
				</button>
			</p>
		{/if}
		{#if continueReading.length > 0}
			<section class="mt-10" aria-labelledby="continue-heading">
				<h2 id="continue-heading" class="title-lg mb-4 flex items-center gap-2">
					<IconHistory class="size-5 text-primary" />
					Continue Reading
				</h2>
				{#if clearPositionError}
					<p
						class="body-md mb-4 rounded-card border border-error/40 bg-surface-low px-4 py-3 text-error"
						role="alert"
					>
						{clearPositionError}
					</p>
				{/if}
				<div class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-6">
					{#each continueReading as entry (entry.work.id)}
						<div class="relative">
							<a
								href={entry.page !== null
									? `/reader/${entry.last_read.id}?work=${entry.work.id}&page=${entry.page}`
									: `/work/${entry.work.id}`}
								class="group block overflow-hidden rounded-card border border-outline-variant/40"
							>
								<div class="relative aspect-2/3 bg-surface-high">
									{#if entry.work.cover_url}
										<img
											src={proxied(entry.work.cover_url, entry.work.remote_url)}
											alt={entry.work.title}
											class="h-full w-full object-cover"
										>
									{/if}
									<span
										class={`mono-label absolute top-2 left-2 rounded px-1.5 py-0.5 uppercase ${entry.work.kind === 'novel'
											? 'bg-secondary/20 text-secondary backdrop-blur-sm'
											: 'bg-primary/20 text-primary backdrop-blur-sm'}`}
									>
										{entry.work.kind}
									</span>
									<span
										class="mono-label absolute right-2 bottom-2 rounded bg-black/70 px-1.5 py-0.5"
									>
										CH. {entry.chapters_read}
									</span>
								</div>
							</a>
							<button
								type="button"
								title="Clear reading position"
								aria-label="Clear reading position for {entry.work.title}"
								disabled={clearingChapterId === entry.last_read.id}
								class="absolute top-2 right-2 grid size-7 place-items-center rounded-full bg-black/70 text-on-surface backdrop-blur-sm hover:bg-black/90 disabled:opacity-40"
								onclick={() => clearSavedPosition(entry)}
							>
								<IconClose class="size-4" />
							</button>
							<h3 class="title-md mt-2 truncate">{entry.work.title}</h3>
							<ProgressBar value={entry.chapters_read} max={entry.chapters_total} />
						</div>
					{/each}
				</div>
			</section>
		{/if}

		<section class="mt-12 grid gap-8 xl:grid-cols-[1fr_18rem]" aria-labelledby="latest-heading">
			<div>
				<h2 id="latest-heading" class="title-lg mb-4 flex items-center gap-2">
					<IconVerified class="size-5 text-primary" />
					Latest from Sources
				</h2>
				{#each latest as group (group.sourceId)}
					{#if group.status === 'loading'}
						<a
							href={`/sources/${group.sourceId}`}
							class="label-caps mt-6 mb-3 block first:mt-0 text-outline hover:text-primary"
						>
							{group.sourceName}
							<span class="ml-2 normal-case opacity-70">{group.kind}</span>
						</a>
						<Skeleton
							variant="cards"
							count={6}
							label={`Loading the latest releases from ${group.sourceName}`}
							layout="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-5"
						/>
					{:else if group.status === 'error'}
						<p class="body-md mt-6 text-error" role="alert">
							{group.sourceName}
							· failed to load
							<button
								type="button"
								class="ml-2 text-primary hover:underline"
								onclick={() => retryLatest(group.sourceId)}
							>
								retry
							</button>
						</p>
					{:else if group.items.length > 0}
						<a
							href={`/sources/${group.sourceId}`}
							class="label-caps mt-6 mb-3 block first:mt-0 text-outline hover:text-primary"
						>
							{group.sourceName}
							<span class="ml-2 normal-case opacity-70">{group.kind}</span>
						</a>
						<div class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-5">
							{#each group.items as item (group.sourceId + item.remote_url)}
								<SeriesCard
									work={{
										id: '',
										title: item.title,
										cover_url: item.cover_url,
										remote_url: item.remote_url,
										source_id: group.sourceName,
									}}
									kind={group.kind}
									label={item.in_library ? 'IN LIBRARY' : null}
									onclick={() => importFrom(group.sourceId, item.remote_url)}
								/>
							{/each}
						</div>
					{/if}
				{:else}
					<p class="body-md text-on-surface-variant">No sources have reported updates yet.</p>
				{/each}
			</div>

			<aside
				class="self-start rounded-xl border border-outline-variant/40 bg-surface-low p-5"
				aria-labelledby="trending-heading"
			>
				<h2 id="trending-heading" class="title-lg flex items-center gap-2">
					<IconTrendingUp class="size-5 text-primary" />
					Trending Now
				</h2>
				<div class="mt-3 flex flex-wrap gap-1.5">
					{#each sources as source (source.id)}
						<button
							type="button"
							class={`mono-label rounded-full border px-2.5 py-1 uppercase transition-colors ${trendingSourceId === source.id
								? 'border-primary text-primary'
								: 'border-outline-variant/50 text-on-surface-variant hover:border-outline'}`}
							onclick={() => switchTrending(source.id)}
						>
							{source.name}
						</button>
					{/each}
				</div>
				<ol class="mt-4 space-y-4">
					{#if trending.length > 0}
						{#each trending as entry (entry.item.remote_url)}
							<li class="flex items-center gap-3">
								<span class="w-6 text-center font-display text-xl text-outline">{entry.rank}</span>
								<button
									type="button"
									class="min-w-0 text-left"
									onclick={() => {
										if (trendingSource) importFrom(trendingSource.id, entry.item.remote_url);
									}}
								>
									<p class="truncate title-md hover:text-primary">{entry.item.title}</p>
									{#if trendingSource}
										<p class="mono-label text-on-surface-variant">{trendingSource.kind}</p>
									{/if}
								</button>
							</li>
						{/each}
					{:else if trendingStatus === 'loading'}
						<li>
							<Skeleton variant="trending" count={5} label="Loading trending" layout="space-y-4" />
						</li>
					{:else if trendingStatus === 'error'}
						<li class="mono-label text-error">
							Could not load trending
							<button
								type="button"
								class="ml-2 text-primary hover:underline"
								onclick={() => trendingSourceId && loadTrending(trendingSourceId)}
							>
								retry
							</button>
						</li>
					{:else}
						<li class="mono-label text-on-surface-variant">Nothing trending yet</li>
					{/if}
				</ol>
			</aside>
		</section>
	{/if}
</div>

{#if importing}
	<ImportProgress />
{/if}
