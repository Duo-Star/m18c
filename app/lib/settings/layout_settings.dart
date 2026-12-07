import 'package:material_ui/material_ui.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/src/rust/api.dart';

enum ComicSurface { home, search, favorites, weekly, library, related }

/// Maximum columns supported by the current window.
int maxLayoutColumns(BuildContext context) {
  final size = MediaQuery.sizeOf(context);
  if (size.width >= 900) return 6;
  if (size.width > size.height) return 4;
  return 3;
}

int layoutValue(LayoutSettingsDto layout, ComicSurface surface) {
  return switch (surface) {
    ComicSurface.home => layout.home,
    ComicSurface.search => layout.search,
    ComicSurface.favorites => layout.favorites,
    ComicSurface.weekly => layout.weekly,
    ComicSurface.library => layout.library_,
    ComicSurface.related => layout.related,
  };
}

LayoutSettingsDto withLayoutValue(
  LayoutSettingsDto layout,
  ComicSurface surface,
  int value,
) {
  return switch (surface) {
    ComicSurface.home => layout.copyWith(home: value),
    ComicSurface.search => layout.copyWith(search: value),
    ComicSurface.favorites => layout.copyWith(favorites: value),
    ComicSurface.weekly => layout.copyWith(weekly: value),
    ComicSurface.library => layout.copyWith(library: value),
    ComicSurface.related => layout.copyWith(related: value),
  };
}

/// Resolve a persisted preference (0 = automatic) to an actual column count.
int resolveLayoutColumns(
  int setting,
  BuildContext context, {
  ComicSurface? surface,
}) {
  final max = maxLayoutColumns(context);
  if (setting > 0) return setting.clamp(1, max);
  // Library auto keeps the established expandable list; users opt into grid.
  if (surface == ComicSurface.library) return 1;
  final width = MediaQuery.sizeOf(context).width;
  if (width >= 1100) return 4;
  if (width >= 700) return 3;
  return 2;
}

int columnsFor(
  SettingsController controller,
  ComicSurface surface,
  BuildContext context,
) {
  return resolveLayoutColumns(
    layoutValue(controller.settings.layout, surface),
    context,
    surface: surface,
  );
}

void setColumns(
  SettingsController controller,
  ComicSurface surface,
  int value,
) {
  final next = controller.settings.copyWith(
    layout: withLayoutValue(controller.settings.layout, surface, value),
  );
  controller.applyLocal(next);
  controller.save().catchError((Object _) {});
}
