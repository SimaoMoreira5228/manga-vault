<script lang="ts">
import { api, type TrackerAccount, type WorkTrackLink } from '$lib/api';

let { workId }: { workId: string } = $props();

let trackAccounts = $state<TrackerAccount[]>([]);
let trackLinks = $state<WorkTrackLink[]>([]);
let trackPicked = $state('');
let trackTrackerId = $state('');
let trackBusy = $state(false);
let trackError = $state<string | null>(null);

$effect(() => {
	load(workId);
});

async function load(id: string) {
	const [accounts, links] = await Promise.all([
		api.myTrackerAccounts().catch(() => [] as TrackerAccount[]),
		api.workTracks(id).catch(() => [] as WorkTrackLink[]),
	]);
	trackAccounts = accounts;
	trackLinks = links;
	trackTrackerId ||= accounts[0]?.tracker_id ?? '';
}

async function bindTrack() {
	if (!trackPicked.trim() || !trackTrackerId) return;
	trackBusy = true;
	trackError = null;
	try {
		const link = await api.bindWorkTrack(workId, trackTrackerId, trackPicked.trim());
		trackLinks = [...trackLinks, link];
		trackPicked = '';
	} catch (cause) {
		trackError = cause instanceof Error ? cause.message : 'Could not bind this work';
	} finally {
		trackBusy = false;
	}
}

async function unbindTrack(linkId: string) {
	trackError = null;
	try {
		await api.deleteWorkTrack(workId, linkId);
		trackLinks = trackLinks.filter((link) => link.id !== linkId);
	} catch (cause) {
		trackError = cause instanceof Error ? cause.message : 'Could not unbind this work';
	}
}

async function refreshTrack(linkId: string) {
	trackError = null;
	try {
		await api.refreshWorkTrack(workId, linkId);
		trackLinks = await api.workTracks(workId);
	} catch (cause) {
		trackError = cause instanceof Error ? cause.message : 'Could not sync this work';
	}
}
</script>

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
	{#if trackError}
		<p class="body-md mt-3 text-error" role="alert">{trackError}</p>
	{/if}
</div>
