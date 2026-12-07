import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/settings/about_page.dart';
import 'package:m18c/pages/settings/appearance_page.dart';
import 'package:m18c/pages/settings/cache_page.dart';
import 'package:m18c/pages/settings/display_page.dart';
import 'package:m18c/pages/settings/download_page.dart';
import 'package:m18c/pages/settings/export_page.dart';
import 'package:m18c/pages/settings/network_page.dart';
import 'package:m18c/pages/settings/reader_page.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  late final SettingsDraftController _settings;

  @override
  void initState() {
    super.initState();
    _settings = SettingsDraftController(base: widget.controller);
  }

  @override
  void dispose() {
    _settings.dispose();
    super.dispose();
  }

  void _open(Widget page) {
    Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => page));
  }

  String _themeLabel(AppStrings strings, String value) => switch (value) {
    'light' => strings.t('Light', '日间'),
    'dark' => strings.t('Dark', '夜间'),
    _ => strings.t('System', '跟随系统'),
  };

  String _readerLabel(AppStrings strings, String value) => switch (value) {
    'paged' => strings.t('Paged', '翻页'),
    'vertical' => strings.t('Scroll', '纵向'),
    _ => strings.t('Auto', '自动'),
  };

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    return AnimatedBuilder(
      animation: _settings,
      builder: (context, _) {
        final draft = _settings.draft;
        return ListView(
          padding: const EdgeInsets.all(16),
          children: [
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        strings.t('Settings', '设置'),
                        style: theme.textTheme.headlineSmall,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        strings.t(
                          'Appearance, layout, network, downloads and reading.',
                          '外观、布局、网络、下载与阅读。',
                        ),
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                SettingsSaveIndicator(controller: _settings),
              ],
            ),
            if (_settings.error != null) ...[
              const SizedBox(height: 12),
              Card(
                color: theme.colorScheme.errorContainer,
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: SelectableText(_settings.error!),
                ),
              ),
            ],
            const SizedBox(height: 16),
            _SettingsEntry(
              icon: Icons.palette_outlined,
              title: strings.t('Appearance', '外观'),
              subtitle: strings.t(
                '${_themeLabel(strings, draft.ui.themeMode)} · ${draft.ui.colorMode == 'dynamic' ? strings.t('Dynamic color', '动态取色') : strings.t('Preset color', '预设颜色')}',
                '${_themeLabel(strings, draft.ui.themeMode)} · ${draft.ui.colorMode == 'dynamic' ? '动态取色' : '预设颜色'}',
              ),
              onTap: () => _open(AppearanceSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.grid_view_outlined,
              title: strings.t('Display', '显示'),
              subtitle: strings.t(
                'Per-page column count for comic lists.',
                '漫画列表的每页列数。',
              ),
              onTap: () => _open(DisplaySettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.lan_outlined,
              title: strings.t('Network', '网络'),
              subtitle: strings.t(
                '${draft.network.proxyMode} · ${draft.network.timeoutSecs}s',
                '${draft.network.proxyMode} · ${draft.network.timeoutSecs}s',
              ),
              onTap: () => _open(NetworkSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.download_outlined,
              title: strings.t('Downloads', '下载'),
              subtitle: strings.t(
                '${draft.download.activeChapters} chapters · ${draft.download.pageWorkers} workers',
                '${draft.download.activeChapters} 章节 · ${draft.download.pageWorkers} 并发',
              ),
              onTap: () => _open(DownloadSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.auto_stories_outlined,
              title: strings.t('Reader', '阅读器'),
              subtitle: _readerLabel(strings, draft.reader.mode),
              onTap: () => _open(ReaderSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.archive_outlined,
              title: strings.t('Export', '导出'),
              subtitle: strings.t(
                'Existing files: ${draft.export_.skipMode}',
                '已有文件：${draft.export_.skipMode}',
              ),
              onTap: () => _open(ExportSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.storage_outlined,
              title: strings.t('Cache', '缓存'),
              subtitle: strings.t('Page cache size and cleanup.', '页面缓存占用与清理。'),
              onTap: () => _open(CacheSettingsPage(controller: _settings)),
            ),
            _SettingsEntry(
              icon: Icons.info_outline,
              title: strings.t('About', '关于'),
              subtitle: strings.t(
                'Version, repository and license.',
                '版本、仓库与许可。',
              ),
              onTap: () => _open(AboutSettingsPage(controller: _settings)),
            ),
            const SizedBox(height: 32),
          ],
        );
      },
    );
  }
}

class _SettingsEntry extends StatelessWidget {
  const _SettingsEntry({
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      margin: const EdgeInsets.only(bottom: 10),
      clipBehavior: Clip.antiAlias,
      child: ListTile(
        leading: Container(
          width: 42,
          height: 42,
          decoration: BoxDecoration(
            color: scheme.secondaryContainer,
            borderRadius: BorderRadius.circular(12),
          ),
          child: Icon(icon, color: scheme.onSecondaryContainer, size: 21),
        ),
        title: Text(title),
        subtitle: Text(subtitle, maxLines: 2, overflow: TextOverflow.ellipsis),
        trailing: const Icon(Icons.chevron_right),
        onTap: onTap,
      ),
    );
  }
}
