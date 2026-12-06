import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/src/rust/frb_generated.dart';

/// Network integration test. Not run in CI by default.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await RustLib.init();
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

  test('keyword search returns results', () async {
    final page = await searchComics(
      keyword: '藤本タツキ',
      page: 1,
      sort: 'latest',
    );
    expect(page.comics, isNotEmpty);
  });
}
