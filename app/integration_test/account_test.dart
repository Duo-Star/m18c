import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:m18c/main.dart' as app;
import 'package:m18c/src/rust/api.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  final username = Platform.environment['M18C_TEST_USER'];
  final password = Platform.environment['M18C_TEST_PASSWORD'];
  final configured = username != null && password != null;

  testWidgets(
    'login session, favorites and weekly are reachable',
    (tester) async {
      if (username == null || password == null) return;
      await app.main();
      await tester.pumpAndSettle(const Duration(seconds: 1));

      await login(username: username, password: password);
      final current = await getCurrentUser();
      expect(current, isNotNull);
      expect(current!.username, isNotEmpty);

      final favorites = await favoritePage(page: 1, sort: 'mr', folderId: 0);
      expect(favorites.comics, isNotEmpty);

      // Rebuild the HTTP client from the persisted session file.
      await saveSettings(settings: await loadSettings());
      final favoritesAfterReload =
          await favoritePage(page: 1, sort: 'mr', folderId: 0);
      expect(favoritesAfterReload.comics, isNotEmpty);

      final info = await weeklyInfo();
      expect(info.categories, isNotEmpty);
      expect(info.types, isNotEmpty);
      final weekly = await weeklyList(
        categoryId: info.categories.first.id,
        kind: info.types.first.id,
      );
      expect(weekly.comics, isNotEmpty);

      await logout();
      expect(await getCurrentUser(), isNull);
    },
    skip: !configured,
  );
}
