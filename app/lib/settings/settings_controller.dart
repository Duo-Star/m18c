import 'package:material_ui/material_ui.dart';
import 'package:m18c/src/rust/api.dart';

/// Holds the current settings and exposes Flutter-friendly values.
class SettingsController extends ChangeNotifier {
  SettingsController(this._settings);

  SettingsDto _settings;

  SettingsDto get settings => _settings;

  ThemeMode get themeMode => switch (_settings.ui.themeMode) {
    'light' => ThemeMode.light,
    'dark' => ThemeMode.dark,
    _ => ThemeMode.system,
  };

  Locale? get locale => switch (_settings.ui.language) {
    'zh' => const Locale('zh'),
    'en' => const Locale('en'),
    _ => null,
  };

  bool get dynamicColor => _settings.ui.colorMode == 'dynamic';

  Color get seedColor => parseSeedColor(_settings.ui.seedColor);

  /// Update the in-memory settings immediately so the UI can rebuild.
  void applyLocal(SettingsDto value) {
    _settings = value;
    notifyListeners();
  }

  Future<void> save() => saveSettings(settings: _settings);
}

Color parseSeedColor(String value) {
  final hex = value.replaceFirst('#', '');
  if (hex.length != 6) return const Color(0xFF6750A4);
  final parsed = int.tryParse(hex, radix: 16);
  if (parsed == null) return const Color(0xFF6750A4);
  return Color(0xFF000000 | parsed);
}

String colorToHex(Color color) {
  final value = color.toARGB32() & 0x00FFFFFF;
  return '#${value.toRadixString(16).padLeft(6, '0').toUpperCase()}';
}
