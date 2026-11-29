import 'package:flutter/material.dart';
import 'package:url_launcher/url_launcher.dart';

import '../service/remote_service.dart';
import '../service/sync_scheduler.dart';
import '../service/vault_events.dart';
import '../service/vault_service.dart';
import 'chapter_actions.dart';
import 'migrate_dialog.dart';
import 'reader_page.dart';
import 'skeletons.dart';
import 'track_dialog.dart';

Future<void> openWorkPage(
  BuildContext context, {
  required VaultService vault,
  required String workId,
  RemoteService? remote,
}) async {
  final navigator = Navigator.of(context);
  final messenger = ScaffoldMessenger.of(context);
  try {
    final details = await vault.getWork(workId: workId);
    await navigator.push(
      MaterialPageRoute(
        builder: (_) =>
            WorkPage(vault: vault, remote: remote, details: details),
      ),
    );
  } catch (error) {
    messenger.showSnackBar(
      SnackBar(content: Text('Could not open the work: $error')),
    );
  }
}

class WorkPage extends StatefulWidget {
  const WorkPage({
    super.key,
    required this.vault,
    required this.details,
    this.remote,
  });

  final VaultService vault;
  final WorkDetails details;
  final RemoteService? remote;

  @override
  State<WorkPage> createState() => _WorkPageState();
}

class _WorkPageState extends State<WorkPage> {
  late Future<WorkDetails> _details;
  Set<String> read = {};
  Set<String> downloaded = {};
  bool newestFirst = false;
  bool inLibrary = false;
  bool refreshing = false;
  bool freshChapters = false;
  bool descriptionExpanded = false;
  List<Map<String, dynamic>> trackLinks = const [];
  Set<String> linkedTrackerIds = {};

  RemoteService? get _account {
    final linked = widget.remote;
    if (linked != null) return linked;
    final vault = widget.vault;
    return vault is RemoteService ? vault : null;
  }

  @override
  void initState() {
    super.initState();
    inLibrary = widget.details.inLibrary;
    VaultEvents.instance.subscribe(_onEvent);
    _loadLinkedTrackers();
    _details = _load();
  }

  @override
  void dispose() {
    VaultEvents.instance.unsubscribe(_onEvent);
    super.dispose();
  }

  void _onEvent(String workId) {
    if (workId != widget.details.id || !mounted) return;
    setState(() => freshChapters = true);
  }

  void _say(String message) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }

  Future<void> _loadLinkedTrackers() async {
    final account = _account;
    if (account == null || !account.supportsTrackers) return;

    final accounts = await account.myTrackerAccounts().catchError(
      (_) => <Map<String, dynamic>>[],
    );
    if (!mounted) return;
    setState(() {
      linkedTrackerIds = {
        for (final entry in accounts) entry['tracker_id'] as String,
      };
    });
    if (linkedTrackerIds.isNotEmpty) await _loadTracks();
  }

  Future<void> _loadTracks() async {
    final account = _account;
    if (account == null) return;

    final links = await account
        .workTracks(workId: widget.details.id)
        .catchError((_) => <Map<String, dynamic>>[]);
    if (mounted) setState(() => trackLinks = links);
  }

  Future<void> _openTracking() async {
    final account = _account;
    if (account == null || linkedTrackerIds.isEmpty) return;

    await showTrackDialog(
      context,
      account: account,
      workId: widget.details.id,
      trackerId: linkedTrackerIds.first,
      links: trackLinks,
    );
    await _loadTracks();
  }

  Future<WorkDetails> _load() async {
    final fresh = await widget.vault.getWork(workId: widget.details.id);
    freshChapters = false;
    inLibrary = fresh.inLibrary;
    read = (await widget.vault.readChapters(workId: fresh.id)).toSet();
    downloaded =
        (await widget.vault
                .downloadedChapters(workId: fresh.id)
                .catchError((_) => <String>[]))
            .toSet();
    return fresh;
  }

  Future<void> _refresh() async {
    if (!mounted) return;
    final reload = _load();
    setState(() => _details = reload);
    await reload;
  }

  Future<void> _toggleLibrary(String workId) async {
    final adding = !inLibrary;
    try {
      if (adding) {
        await widget.vault.addToLibrary(workId: workId);
      } else {
        await widget.vault.removeFromLibrary(workId: workId);
      }
    } catch (error) {
      _say('Could not update your library: $error');
      return;
    }

    if (!mounted) return;
    setState(() => inLibrary = adding);
    SyncScheduler.instance.nudge();
  }

  Future<void> _openChapter(List<ChapterSummary> chapters, int index) async {
    if (!mounted) return;
    await Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ReaderPage(
          vault: widget.vault,
          chapters: chapters,
          index: index,
          workId: widget.details.id,
        ),
      ),
    );
    await _refresh();
  }

  Future<void> _refreshFromSource() async {
    setState(() => refreshing = true);
    try {
      await widget.vault.refreshWork(workId: widget.details.id);
      await _refresh();
      _say('Refreshed from source');
    } catch (error) {
      _say('Refresh failed: $error');
    } finally {
      if (mounted) setState(() => refreshing = false);
    }
  }

  Future<void> _markEverything(WorkDetails details, bool value) async {
    final pending = [
      for (final chapter in details.chapters)
        if (read.contains(chapter.id) != value) chapter.id,
    ];
    if (pending.isEmpty) return;

    try {
      await widget.vault.markChapters(
        workId: details.id,
        chapterIds: pending,
        read: value,
      );
    } catch (error) {
      _say('Could not update read state: $error');
      return;
    }

    SyncScheduler.instance.nudge();
    await _refresh();
  }

  Future<void> _migrate(WorkDetails details) async {
    final migrated = await showMigrateDialog(
      context,
      vault: widget.vault,
      details: details,
    );
    if (migrated == null || !mounted) return;

    await Navigator.of(context).pushReplacement(
      MaterialPageRoute(
        builder: (_) => WorkPage(
          vault: widget.vault,
          remote: widget.remote,
          details: migrated,
        ),
      ),
    );
  }

  Future<void> _openOriginal(WorkDetails details) async {
    final opened = await launchUrl(
      Uri.parse(details.remoteUrl),
      mode: LaunchMode.externalApplication,
    );
    if (!opened) _say('Could not open ${details.remoteUrl}');
  }

  Future<void> _toggleDownload(String chapterId, bool isDownloaded) async {
    try {
      if (isDownloaded) {
        await widget.vault.removeDownload(chapterId: chapterId);
      } else {
        await widget.vault.downloadChapter(chapterId: chapterId);
      }
    } catch (error) {
      _say('Download failed: $error');
      return;
    }

    if (!mounted) return;
    setState(() {
      isDownloaded ? downloaded.remove(chapterId) : downloaded.add(chapterId);
    });
  }

  int _resumeIndex(WorkDetails details) =>
      details.chapters.indexWhere((chapter) => !read.contains(chapter.id));

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: FutureBuilder<WorkDetails>(
        future: _details,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return _LoadingBody(title: widget.details.title);
          }

          final details = snapshot.data ?? widget.details;
          return _body(details);
        },
      ),
    );
  }

  Widget _body(WorkDetails details) {
    final scheme = Theme.of(context).colorScheme;
    final orderedChapters = newestFirst
        ? details.chapters.reversed.toList()
        : details.chapters;
    final unread = details.chapters.length - read.length;
    final resumeIndex = _resumeIndex(details);

    return CustomScrollView(
      slivers: [
        SliverAppBar(
          title: Text(details.title),
          actions: [
            IconButton(
              icon: refreshing
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.refresh),
              onPressed: refreshing ? null : _refreshFromSource,
              tooltip: 'Check for updates',
            ),
            IconButton(
              icon: const Icon(Icons.swap_vert),
              onPressed: () => setState(() => newestFirst = !newestFirst),
              tooltip: newestFirst ? 'Oldest first' : 'Newest first',
            ),
            PopupMenuButton<String>(
              itemBuilder: (_) => [
                const PopupMenuItem(
                  value: 'original',
                  child: Text('Open original'),
                ),
                if (unread > 0)
                  const PopupMenuItem(
                    value: 'read-all',
                    child: Text('Mark all as read'),
                  )
                else
                  const PopupMenuItem(
                    value: 'unread-all',
                    child: Text('Mark all as unread'),
                  ),
                if (linkedTrackerIds.isNotEmpty)
                  PopupMenuItem(
                    value: 'track',
                    child: Text(
                      trackLinks.isEmpty
                          ? 'Track on ${linkedTrackerIds.first}'
                          : 'Tracking (${trackLinks.length})',
                    ),
                  ),
                if (inLibrary)
                  const PopupMenuItem(
                    value: 'migrate',
                    child: Text('Migrate to another source'),
                  ),
              ],
              onSelected: (action) => switch (action) {
                'original' => _openOriginal(details),
                'read-all' => _markEverything(details, true),
                'unread-all' => _markEverything(details, false),
                'track' => _openTracking(),
                'migrate' => _migrate(details),
                _ => null,
              },
            ),
          ],
        ),
        SliverToBoxAdapter(
          child: _Hero(
            details: details,
            imageUrl: widget.vault.imageUrl,
            imageHeaders: widget.vault.imageHeaders,
          ),
        ),
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Row(
              children: [
                Expanded(
                  child: FilledButton.icon(
                    icon: const Icon(Icons.menu_book_outlined),
                    label: Text(
                      resumeIndex < 0
                          ? 'All chapters read'
                          : read.isEmpty
                          ? 'Start reading'
                          : 'Continue: ${details.chapters[resumeIndex].title}',
                      overflow: TextOverflow.ellipsis,
                    ),
                    onPressed: resumeIndex < 0
                        ? null
                        : () => _openChapter(details.chapters, resumeIndex),
                  ),
                ),
                const SizedBox(width: 12),
                OutlinedButton.icon(
                  icon: Icon(
                    inLibrary ? Icons.bookmark : Icons.bookmark_add_outlined,
                  ),
                  label: Text(inLibrary ? 'In library' : 'Add to library'),
                  onPressed: () => _toggleLibrary(details.id),
                ),
              ],
            ),
          ),
        ),
        if (details.description != null && details.description!.isNotEmpty)
          SliverToBoxAdapter(
            child: _Description(
              text: details.description!,
              expanded: descriptionExpanded,
              onToggle: () =>
                  setState(() => descriptionExpanded = !descriptionExpanded),
            ),
          ),
        if (details.genres.isNotEmpty)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final genre in details.genres.toSet())
                    Chip(label: Text(genre)),
                ],
              ),
            ),
          ),
        if (freshChapters)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
              child: OutlinedButton.icon(
                icon: const Icon(Icons.new_releases_outlined),
                label: const Text('New chapters available'),
                onPressed: _refresh,
              ),
            ),
          ),
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 20, 16, 4),
            child: Text(
              unread > 0
                  ? 'CHAPTERS · ${details.chapters.length} · $unread UNREAD'
                  : 'CHAPTERS · ${details.chapters.length}',
              style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w500,
                letterSpacing: 0.6,
                color: scheme.onSurfaceVariant,
              ),
            ),
          ),
        ),
        if (details.chapters.isEmpty)
          const SliverToBoxAdapter(
            child: Padding(
              padding: EdgeInsets.all(24),
              child: Center(
                child: Text(
                  'No chapters yet. Check for updates to fetch them.',
                ),
              ),
            ),
          ),
        SliverList(
          delegate: SliverChildBuilderDelegate((context, index) {
            final chapter = orderedChapters[index];
            final canonicalIndex = details.chapters.indexOf(chapter);
            return _ChapterTile(
              chapter: chapter,
              isRead: read.contains(chapter.id),
              isDownloaded: downloaded.contains(chapter.id),
              supportsDownloads: widget.vault.supportsDownloads,
              onTap: () => _openChapter(details.chapters, canonicalIndex),
              onToggleDownload: () =>
                  _toggleDownload(chapter.id, downloaded.contains(chapter.id)),
              onLongPress: () => showChapterActions(
                context,
                vault: widget.vault,
                workId: details.id,
                chapters: details.chapters,
                index: canonicalIndex,
                onChanged: _refresh,
              ),
            );
          }, childCount: details.chapters.length),
        ),
      ],
    );
  }
}

class _LoadingBody extends StatelessWidget {
  const _LoadingBody({required this.title});

  final String title;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      label: 'Loading chapters for $title',
      child: ExcludeSemantics(
        child: CustomScrollView(
          slivers: [
            SliverAppBar(title: Text(title)),
            const SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(16, 8, 16, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SkeletonBar(height: 28, width: 220),
                    SizedBox(height: 12),
                    SkeletonBar(height: 14, width: 140),
                  ],
                ),
              ),
            ),
            SliverList(
              delegate: SliverChildBuilderDelegate(
                (context, index) => SkeletonTile(
                  subtitle: index % 3 != 0,
                  trailing: const SkeletonBar(height: 24, width: 24),
                ),
                childCount: 10,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ChapterTile extends StatelessWidget {
  const _ChapterTile({
    required this.chapter,
    required this.isRead,
    required this.isDownloaded,
    required this.supportsDownloads,
    required this.onTap,
    required this.onToggleDownload,
    required this.onLongPress,
  });

  final ChapterSummary chapter;
  final bool isRead;
  final bool isDownloaded;
  final bool supportsDownloads;
  final VoidCallback onTap;
  final VoidCallback onToggleDownload;
  final VoidCallback onLongPress;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListTile(
      title: Text(
        chapter.title,
        style: TextStyle(color: isRead ? scheme.onSurfaceVariant : null),
      ),
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (supportsDownloads)
            IconButton(
              icon: Icon(
                isDownloaded ? Icons.offline_pin : Icons.download_outlined,
                color: isDownloaded ? scheme.secondary : null,
              ),
              tooltip: isDownloaded ? 'Remove download' : 'Download',
              onPressed: onToggleDownload,
            ),
          if (isRead)
            const Icon(Icons.check_circle_outline)
          else
            const Icon(Icons.chevron_right),
        ],
      ),
      onTap: onTap,
      onLongPress: onLongPress,
    );
  }
}

class _Description extends StatelessWidget {
  const _Description({
    required this.text,
    required this.expanded,
    required this.onToggle,
  });

  final String text;
  final bool expanded;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    final long = text.length > 220;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            text,
            maxLines: expanded ? null : 4,
            overflow: expanded ? null : TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          if (long)
            TextButton(
              onPressed: onToggle,
              child: Text(expanded ? 'Show less' : 'Read more'),
            ),
        ],
      ),
    );
  }
}

class _Hero extends StatelessWidget {
  const _Hero({
    required this.details,
    required this.imageUrl,
    required this.imageHeaders,
  });

  final WorkDetails details;
  final String Function(String url, {String? referer}) imageUrl;
  final Map<String, String> imageHeaders;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final label = TextStyle(
      fontFamily: 'Geist',
      fontSize: 12,
      fontWeight: FontWeight.w500,
      letterSpacing: 0.6,
      color: scheme.onSurfaceVariant,
    );
    final narrow = MediaQuery.sizeOf(context).width < 480;
    final coverWidth = narrow ? 112.0 : 160.0;
    final coverHeight = coverWidth * 1.5;

    return Padding(
      padding: const EdgeInsets.all(16),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(16),
            child: details.coverUrl != null
                ? Image.network(
                    imageUrl(details.coverUrl!, referer: details.remoteUrl),
                    headers: imageHeaders,
                    width: coverWidth,
                    height: coverHeight,
                    fit: BoxFit.cover,
                  )
                : Container(
                    width: coverWidth,
                    height: coverHeight,
                    color: scheme.surfaceContainerHigh,
                    child: const Icon(Icons.menu_book, size: 48),
                  ),
          ),
          const SizedBox(width: 16),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  details.title,
                  style: narrow
                      ? Theme.of(context).textTheme.titleLarge
                      : Theme.of(context).textTheme.displaySmall,
                ),
                if (details.authors.isNotEmpty) ...[
                  const SizedBox(height: 12),
                  Text('AUTHOR', style: label),
                  Text(
                    details.authors.join(', '),
                    style: Theme.of(context).textTheme.bodyLarge,
                  ),
                ],
                if (details.status != null) ...[
                  const SizedBox(height: 12),
                  Text('STATUS', style: label),
                  Text(
                    details.status!,
                    style: Theme.of(context).textTheme.bodyLarge,
                  ),
                ],
                const SizedBox(height: 12),
                Text('SOURCE', style: label),
                Text(
                  details.sourceId,
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
