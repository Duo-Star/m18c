import 'package:material_ui/material_ui.dart';
import 'package:m18c/settings/settings_controller.dart';

/// Makes the app settings controller available to detail pages without
/// threading it through every navigation call.
class SettingsScope extends InheritedNotifier<SettingsController> {
  const SettingsScope({
    super.key,
    required SettingsController controller,
    required super.child,
  }) : super(notifier: controller);

  static SettingsController of(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<SettingsScope>();
    assert(scope != null, 'SettingsScope is missing above this context');
    return scope!.notifier!;
  }
}
