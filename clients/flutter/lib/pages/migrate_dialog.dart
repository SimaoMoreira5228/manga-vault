import 'package:flutter/material.dart';

import '../service/vault_service.dart';

Future<WorkDetails?> showMigrateDialog(
  BuildContext context, {
  required VaultService vault,
  required WorkDetails details,
}) async {
  final sources = await vault.listSources();
  if (!context.mounted) return null;
  return showDialog<WorkDetails>(
    context: context,
    builder: (_) => _MigrateDialog(
      vault: vault,
      details: details,
      sources: sources
          .where((source) => source.id != details.sourceId)
          .toList(),
    ),
  );
}

class _MigrateDialog extends StatefulWidget {
  const _MigrateDialog({
    required this.vault,
    required this.details,
    required this.sources,
  });

  final VaultService vault;
  final WorkDetails details;
  final List<SourceSummary> sources;

  @override
  State<_MigrateDialog> createState() => _MigrateDialogState();
}

class _MigrateDialogState extends State<_MigrateDialog> {
  String? targetSource;
  List<MigrationCandidateInfo> candidates = const [];
  String? pickedUrl;
  String? message;
  bool busy = false;

  Future<void> _findMatches(String sourceId) async {
    setState(() {
      targetSource = sourceId;
      candidates = const [];
      pickedUrl = null;
      message = 'Searching…';
    });

    try {
      final found = await widget.vault.migrationCandidates(
        workId: widget.details.id,
        toSource: sourceId,
      );
      if (!mounted) return;
      setState(() {
        candidates = found;
        pickedUrl = found.firstOrNull?.remoteUrl;
        message = found.isEmpty ? 'No matches on that source' : null;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => message = 'Search failed: $error');
    }
  }

  Future<void> _apply() async {
    final target = targetSource;
    final picked = pickedUrl;
    if (target == null || picked == null) return;

    setState(() => busy = true);
    try {
      final results = await widget.vault.migrationApply(
        toSource: target,
        pairs: [(widget.details.id, picked)],
      );
      final newId = results.firstOrNull?.toWorkId;
      if (newId == null) {
        if (!mounted) return;
        setState(() {
          busy = false;
          message = 'Migration failed for this work';
        });
        return;
      }

      final migrated = await widget.vault.getWork(workId: newId);
      if (!mounted) return;
      Navigator.of(context).pop(migrated);
    } catch (error) {
      if (!mounted) return;
      setState(() {
        busy = false;
        message = 'Migration failed: $error';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('Migrate "${widget.details.title}"'),
      content: SizedBox(
        width: 380,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Read chapters carry over. The original entry is removed.',
              style: Theme.of(context).textTheme.bodySmall,
            ),
            const SizedBox(height: 12),
            DropdownButtonFormField<String>(
              decoration: const InputDecoration(labelText: 'Target source'),
              items: [
                for (final source in widget.sources)
                  DropdownMenuItem(value: source.id, child: Text(source.name)),
              ],
              onChanged: busy
                  ? null
                  : (value) {
                      if (value != null) _findMatches(value);
                    },
            ),
            const SizedBox(height: 12),
            if (message != null)
              Text(message!, style: Theme.of(context).textTheme.bodySmall),
            if (candidates.isNotEmpty)
              SizedBox(
                height: 200,
                child: ListView(
                  children: [
                    for (final candidate in candidates)
                      RadioListTile<String>(
                        value: candidate.remoteUrl,
                        groupValue: pickedUrl,
                        onChanged: busy
                            ? null
                            : (value) => setState(() => pickedUrl = value),
                        title: Text(
                          candidate.title,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                  ],
                ),
              ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: busy ? null : () => Navigator.of(context).pop(),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: busy || pickedUrl == null ? null : _apply,
          child: Text(busy ? 'Migrating…' : 'Migrate'),
        ),
      ],
    );
  }
}
