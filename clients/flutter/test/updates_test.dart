import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/pages/updates.dart';
import 'package:manga_vault/service/vault_service.dart';

import 'fake_vault.dart';

UpdateEntry _entry(int index, {DateTime? foundAt, bool read = false}) =>
    UpdateEntry(
      chapterId: 'c$index',
      chapterTitle: 'Chapter $index',
      foundAt: (foundAt ?? DateTime.now()).toIso8601String(),
      workId: 'w$index',
      workTitle: 'Work $index',
      remoteUrl: 'https://s/$index',
      read: read,
    );

Future<void> _show(WidgetTester tester, FakeVault vault) async {
  await tester.pumpWidget(MaterialApp(home: UpdatesPage(vault: vault)));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('groups new chapters under the day they were found', (
    tester,
  ) async {
    final vault = FakeVault();
    vault.updateEntries.addAll([
      _entry(1),
      _entry(2, foundAt: DateTime.now().subtract(const Duration(days: 1))),
    ]);

    await _show(tester, vault);

    expect(find.text('Today'), findsOneWidget);
    expect(find.text('Yesterday'), findsOneWidget);
    expect(find.text('Work 1'), findsOneWidget);
    expect(find.text('Chapter 2'), findsOneWidget);
  });

  testWidgets('says so when nothing new was found', (tester) async {
    await _show(tester, FakeVault());

    expect(find.textContaining('Nothing new yet'), findsOneWidget);
  });

  testWidgets('checking the library queues a refresh for every work', (
    tester,
  ) async {
    final vault = FakeVault();
    vault.updateEntries.add(_entry(1));
    await _show(tester, vault);

    await tester.tap(find.byTooltip('Check library for new chapters'));
    await tester.pumpAndSettle();

    expect(vault.refreshAllCalls, 1);
  });

  testWidgets('scrolling to the end loads the next page of updates', (
    tester,
  ) async {
    final vault = FakeVault();
    vault.updateEntries.addAll([for (var i = 0; i < 120; i += 1) _entry(i)]);
    await _show(tester, vault);

    await tester.drag(find.byType(ListView), const Offset(0, -20000));
    await tester.pumpAndSettle();

    expect(vault.updateOffsets, containsAllInOrder([0, pageSize]));
  });
}
