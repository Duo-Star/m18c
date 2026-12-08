import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/src/rust/frb_generated.dart';

/// Network integration test. Not run in CI by default.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await RustLib.init();
    final root = Directory.systemTemp.createTempSync('m18c-test-');
    await initStorage(
      dataDir: '${root.path}/data',
      cacheDir: '${root.path}/cache',
    );
  });

  test('search by JM id returns a comic', () async {
    final page = await searchComics(keyword: '384524', page: 1, sort: 'latest');
    expect(page.comics, isNotEmpty);
    expect(page.comics.first.id, 384524);
    expect(page.comics.first.name, isNotEmpty);
  });

  test('comic detail returns chapters', () async {
    final comic = await getComic(id: 384524);
    expect(comic.id, 384524);
    expect(comic.name, isNotEmpty);
    expect(comic.chapters, isNotEmpty);
  });

  test('chapter and cached page load', () async {
    final chapter = await getChapter(id: 384524);
    expect(chapter.images, isNotEmpty);

    final path = await getPagePath(
      chapterId: 384524,
      filename: chapter.images.first,
    );
    final file = File(path);
    expect(file.existsSync(), isTrue);
    expect(file.lengthSync(), greaterThan(0));
  });

  test('reading progress round trip', () async {
    await saveReadingProgress(
      chapterId: 384524,
      comicId: 384524,
      page: 12,
      total: 137,
    );
    final progress = await getReadingProgress(comicId: 384524, chapterId: 384524);
    expect(progress, isNotNull);
    expect(progress!.page, 12);
    expect(progress.total, 137);
  });

  test('keyword search returns results', () async {
    final page = await searchComics(
      keyword: '藤本タツキ',
      page: 1,
      sort: 'latest',
    );
    expect(page.comics, isNotEmpty);
  });
}
