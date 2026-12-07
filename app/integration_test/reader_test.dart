import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/main.dart' as app;
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/reader/chapter_reader_page.dart';
import 'package:path_provider/path_provider.dart';
import 'package:scrollable_positioned_list/scrollable_positioned_list.dart';

const _comicId = 991001;
const _chapterId = 991002;
const _comicName = 'Reader Fixture';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('vertical reader renders and reader settings persist', (
    tester,
  ) async {
    final support = await getApplicationSupportDirectory();
    final comicDir = Directory('${support.path}/downloads/$_comicId');
    final chapterDir = Directory('${comicDir.path}/$_chapterId');
    await chapterDir.create(recursive: true);

    const jpeg =
        '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQ'
        'FxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/wAALCAACAAIB'
        'AREA/8QAFAABAAAAAAAAAAAAAAAAAAAACP/EABQQAQAAAAAAAAAAAAAAAAAAAAD/'
        '2gAIAQEAAD8AVL//2Q==';
    for (var index = 1; index <= 3; index++) {
      await File('${chapterDir.path}/${index.toString().padLeft(4, '0')}.jpg')
          .writeAsBytes(base64Decode(jpeg));
    }

    await File('${comicDir.path}/comic.json').writeAsString(
      jsonEncode({
        'version': 1,
        'id': _comicId,
        'name': _comicName,
        'cover_url': '',
        'chapters': [
          {
            'id': _chapterId,
            'title': 'Fixture Chapter',
            'pages': 3,
            'downloaded': 3,
            'completed': true,
            'updated_at': 1,
          },
        ],
        'updated_at': 9999999999,
      }),
    );
    await File('${chapterDir.path}/chapter.json').writeAsString(
      jsonEncode({
        'version': 1,
        'comic_id': _comicId,
        'chapter_id': _chapterId,
        'title': 'Fixture Chapter',
        'pages': 3,
        'downloaded': 3,
        'completed': true,
        'images': ['00001.webp', '00002.webp', '00003.webp'],
        'updated_at': 9999999999,
      }),
    );

    final settingsFile = File('${support.path}/settings.toml');
    final originalSettings = await settingsFile.exists()
        ? await settingsFile.readAsString()
        : null;
    await settingsFile.writeAsString('[reader]\nmode = "vertical"\n');

    addTearDown(() async {
      if (originalSettings == null) {
        if (await settingsFile.exists()) await settingsFile.delete();
      } else {
        await settingsFile.writeAsString(originalSettings);
      }
      if (await comicDir.exists()) await comicDir.delete(recursive: true);
    });

    await app.main();
    await tester.pumpAndSettle(const Duration(seconds: 1));

    await tester.tap(find.byIcon(Icons.collections_bookmark_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.byIcon(Icons.refresh).last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    await tester.tap(find.textContaining(_comicName).first);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 2));
    expect(find.byType(ComicDetailPage), findsOneWidget);
    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.byType(ChapterReaderPage), findsOneWidget);
    expect(find.byType(ScrollablePositionedList), findsOneWidget);
    expect(find.text('3 pages'), findsOneWidget);

    await tester.drag(
      find.byType(ScrollablePositionedList),
      const Offset(0, -320),
    );
    await tester.pumpAndSettle(const Duration(milliseconds: 500));

    final chromeOpacity = tester
        .widget<AnimatedOpacity>(
          find
              .ancestor(
                of: find.byIcon(Icons.tune),
                matching: find.byType(AnimatedOpacity),
              )
              .first,
        )
        .opacity;
    if (chromeOpacity == 0) {
      await tester.tapAt(
        tester.getCenter(find.byType(ScrollablePositionedList)),
      );
      await tester.pump(const Duration(milliseconds: 500));
    }
    await tester.tap(find.byIcon(Icons.tune));
    await tester.pumpAndSettle();
    expect(find.text('阅读器设置'), findsOneWidget);

    await tester.tap(find.text('翻页'));
    await tester.pumpAndSettle();
    final sheetContext = tester.element(find.text('阅读器设置'));
    Navigator.of(sheetContext).pop();
    await tester.pumpAndSettle();

    expect(find.byType(PageView), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 500));

    final persisted = await settingsFile.readAsString();
    expect(persisted, contains('mode = "paged"'));

    Navigator.of(tester.element(find.byType(ChapterReaderPage))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));
    Navigator.of(tester.element(find.byType(ComicDetailPage))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));

    await tester.tap(find.text('阅读历史'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.textContaining(_comicName), findsWidgets);
    expect(find.textContaining('/3'), findsWidgets);
  });
}
