<script lang="ts">
import { api, type SourceInfo, type TachiyomiImportReport } from '$lib/api';

let sources = $state<SourceInfo[]>([]);
let sourceId = $state('');
let busy = $state(false);
let error = $state<string | null>(null);
let report = $state<TachiyomiImportReport | null>(null);

$effect(() => {
	api
		.sources()
		.then((all) => {
			sources = all.filter((source) => source.kind === 'manga');
			sourceId = sources[0]?.id ?? '';
		})
		.catch(() => undefined);
});

async function pick(event: Event & { currentTarget: HTMLInputElement }) {
	const file = event.currentTarget.files?.[0];
	event.currentTarget.value = '';
	if (!file || !sourceId) return;
	busy = true;
	error = null;
	report = null;
	try {
		report = await api.importTachiyomiBackup(file, sourceId);
	} catch (cause) {
		error = cause instanceof Error ? cause.message : 'Import failed';
	} finally {
		busy = false;
	}
}
</script>

<div class="mt-8">
	<h3 class="title-md">Import from Mihon, Tachiyomi or Suwayomi</h3>
	<p class="body-md mt-1 text-on-surface-variant">
		Reads a .tachibk backup and re-finds each favourite on the source you choose by exact title.
		Categories and read chapters carry over. Anything that cannot be matched is listed so you can
		move it by hand.
	</p>

	{#if sources.length === 0}
		<p class="body-md mt-3 text-on-surface-variant">Install a manga source first.</p>
	{:else}
		<div class="mt-3 flex flex-wrap items-center gap-3">
			<select
				bind:value={sourceId}
				disabled={busy}
				aria-label="Source to match against"
				class="rounded-card border border-outline-variant/60 bg-surface-low px-3 py-2"
			>
				{#each sources as source (source.id)}
					<option value={source.id}>{source.name}</option>
				{/each}
			</select>
			<label
				class="label-caps rounded-card border border-outline-variant/60 px-4 py-2 hover:border-outline"
			>
				{busy ? 'Importing…' : 'Choose backup'}
				<input
					type="file"
					accept=".tachibk,.proto.gz,.gz"
					class="hidden"
					disabled={busy}
					onchange={pick}
				>
			</label>
		</div>
	{/if}

	{#if error}
		<p class="body-md mt-3 text-error" role="alert">{error}</p>
	{/if}

	{#if report}
		<div class="mt-3" role="status">
			<p class="body-md text-secondary">
				Imported {report.imported} of {report.total}, {report.chapters_marked_read} chapters marked
				read.
			</p>
			{#if report.skipped.length > 0}
				<details class="mt-2">
					<summary class="cursor-pointer text-on-surface-variant">
						{report.skipped.length}
						not imported
					</summary>
					<ul class="mt-2 space-y-1">
						{#each report.skipped as item (item.title)}
							<li class="body-md">
								<span class="font-semibold">{item.title}</span>
								<span class="text-on-surface-variant"> · {item.reason}</span>
							</li>
						{/each}
					</ul>
				</details>
			{/if}
		</div>
	{/if}
</div>
