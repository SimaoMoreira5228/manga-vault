import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';

import '../service/vault_service.dart';

class TachiyomiImportPage extends StatefulWidget {
  const TachiyomiImportPage({super.key, required this.vault});

  final VaultService vault;

  @override
  State<TachiyomiImportPage> createState() => _TachiyomiImportPageState();
}

class _TachiyomiImportPageState extends State<TachiyomiImportPage> {
  List<SourceSummary> _sources = const [];
  String? _sourceId;
  bool _busy = false;
  String? _error;
  TachiyomiImportSummary? _report;

  @override
  void initState() {
    super.initState();
    _loadSources();
  }

  Future<void> _loadSources() async {
    final all = await widget.vault.listSources();
    final manga = all.where((source) => source.kind == 'manga').toList();
    if (!mounted) return;

    setState(() {
      _sources = manga;
      _sourceId = manga.isEmpty ? null : manga.first.id;
    });
  }

  Future<void> _pick() async {
    final sourceId = _sourceId;
    if (sourceId == null) return;

    final picked = await FilePicker.pickFiles();
    if (picked.isEmpty) return;

    final path = picked.first.path;
    if (path == null) return;

    setState(() {
      _busy = true;
      _error = null;
      _report = null;
    });

    try {
      final bytes = await File(path).readAsBytes();
      final report = await widget.vault.importTachiyomiBackup(
        bytes: bytes,
        sourceId: sourceId,
      );
      if (mounted) setState(() => _report = report);
    } catch (error) {
      if (mounted) setState(() => _error = '$error');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final report = _report;

    return Scaffold(
      appBar: AppBar(title: const Text('Import from Mihon')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          const Text(
            'Reads a .tachibk backup from Mihon, Tachiyomi or Suwayomi and '
            're-finds each favourite on the source you choose by exact title. '
            'Categories and read chapters carry over.',
          ),
          const SizedBox(height: 16),
          if (_sources.isEmpty)
            const Text('Install a manga source first.')
          else ...[
            DropdownButtonFormField<String>(
              initialValue: _sourceId,
              decoration: const InputDecoration(labelText: 'Match against'),
              items: [
                for (final source in _sources)
                  DropdownMenuItem(value: source.id, child: Text(source.name)),
              ],
              onChanged: _busy ? null : (id) => setState(() => _sourceId = id),
            ),
            const SizedBox(height: 16),
            FilledButton.icon(
              onPressed: _busy ? null : _pick,
              icon: _busy
                  ? const SizedBox.square(
                      dimension: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.upload_file),
              label: Text(_busy ? 'Importing…' : 'Choose backup'),
            ),
          ],
          if (_error != null) ...[
            const SizedBox(height: 16),
            Text(
              _error!,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ],
          if (report != null) ...[
            const SizedBox(height: 16),
            Text(
              'Imported ${report.imported} of ${report.total}, '
              '${report.chaptersMarkedRead} chapters marked read.',
            ),
            for (final item in report.skipped)
              ListTile(
                dense: true,
                title: Text(item.title),
                subtitle: Text(item.reason),
              ),
          ],
        ],
      ),
    );
  }
}
