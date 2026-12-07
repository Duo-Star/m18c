import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class AboutSettingsPage extends StatelessWidget {
  const AboutSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('About', '关于'),
      controller: controller,
      builder: (context) => [
        SettingsSection(
          title: 'm18c',
          icon: Icons.info_outline,
          children: [
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Core version', '核心版本')),
              subtitle: FutureBuilder<String>(
                future: coreVersion(),
                builder: (context, snapshot) =>
                    Text(snapshot.data ?? strings.t('Loading…', '加载中…')),
              ),
            ),
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('GitHub'),
              subtitle: const Text('github.com/Duo-Star/m18c'),
            ),
            Text(
              strings.t(
                'Flutter M3 client with a Rust core for Android and Linux.',
                'Flutter M3 界面与 Rust 核心，适用于 Android 和 Linux。',
              ),
              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                color: Theme.of(context).colorScheme.onSurfaceVariant,
              ),
            ),
          ],
        ),
      ],
    );
  }
}
