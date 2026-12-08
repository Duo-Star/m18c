import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/main.dart' as app;
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/reader/chapter_reader_page.dart';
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

    final settingsFile = File('${support.path}/settings.toml');
    final originalSettings = await settingsFile.exists()
        ? await settingsFile.readAsString()
        : null;
    var settingsText = originalSettings ?? '';
    final libraryField = RegExp(r'^library\s*=.*$', multiLine: true);
    if (libraryField.hasMatch(settingsText)) {
      settingsText = settingsText.replaceAll(libraryField, 'library = 1');
    } else if (settingsText.contains('[layout]')) {
      settingsText = settingsText.replaceFirst(
        '[layout]',
        '[layout]\nlibrary = 1',
      );
    } else {
      settingsText = '$settingsText\n[layout]\nlibrary = 1\n';
    }
    await settingsFile.writeAsString(settingsText);
    addTearDown(() async {
      if (originalSettings == null) {
        if (await settingsFile.exists()) await settingsFile.delete();
      } else {
        await settingsFile.writeAsString(originalSettings);
      }
    });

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

    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle(const Duration(seconds: 1));

    await tester.tap(find.byIcon(Icons.settings_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));

    expect(find.text('设置'), findsWidgets);
    expect(find.text('外观'), findsOneWidget);
    expect(find.text('网络'), findsOneWidget);
    expect(find.text('下载'), findsWidgets);

    await tester.tap(find.text('外观').first);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('语言'), findsOneWidget);

    await tester.tap(find.text('English'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('Appearance'), findsOneWidget);

    await tester.tap(find.text('中文'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('外观'), findsWidgets);
    Navigator.of(tester.element(find.text('语言'))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('设置'), findsWidgets);

    await tester.tap(find.text('阅读器').first);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.text('纵向'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    final verticalSelected = tester
        .widgetList<SegmentedButton<String>>(
          find.byType(SegmentedButton<String>),
        )
        .any((button) => button.selected.contains('vertical'));
    expect(verticalSelected, isTrue);
    final savedSettings = await File('${support.path}/settings.toml')
        .readAsString();
    expect(savedSettings, contains('mode = "vertical"'));
    Navigator.of(tester.element(find.text('纵向'))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));

    await tester.tap(find.byIcon(Icons.collections_bookmark_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.byIcon(Icons.refresh).last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.text('本地库存'), findsWidgets);
    expect(find.textContaining(_comicName), findsWidgets);

    await tester.tap(find.textContaining(_comicName).first);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.ensureVisible(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 3));

    expect(find.byType(ComicDetailPage), findsOneWidget);
    expect(find.text('本地详情'), findsOneWidget);
    await tester.tap(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(find.byType(ChapterReaderPage), findsOneWidget);
    expect(find.text('加载章节失败'), findsNothing);

    Navigator.of(tester.element(find.byType(ChapterReaderPage))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));
    Navigator.of(tester.element(find.byType(ComicDetailPage))).pop();
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.byType(ComicDetailPage), findsNothing);
    await tester.ensureVisible(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle();
    await tester.longPress(find.text('Fixture Chapter').last);
    await tester.pumpAndSettle();
    await tester.drag(find.byType(ListView).last, const Offset(0, 2000));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.delete_outline), findsOneWidget);

    await tester.tap(find.byIcon(Icons.delete_outline));
    await tester.pumpAndSettle();
    expect(find.text('删除本地文件？'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, '删除'));
    await tester.pumpAndSettle(const Duration(seconds: 2));

    expect(await comicDir.exists(), isFalse);
    expect(find.textContaining(_comicName), findsNothing);

    await tester.tap(find.byIcon(Icons.download_outlined).last);
    await tester.pumpAndSettle(const Duration(seconds: 1));
    // Deleting the chapter also removed its matching download job.
    expect(find.text('还没有下载任务'), findsOneWidget);
  });
}
