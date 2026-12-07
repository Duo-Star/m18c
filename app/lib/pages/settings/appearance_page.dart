import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class AppearanceSettingsPage extends StatelessWidget {
  const AppearanceSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  static const _presets = <Color>[
    Color(0xFF6750A4),
    Color(0xFF00639B),
    Color(0xFF006A60),
    Color(0xFF5B6236),
    Color(0xFF8B5000),
    Color(0xFF8E4585),
  ];

  void _update(UiSettingsDto ui) {
    controller.update(controller.draft.copyWith(ui: ui), immediate: true);
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Appearance', '外观'),
      controller: controller,
      builder: (context) => [
        SettingsSection(
          title: strings.t('Theme', '主题'),
          icon: Icons.palette_outlined,
          children: [
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'system',
                  label: Text(strings.t('System', '跟随')),
                  icon: const Icon(Icons.brightness_auto),
                ),
                ButtonSegment(
                  value: 'light',
                  label: Text(strings.t('Light', '日间')),
                  icon: const Icon(Icons.light_mode_outlined),
                ),
                ButtonSegment(
                  value: 'dark',
                  label: Text(strings.t('Dark', '夜间')),
                  icon: const Icon(Icons.dark_mode_outlined),
                ),
              ],
              selected: {controller.draft.ui.themeMode},
              onSelectionChanged: (selected) => _update(
                controller.draft.ui.copyWith(themeMode: selected.first),
              ),
            ),
            const SizedBox(height: 18),
            SettingsLabel(strings.t('Color', '颜色')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'preset',
                  label: Text(strings.t('Presets', '预设')),
                  icon: const Icon(Icons.circle_outlined),
                ),
                ButtonSegment(
                  value: 'dynamic',
                  label: Text(strings.t('Dynamic', '动态取色')),
                  icon: const Icon(Icons.auto_awesome),
                ),
              ],
              selected: {controller.draft.ui.colorMode},
              onSelectionChanged: (selected) => _update(
                controller.draft.ui.copyWith(colorMode: selected.first),
              ),
            ),
            if (controller.draft.ui.colorMode == 'preset') ...[
              const SizedBox(height: 14),
              Wrap(
                spacing: 12,
                runSpacing: 10,
                children: [
                  for (final color in _presets)
                    SettingsColorDot(
                      color: color,
                      selected:
                          colorToHex(color) == controller.draft.ui.seedColor,
                      onTap: () => _update(
                        controller.draft.ui.copyWith(
                          seedColor: colorToHex(color),
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ],
        ),
        SettingsSection(
          title: strings.t('Language', '语言'),
          icon: Icons.translate,
          children: [
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'system',
                  label: Text(strings.t('System', '跟随')),
                ),
                const ButtonSegment(value: 'zh', label: Text('中文')),
                const ButtonSegment(value: 'en', label: Text('English')),
              ],
              selected: {controller.draft.ui.language},
              onSelectionChanged: (selected) => _update(
                controller.draft.ui.copyWith(language: selected.first),
              ),
            ),
          ],
        ),
      ],
    );
  }
}
