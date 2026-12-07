import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/main.dart' as app;
import 'package:m18c/pages/chapter_reader_page.dart';
import 'package:path_provider/path_provider.dart';

const _comicId = 990001;
const _chapterId = 990002;
const _comicName = 'Fixture Comic';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('settings, restored queue and library render on Linux', (
    tester,
  ) async {
    final support = await getApplicationSupportDirectory();
    final comicDir = Directory('${support.path}/downloads/$_comicId');
    final chapterDir = Directory('${comicDir.path}/$_chapterId');
    await chapterDir.create(recursive: true);
    await File('${chapterDir.path}/0001.jpg').writeAsBytes(
      base64Decode(
        '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQ'
        'FxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/wAALCAACAAIB'
        'AREA/8QAFAABAAAAAAAAAAAAAAAAAAAACP/EABQQAQAAAAAAAAAAAAAAAAAAAAD/'
        '2gAIAQEAAD8AVL//2Q==',
      ),
    );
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
            'pages': 1,
            'downloaded': 1,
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
        'pages': 1,
        'downloaded': 1,
        'completed': true,
        'images': ['00001.webp'],
        'updated_at': 9999999999,
      }),
    );

    final queueFile = File('${support.path}/downloads.json');
    await queueFile.writeAsString(
      jsonEncode({
        'version': 1,
        'next_id': 2,
        'jobs': [
          {
            'id': 1,
            'comic_id': _comicId,
            'comic_name': _comicName,
            'cover_url': '',
            'chapter_id': _chapterId,
            'chapter_title': 'Fixture Chapter',
            'downloaded': 1,
            'total': 1,
            'status': 'paused',
            'error': '',
            'output_dir': chapterDir.path,
            'created_at': 1,
            'updated_at': 1,
          },
        ],
      }),
    );

    addTearDown(() async {
      if (await queueFile.exists()) await queueFile.delete();
      if (await comicDir.exists()) await comicDir.delete(recursive: true);
      final exportDir = Directory(
        '${support.path}/downloads/exports/$_comicName',
      );
      if (await exportDir.exists()) await exportDir.delete(recursive: true);
    });

    await app.main();
    await tester.pumpAndSettle(const Duration(seconds: 1));

    await tester.tap(find.byIcon(Icons.download_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('已暂停'), findsOneWidget);
    expect(find.textContaining(_comicName), findsWidgets);

    await tester.tap(find.byIcon(Icons.settings_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));

    expect(find.text('设置'), findsWidgets);
    expect(find.text('外观'), findsOneWidget);
    expect(find.text('网络'), findsOneWidget);
    expect(find.text('下载'), findsWidgets);
    expect(find.text('缓存'), findsOneWidget);

    await tester.tap(find.text('English'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('Settings'), findsWidgets);
    expect(find.text('Appearance'), findsOneWidget);

    await tester.tap(find.text('中文'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('设置'), findsWidgets);

    await tester.tap(find.byIcon(Icons.collections_bookmark_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.byIcon(Icons.refresh).last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.text('本地库存'), findsWidgets);
    expect(find.textContaining(_comicName), findsWidgets);

    await tester.tap(find.textContaining(_comicName).first);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.text('导出全部 CBZ'));
    await tester.pumpAndSettle(const Duration(seconds: 2));
    expect(find.textContaining('已导出'), findsOneWidget);

    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.byType(ChapterReaderPage), findsOneWidget);
    expect(find.text('加载章节失败'), findsNothing);
  });
}
