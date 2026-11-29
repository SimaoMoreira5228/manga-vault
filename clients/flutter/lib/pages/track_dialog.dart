import 'package:flutter/material.dart';

import '../service/remote_service.dart';

Future<int> showTrackDialog(
  BuildContext context, {
  required RemoteService account,
  required String workId,
  required String trackerId,
  required List<Map<String, dynamic>> links,
}) async {
  final count = await showDialog<int>(
    context: context,
    builder: (_) => _TrackDialog(
      account: account,
      workId: workId,
      trackerId: trackerId,
      links: links,
    ),
  );
  return count ?? links.length;
}

class _TrackDialog extends StatefulWidget {
  const _TrackDialog({
    required this.account,
    required this.workId,
    required this.trackerId,
    required this.links,
  });

  final RemoteService account;
  final String workId;
  final String trackerId;
  final List<Map<String, dynamic>> links;

  @override
  State<_TrackDialog> createState() => _TrackDialogState();
}

class _TrackDialogState extends State<_TrackDialog> {
  final remoteId = TextEditingController();
  late List<Map<String, dynamic>> links = widget.links;
  String? error;
  bool busy = false;

  @override
  void dispose() {
    remoteId.dispose();
    super.dispose();
  }

  Future<void> _reload() async {
    final fresh = await widget.account.workTracks(workId: widget.workId);
    if (!mounted) return;
    setState(() => links = fresh);
  }

  Future<void> _run(Future<void> Function() action) async {
    setState(() {
      busy = true;
      error = null;
    });

    try {
      await action();
      await _reload();
    } catch (failure) {
      if (!mounted) return;
      setState(() => error = '$failure');
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _bind() async {
    final id = remoteId.text.trim();
    if (id.isEmpty) return;

    await _run(() async {
      await widget.account.bindWorkTrack(
        workId: widget.workId,
        trackerId: widget.trackerId,
        remoteId: id,
      );
      remoteId.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('Track on ${widget.trackerId}'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final link in links)
            ListTile(
              dense: true,
              title: Text('${link['remote_title']} (${link['tracker_id']})'),
              subtitle: Text('ch. ${link['last_chapters_synced'] ?? 0}'),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  IconButton(
                    icon: const Icon(Icons.refresh, size: 20),
                    tooltip: 'Sync now',
                    onPressed: busy
                        ? null
                        : () => _run(
                            () => widget.account.refreshWorkTrackLink(
                              workId: widget.workId,
                              linkId: link['id'] as String,
                            ),
                          ),
                  ),
                  IconButton(
                    icon: const Icon(Icons.link_off, size: 20),
                    tooltip: 'Unbind',
                    onPressed: busy
                        ? null
                        : () => _run(
                            () => widget.account.deleteWorkTrack(
                              workId: widget.workId,
                              linkId: link['id'] as String,
                            ),
                          ),
                  ),
                ],
              ),
            ),
          TextField(
            controller: remoteId,
            decoration: const InputDecoration(
              hintText: 'Remote media id (e.g. 30013)',
            ),
            onSubmitted: (_) => _bind(),
          ),
          if (error != null) ...[
            const SizedBox(height: 8),
            Text(
              error!,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(links.length),
          child: const Text('Close'),
        ),
        FilledButton(onPressed: busy ? null : _bind, child: const Text('Bind')),
      ],
    );
  }
}
