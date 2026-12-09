import 'package:material_ui/material_ui.dart';
import 'package:m18c/src/rust/api.dart';

/// Reading layout after resolving the `auto` preference.
enum ReaderMode { paged, vertical }

const defaultReaderSettings = ReaderSettingsDto(
  mode: 'auto',
  direction: 'ltr',
  background: 'black',
  tapZones: true,
  doubleTapZoom: true,
  keepScreenOn: true,
  autoNext: true,
  pageGap: true,
);

ReaderMode resolveReaderMode(ReaderSettingsDto settings, double width) {
  return switch (settings.mode) {
    'paged' => ReaderMode.paged,
    'vertical' => ReaderMode.vertical,
    _ => width < 700 ? ReaderMode.vertical : ReaderMode.paged,
  };
}

/// Wide landscape windows can show two pages side by side in paged mode.
bool useDoublePage(ReaderMode mode, Size size) {
  return mode == ReaderMode.paged &&
      size.width >= 900 &&
      size.width >= size.height;
}

/// Reader colors derived from the background preference.
class ReaderPalette {
  const ReaderPalette({
    required this.background,
    required this.foreground,
    required this.secondary,
    required this.isLight,
  });

  final Color background;
  final Color foreground;
  final Color secondary;
  final bool isLight;

  factory ReaderPalette.from(String background) {
    return switch (background) {
      'white' => const ReaderPalette(
        background: Color(0xFFFAFAFA),
        foreground: Color(0xFF1A1A1A),
        secondary: Color(0x99000000),
        isLight: true,
      ),
      'dark' => const ReaderPalette(
        background: Color(0xFF121212),
        foreground: Color(0xFFF5F5F5),
        secondary: Color(0xB3FFFFFF),
        isLight: false,
      ),
      _ => const ReaderPalette(
        background: Color(0xFF000000),
        foreground: Color(0xFFF5F5F5),
        secondary: Color(0xB3FFFFFF),
        isLight: false,
      ),
    };
  }

  Color get chromeStart =>
      isLight ? const Color(0xD9FFFFFF) : const Color(0xD9000000);
}
