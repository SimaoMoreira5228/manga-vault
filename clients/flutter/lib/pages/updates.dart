import 'package:flutter/material.dart';

import '../service/day_label.dart';
import '../service/remote_service.dart';
import '../service/vault_service.dart';
import 'list_footer.dart';
import 'skeletons.dart';
import 'work_page.dart';

class UpdatesPage extends StatefulWidget {
  const UpdatesPage({super.key, required this.vault, this.remote});

  final VaultService vault;
  final RemoteService? remote;

  @override
  State<UpdatesPage> createState() => _UpdatesPageState();
}

class _UpdatesPageState extends State<UpdatesPage> {
  List<UpdateEntry>? entries;
  bool hasMore = false;
  bool loadingMore = false;
  bool checking = false;
  String? error;
  String? pageFailure;
  int _epoch = 0;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final epoch = ++_epoch;
    try {
      final feed = await widget.vault.updates(offset: 0, limit: pageSize);
      if (!mounted || epoch != _epoch) return;
      setState(() {
        entries = feed.items;
        hasMore = feed.hasMore;
        error = null;
        pageFailure = null;
        loadingMore = false;
      });
    } catch (failure) {
      if (!mounted || epoch != _epoch) return;
      setState(() {
        error = '$failure';
        loadingMore = false;
      });
    }
  }

  Future<void> _more() async {
    final window = entries;
    if (window == null || loadingMore || !hasMore) return;

    final epoch = _epoch;
    setState(() => loadingMore = true);
    try {
      final feed = await widget.vault.updates(
        offset: window.length,
        limit: pageSize,
      );
      if (!mounted || epoch != _epoch) return;
      setState(() {
        entries = [...window, ...feed.items];
        hasMore = feed.hasMore && feed.items.isNotEmpty;
        pageFailure = null;
        loadingMore = false;
      });
    } catch (failure) {
      if (!mounted || epoch != _epoch) return;
      setState(() {
        pageFailure = '$failure';
        loadingMore = false;
      });
    }
  }

  Future<void> _checkAll() async {
    setState(() => checking = true);
    try {
      final queued = await widget.vault.refreshAllLibrary();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Checking $queued works for new chapters')),
      );
    } catch (failure) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Could not start the check: $failure')),
      );
    } finally {
      if (mounted) setState(() => checking = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final shown = entries;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Updates'),
        actions: [
          IconButton(
            icon: checking
                ? const SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : const Icon(Icons.refresh),
            tooltip: 'Check library for new chapters',
            onPressed: checking ? null : _checkAll,
          ),
        ],
      ),
      body: error != null
          ? _ErrorBody(message: error!, onRetry: _load)
          : shown == null
          ? SkeletonList(
              label: 'Loading updates',
              count: 10,
              itemBuilder: (context, index) => SkeletonTile(
                leading: const SkeletonBar(height: 48, width: 34),
                trailing: const SkeletonBar(height: 14, width: 48),
              ),
            )
          : shown.isEmpty
          ? const Center(
              child: Padding(
                padding: EdgeInsets.all(24),
                child: Text(
                  'Nothing new yet. Chapters found after you add a work show up here.',
                  textAlign: TextAlign.center,
                ),
              ),
            )
          : RefreshIndicator(
              onRefresh: _load,
              child: NotificationListener<ScrollNotification>(
                onNotification: (notification) {
                  if (notification is ScrollUpdateNotification &&
                      notification.metrics.axis == Axis.vertical &&
                      notification.metrics.pixels + 400 >=
                          notification.metrics.maxScrollExtent) {
                    _more();
                  }
                  return false;
                },
                child: ListView.builder(
                  itemCount: shown.length + 1,
                  itemBuilder: (context, index) {
                    if (index == shown.length) {
                      return ListFooter(
                        busy: loadingMore,
                        failure: pageFailure,
                        onRetry: _more,
                      );
                    }
                    return _UpdateRow(
                      vault: widget.vault,
                      remote: widget.remote,
                      entry: shown[index],
                      previous: index == 0 ? null : shown[index - 1],
                    );
                  },
                ),
              ),
            ),
    );
  }
}

class _UpdateRow extends StatelessWidget {
  const _UpdateRow({
    required this.vault,
    required this.remote,
    required this.entry,
    required this.previous,
  });

  final VaultService vault;
  final RemoteService? remote;
  final UpdateEntry entry;
  final UpdateEntry? previous;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final foundAt = DateTime.tryParse(entry.foundAt)?.toLocal();
    final previousFoundAt = previous == null
        ? null
        : DateTime.tryParse(previous!.foundAt)?.toLocal();
    final startsDay =
        foundAt != null &&
        (previousFoundAt == null ||
            dayLabel(previousFoundAt) != dayLabel(foundAt));

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (startsDay)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
            child: Text(
              dayLabel(foundAt),
              style: Theme.of(context).textTheme.titleSmall,
            ),
          ),
        ListTile(
          leading: _Thumbnail(vault: vault, entry: entry),
          title: Text(
            entry.workTitle,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              color: entry.read ? scheme.onSurfaceVariant : null,
            ),
          ),
          subtitle: Text(entry.chapterTitle, overflow: TextOverflow.ellipsis),
          trailing: entry.read ? const Icon(Icons.check_circle_outline) : null,
          onTap: () => openWorkPage(
            context,
            vault: vault,
            remote: remote,
            workId: entry.workId,
          ),
        ),
      ],
    );
  }
}

class _Thumbnail extends StatelessWidget {
  const _Thumbnail({required this.vault, required this.entry});

  final VaultService vault;
  final UpdateEntry entry;

  @override
  Widget build(BuildContext context) {
    final cover = entry.coverUrl;
    return ClipRRect(
      borderRadius: BorderRadius.circular(6),
      child: SizedBox(
        width: 34,
        height: 48,
        child: cover == null
            ? ColoredBox(
                color: Theme.of(context).colorScheme.surfaceContainerHigh,
                child: const Icon(Icons.menu_book, size: 18),
              )
            : Image.network(
                vault.imageUrl(cover, referer: entry.remoteUrl),
                headers: vault.imageHeaders,
                fit: BoxFit.cover,
              ),
      ),
    );
  }
}

class _ErrorBody extends StatelessWidget {
  const _ErrorBody({required this.message, required this.onRetry});

  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              'Failed to load updates',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 8),
            Text(
              message,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodySmall,
            ),
            const SizedBox(height: 16),
            FilledButton(onPressed: onRetry, child: const Text('Retry')),
          ],
        ),
      ),
    );
  }
}
