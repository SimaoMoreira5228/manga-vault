import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/main.dart';
import 'package:manga_vault/pages/settings.dart';

import 'fake_vault.dart';

Future<void> _openHome(WidgetTester tester, {required bool isLocal}) async {
  await tester.pumpWidget(
    MaterialApp(
      home: HomePage(
        service: FakeVault(),
        isLocal: isLocal,
        restartSession: () {},
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('the bottom bar has five destinations including Updates', (
    tester,
  ) async {
    await _openHome(tester, isLocal: true);

    final labels = tester
        .widgetList<NavigationDestination>(find.byType(NavigationDestination))
        .map((destination) => destination.label)
        .toList();

    expect(labels, ['Discover', 'Library', 'Updates', 'History', 'Settings']);
  });

  testWidgets('plugins and local files live under settings', (tester) async {
    tester.view.physicalSize = const Size(800, 2400);
    addTearDown(tester.view.resetPhysicalSize);
    await _openHome(tester, isLocal: true);

    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(find.text('Plugins'), 200);

    expect(find.text('Plugins'), findsOneWidget);
    expect(find.text('Local files'), findsOneWidget);
    expect(find.text('Import from Mihon'), findsOneWidget);
  });

  testWidgets('a server account has no local files entry', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: SettingsPage(
          service: FakeVault(),
          isLocal: false,
          restartSession: () {},
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(find.text('Plugins'), 200);

    expect(find.text('Local files'), findsNothing);
  });
}
