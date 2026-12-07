import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/src/rust/api.dart';

/// Shared editable settings draft for the settings hub and its subpages.
class SettingsDraftController extends ChangeNotifier {
  SettingsDraftController({required this.base}) : _draft = base.settings {
    _lastBase = base.settings;
    base.addListener(_onBaseChanged);
  }

  final SettingsController base;

  late SettingsDto _draft;
  late SettingsDto _lastBase;
  Timer? _saveTimer;
  bool _saving = false;
  bool _dirty = false;
  bool _disposed = false;
  String? _error;

  SettingsDto get draft => _draft;
  bool get saving => _saving;
  String? get error => _error;

  void update(SettingsDto next, {bool immediate = false}) {
    _draft = next;
    base.applyLocal(next);
    _saveTimer?.cancel();
    if (immediate) {
      unawaited(save());
    } else {
      _saveTimer = Timer(const Duration(milliseconds: 600), () {
        unawaited(save());
      });
    }
    _notify();
  }

  void _onBaseChanged() {
    final next = base.settings;
    final previous = _lastBase;
    if (next == previous) return;
    _lastBase = next;
    // External changes (for example the app-bar theme toggle) should be
    // reflected unless the user has an unsaved draft.
    if (_draft == previous) {
      _draft = next;
      _notify();
    }
  }

  Future<void> save() async {
    _saveTimer?.cancel();
    if (_saving) {
      _dirty = true;
      return;
    }
    _saving = true;
    _notify();
    do {
      _dirty = false;
      final snapshot = _draft;
      try {
        await saveSettings(settings: snapshot);
        _error = null;
      } catch (error) {
        _error = error.toString();
      }
    } while (_dirty);
    _saving = false;
    _notify();
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _saveTimer?.cancel();
    base.removeListener(_onBaseChanged);
    unawaited(saveSettings(settings: _draft).catchError((Object _) {}));
    super.dispose();
  }
}
