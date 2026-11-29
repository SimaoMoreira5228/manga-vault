import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/pages/sources.dart';
import 'package:manga_vault/service/vault_service.dart';

import 'fake_vault.dart';

class _RejectingVault extends FakeVault {
  @override
  Future<List<PluginRepo>> pluginRepos() async => const [];

  @override
  Future<List<CatalogItem>> pluginCatalog() async => const [];

  @override
  Future<PluginRepo> addPluginRepo({required String url}) async {
    throw Exception('repository answered HTTP 404');
  }
}

void main() {
  testWidgets('a repository that cannot be added says why', (tester) async {
    await tester.pumpWidget(
      MaterialApp(home: SourcesPage(vault: _RejectingVault())),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.add));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byType(TextField),
      'https://example.org/x.json',
    );
    await tester.tap(find.text('Add'));
    await tester.pumpAndSettle();

    expect(
      find.textContaining('Could not add that repository'),
      findsOneWidget,
    );
    expect(find.textContaining('HTTP 404'), findsOneWidget);
  });
}
