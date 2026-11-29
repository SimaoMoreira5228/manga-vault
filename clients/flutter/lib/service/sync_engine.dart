import 'remote_service.dart';
import 'vault_service.dart';

class SyncReport {
  const SyncReport({required this.pushed, required this.pulled});

  final Map<String, dynamic> pushed;
  final Map<String, dynamic> pulled;
}

class SyncEngine {
  SyncEngine({required this.local, required this.remote});

  final VaultService local;
  final VaultService remote;

  Future<SyncReport> synchronize() async {
    final localState = await local.exportSyncState();
    await remote.applySyncState(localState);

    final remoteState = await remote.exportSyncState();
    await local.applySyncState(remoteState);
    await _mirrorPlugins();

    return SyncReport(pushed: localState, pulled: remoteState);
  }

  Future<void> _mirrorPlugins() async {
    final server = remote;
    if (server is! RemoteService) return;

    final PluginMirror mirror;
    try {
      mirror = await server.pluginMirror();
    } catch (_) {
      return;
    }

    final known = {for (final repo in await local.pluginRepos()) repo.url};
    for (final url in mirror.repoUrls) {
      if (known.contains(url)) continue;
      try {
        await local.addPluginRepo(url: url);
      } catch (_) {}
    }

    final catalog = await local.pluginCatalog().catchError(
      (_) => <CatalogItem>[],
    );
    final installed = {
      for (final item in catalog)
        if (item.installedVersion != null) item.id,
    };
    for (final plugin in mirror.installed) {
      if (installed.contains(plugin.id)) continue;
      try {
        await local.installPlugin(pluginId: plugin.id, repoId: plugin.repoId);
      } catch (_) {}
    }
  }
}
