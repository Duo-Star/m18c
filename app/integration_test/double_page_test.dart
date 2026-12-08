import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/main.dart' as app;
import 'package:m18c/reader/chapter_reader_page.dart';
import 'package:path_provider/path_provider.dart';

const _comicId = 992001;
const _chapterId = 992002;
const _comicName = 'Double Page Fixture';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('wide reader shows two pages and narrow shows one', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(2400, 1600);
    tester.view.devicePixelRatio = 2.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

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
    await settingsFile.writeAsString('[reader]\nmode = "auto"\n');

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
    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.byType(ChapterReaderPage), findsOneWidget);
    expect(find.text('1-2 / 3'), findsOneWidget);
    final wide = tester.widget<PageView>(find.byType(PageView));
    expect(wide.childrenDelegate.estimatedChildCount, 2);

    tester.view.physicalSize = const Size(1600, 1600);
    await tester.pumpAndSettle(const Duration(milliseconds: 500));
    final narrow = tester.widget<PageView>(find.byType(PageView));
    expect(narrow.childrenDelegate.estimatedChildCount, 3);
    expect(find.text('1 / 3'), findsOneWidget);
  });
}
