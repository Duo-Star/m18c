import 'package:flutter/foundation.dart';

/// Cross-page dirty flags. Pages are kept alive by the shell's IndexedStack,
/// so they need an explicit signal when their data may be stale.
class RefreshFlags extends ChangeNotifier {
  RefreshFlags._();

  static final RefreshFlags instance = RefreshFlags._();

  bool libraryDirty = false;
  bool favoritesDirty = false;

  void markLibraryDirty() {
    if (libraryDirty) return;
    libraryDirty = true;
    notifyListeners();
  }

  void markFavoritesDirty() {
    if (favoritesDirty) return;
    favoritesDirty = true;
    notifyListeners();
  }

  void clearLibrary() {
    if (!libraryDirty) return;
    libraryDirty = false;
    notifyListeners();
  }

  void clearFavorites() {
    if (!favoritesDirty) return;
    favoritesDirty = false;
    notifyListeners();
  }
}
