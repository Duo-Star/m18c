import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class ExportSettingsPage extends StatelessWidget {
  const ExportSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Export', '导出'),
      controller: controller,
      builder: (context) {
        final draft = controller.draft;
        return [
          SettingsSection(
            title: strings.t('Existing files', '已有文件'),
            icon: Icons.archive_outlined,
            children: [
              SettingsLabel(strings.t('When a file already exists', '文件已存在时')),
              DropdownButtonFormField<String>(
                initialValue: draft.export_.skipMode,
                decoration: const InputDecoration(border: OutlineInputBorder()),
                items: [
                  DropdownMenuItem(
                    value: 'ask',
                    child: Text(strings.t('Ask each time', '每次询问')),
                  ),
                  DropdownMenuItem(
                    value: 'skip',
                    child: Text(strings.t('Skip existing', '跳过已有')),
                  ),
                  DropdownMenuItem(
                    value: 'overwrite',
                    child: Text(strings.t('Overwrite', '覆盖')),
                  ),
                ],
                onChanged: (value) => controller.update(
                  draft.copyWith(
                    exportSettings: draft.export_.copyWith(
                      skipMode: value ?? 'ask',
                    ),
                  ),
                  immediate: true,
                ),
              ),
            ],
          ),
        ];
      },
    );
  }
}
