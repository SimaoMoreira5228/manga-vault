import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/service/sync_engine.dart';
import 'package:manga_vault/service/vault_service.dart';

import 'fake_vault.dart';

class _StateVault extends FakeVault {
  _StateVault(this.exported);

  final String exported;
  final applied = <String>[];

  @override
  Future<String> exportSyncState() async => exported;

  @override
  Future<void> applySyncState(String stateJson) async {
    applied.add(stateJson);
  }
}

void main() {
  test(
    'the state is handed over as the exact text, never re-encoded',
    () async {
      final local = _StateVault('{"works": [ 1,2 ]}');
      final remote = _StateVault('{"entries":   []}');

      await SyncEngine(
        local: local as VaultService,
        remote: remote,
      ).synchronize();

      expect(remote.applied, ['{"works": [ 1,2 ]}']);
      expect(local.applied, ['{"entries":   []}']);
    },
  );
}
