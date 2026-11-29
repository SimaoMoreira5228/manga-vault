import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/pages/work_page.dart';
import 'package:manga_vault/service/vault_service.dart';

import 'fake_vault.dart';

const _chapters = [
  ChapterSummary(id: 'c1', title: 'Chapter 1', sortIndex: 0),
  ChapterSummary(id: 'c2', title: 'Chapter 2', sortIndex: 1),
];

WorkDetails _work({required bool inLibrary}) => WorkDetails(
  id: 'w1',
  sourceId: 'katana',
  remoteUrl: 'https://s/w1',
  kind: 'manga',
  title: 'Shadow Slave',
  description: 'A long description.',
  authors: const ['Guiltythree'],
  genres: const ['Action'],
  chapters: _chapters,
  inLibrary: inLibrary,
);

Future<FakeVault> _open(WidgetTester tester, {required bool inLibrary}) async {
  final work = _work(inLibrary: inLibrary);
  final vault = FakeVault(works: {'w1': work});
  await tester.pumpWidget(
    MaterialApp(
      home: WorkPage(vault: vault, details: work),
    ),
  );
  await tester.pumpAndSettle();
  return vault;
}

void main() {
  testWidgets('a work opened from browsing is not in the library', (
    tester,
  ) async {
    await _open(tester, inLibrary: false);

    expect(find.text('Add to library'), findsOneWidget);
    expect(find.text('In library'), findsNothing);
  });

  testWidgets('a library work shows its real library state', (tester) async {
    await _open(tester, inLibrary: true);

    expect(find.text('In library'), findsOneWidget);
  });

  testWidgets('adding to the library is explicit', (tester) async {
    final vault = await _open(tester, inLibrary: false);

    await tester.tap(find.text('Add to library'));
    await tester.pumpAndSettle();

    expect(vault.libraryChanges, [(workId: 'w1', added: true)]);
    expect(find.text('In library'), findsOneWidget);
  });

  testWidgets('an unread work offers to start reading and marks nothing read', (
    tester,
  ) async {
    final vault = await _open(tester, inLibrary: true);

    expect(find.text('Start reading'), findsOneWidget);
    expect(vault.readMarks, isEmpty);
  });

  testWidgets('a long description expands and collapses', (tester) async {
    final long = _work(inLibrary: true);
    final vault = FakeVault(
      works: {
        'w1': WorkDetails(
          id: long.id,
          sourceId: long.sourceId,
          remoteUrl: long.remoteUrl,
          kind: long.kind,
          title: long.title,
          description: 'word ' * 80,
          authors: long.authors,
          genres: long.genres,
          chapters: long.chapters,
          inLibrary: true,
        ),
      },
    );
    await tester.pumpWidget(
      MaterialApp(
        home: WorkPage(vault: vault, details: long),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Read more'));
    await tester.pumpAndSettle();

    expect(find.text('Show less'), findsOneWidget);
  });
}
