import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/settings/external_storage_page.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class DownloadSettingsPage extends StatefulWidget {
  const DownloadSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  State<DownloadSettingsPage> createState() => _DownloadSettingsPageState();
}

class _DownloadSettingsPageState extends State<DownloadSettingsPage> {
  late final TextEditingController _root = TextEditingController(
    text: widget.controller.draft.download.root,
  );
  String _resolvedRoot = '';

  @override
  void initState() {
    super.initState();
    _loadRoot();
  }

  @override
  void dispose() {
    _root.dispose();
    super.dispose();
  }

  Future<void> _loadRoot() async {
    try {
      final root = await getDownloadRoot();
      if (!mounted) return;
      setState(() => _resolvedRoot = root);
    } catch (_) {
      // Keep the raw setting visible.
    }
  }

  void _update(DownloadSettingsDto download, {bool immediate = false}) {
    widget.controller.update(
      widget.controller.draft.copyWith(download: download),
      immediate: immediate,
    );
  }

  Future<void> _openLocation() async {
    final changed = await Navigator.of(context).push<bool>(
      MaterialPageRoute(
        builder: (_) => ExternalStoragePage(controller: widget.controller),
      ),
    );
    if (!mounted || changed != true) return;
    await _loadRoot();
  }

  String _locationLabel(DownloadSettingsDto download, AppStrings strings) {
    final root = download.root.trim();
    if (root.isEmpty) return strings.t('App storage', '应用默认目录');
    if (root.endsWith('/Download/m18c')) return 'Download/m18c';
    return root;
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Downloads', '下载'),
      controller: widget.controller,
      builder: (context) {
        final draft = widget.controller.draft.download;
        return [
          SettingsSection(
            title: strings.t('Storage', '存储'),
            icon: Icons.folder_outlined,
            children: [
              if (Platform.isAndroid) ...[
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: const Icon(Icons.folder_outlined),
                  title: Text(strings.t('Download location', '下载位置')),
                  subtitle: Text(_locationLabel(draft, strings)),
                  trailing: TextButton(
                    onPressed: _openLocation,
                    child: Text(strings.t('Change', '更改')),
                  ),
                  onTap: _openLocation,
                ),
                Text(
                  strings.t(
                    'Android only supports app storage or Download/m18c.',
                    'Android 仅支持应用默认目录或 Download/m18c。',
                  ),
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: Theme.of(context).colorScheme.onSurfaceVariant,
                  ),
                ),
              ] else
                TextField(
                  controller: _root,
                  decoration: InputDecoration(
                    labelText: strings.t('Download location', '下载位置'),
                    hintText: _resolvedRoot.isEmpty
                        ? strings.t('Default app storage', '应用默认目录')
                        : _resolvedRoot,
                    helperText: strings.t(
                      'Leave empty for app data directory.',
                      '留空使用应用数据目录。',
                    ),
                    border: const OutlineInputBorder(),
                    suffixIcon: IconButton(
                      tooltip: strings.t('Use default', '恢复默认'),
                      onPressed: () {
                        _root.clear();
                        _update(draft.copyWith(root: ''));
                      },
                      icon: const Icon(Icons.settings_backup_restore),
                    ),
                  ),
                  onChanged: (value) => _update(draft.copyWith(root: value)),
                ),
            ],
          ),
          SettingsSection(
            title: strings.t('Concurrency', '并发'),
            icon: Icons.speed_outlined,
            children: [
              SettingsLabel(
                '${strings.t('Active chapters', '活动章节')} · ${draft.activeChapters}',
              ),
              Slider(
                value: draft.activeChapters.toDouble(),
                min: 1,
                max: 4,
                divisions: 3,
                label: '${draft.activeChapters}',
                onChanged: (value) =>
                    _update(draft.copyWith(activeChapters: value.round())),
              ),
              SettingsLabel(
                '${strings.t('Page workers', '每章并发')} · ${draft.pageWorkers}',
              ),
              Slider(
                value: draft.pageWorkers.toDouble(),
                min: 1,
                max: 8,
                divisions: 7,
                label: '${draft.pageWorkers}',
                onChanged: (value) =>
                    _update(draft.copyWith(pageWorkers: value.round())),
              ),
            ],
          ),
          SettingsSection(
            title: strings.t('Retry and pacing', '重试与限速'),
            icon: Icons.repeat,
            children: [
              SettingsLabel(
                '${strings.t('Retry attempts', '重试次数')} · ${draft.retryAttempts}',
              ),
              Slider(
                value: draft.retryAttempts.toDouble(),
                min: 0,
                max: 5,
                divisions: 5,
                label: '${draft.retryAttempts}',
                onChanged: (value) =>
                    _update(draft.copyWith(retryAttempts: value.round())),
              ),
              SettingsLabel(
                '${strings.t('Retry delay', '重试间隔')} · ${draft.retryBaseMs}ms',
              ),
              Slider(
                value: draft.retryBaseMs.toDouble(),
                min: 100,
                max: 5000,
                divisions: 49,
                label: '${draft.retryBaseMs}ms',
                onChanged: (value) => _update(
                  draft.copyWith(retryBaseMs: (value / 100).round() * 100),
                ),
              ),
              SettingsLabel(
                '${strings.t('Page interval', '页面间隔')} · ${draft.pageIntervalMs}ms',
              ),
              Slider(
                value: draft.pageIntervalMs.toDouble(),
                min: 0,
                max: 2000,
                divisions: 40,
                label: '${draft.pageIntervalMs}ms',
                onChanged: (value) => _update(
                  draft.copyWith(pageIntervalMs: (value / 50).round() * 50),
                ),
              ),
            ],
          ),
          SettingsSection(
            title: strings.t('Behaviour', '行为'),
            icon: Icons.settings_suggest_outlined,
            children: [
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Resume on startup', '启动时自动恢复')),
                subtitle: Text(
                  strings.t(
                    'Continue queued downloads when the app starts.',
                    '应用启动后继续下载队列中的章节。',
                  ),
                ),
                value: draft.autoResume,
                onChanged: (value) =>
                    _update(draft.copyWith(autoResume: value), immediate: true),
              ),
              if (Platform.isAndroid)
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(strings.t('Background downloads', '后台下载')),
                  subtitle: Text(
                    strings.t(
                      'Keep downloading with a foreground notification.',
                      '应用进入后台后通过前台服务继续下载并显示通知。',
                    ),
                  ),
                  value: draft.backgroundService,
                  onChanged: (value) => _update(
                    draft.copyWith(backgroundService: value),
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
