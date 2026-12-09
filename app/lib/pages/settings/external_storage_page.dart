import 'package:material_ui/material_ui.dart';
import 'package:m18c/download/download_monitor.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/platform/external_storage.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class ExternalStoragePage extends StatefulWidget {
  const ExternalStoragePage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  State<ExternalStoragePage> createState() => _ExternalStoragePageState();
}

class _ExternalStoragePageState extends State<ExternalStoragePage>
    with WidgetsBindingObserver {
  ExternalStorageStatus? _status;
  bool _loading = true;
  bool _busy = false;
  bool _openedSettings = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _refresh();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _refresh();
    }
  }

  Future<void> _refresh() async {
    try {
      final status = await getExternalStorageStatus();
      if (!mounted) return;
      setState(() {
        _status = status;
        _error = null;
        _loading = false;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _error = error.toString();
        _loading = false;
      });
    }
  }

  Future<void> _requestAccess() async {
    setState(() => _busy = true);
    try {
      final granted = await requestExternalStorageAccess();
      if (!mounted) return;
      if (!granted && (_status?.requiresAllFiles ?? false)) {
        setState(() => _openedSettings = true);
      } else if (!granted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              AppStrings.of(context)
                  .t('Storage permission was not granted.', '未获得存储权限。'),
            ),
          ),
        );
      }
      await _refresh();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _enable() async {
    if (DownloadMonitor.instance.unfinishedCount > 0) {
      await showDialog<void>(
        context: context,
        builder: (dialogContext) => AlertDialog(
          title: Text(
            AppStrings.of(context).t('Downloads are still active', '还有未完成的下载'),
          ),
          content: Text(
            AppStrings.of(context).t(
              'Finish or remove the current queue before changing the download directory.',
              '切换下载目录前，请先完成或清理当前下载队列。',
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: Text(AppStrings.of(context).t('OK', '知道了')),
            ),
          ],
        ),
      );
      return;
    }

    setState(() => _busy = true);
    try {
      final path = await prepareExternalStorage();
      if (!mounted) return;
      final draft = widget.controller.draft;
      widget.controller.update(
        draft.copyWith(download: draft.download.copyWith(root: path)),
        immediate: true,
      );
      RefreshFlags.instance.markLibraryDirty();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(
              context,
            ).t('Downloads will use Download/m18c.', '下载目录已切换为 Download/m18c。'),
          ),
        ),
      );
      Navigator.of(context).pop(true);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _useDefault() {
    final draft = widget.controller.draft;
    widget.controller.update(
      draft.copyWith(download: draft.download.copyWith(root: '')),
      immediate: true,
    );
    RefreshFlags.instance.markLibraryDirty();
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          AppStrings.of(context)
              .t('Downloads will use app storage.', '下载目录已恢复为应用默认目录。'),
        ),
      ),
    );
    Navigator.of(context).pop(true);
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    final status = _status;
    final external =
        status != null &&
        widget.controller.draft.download.root.trim() == status.path;
    final path = status?.path ?? '/storage/emulated/0/Download/m18c';

    return SettingsSubpage(
      title: strings.t('Download location', '下载目录'),
      controller: widget.controller,
      builder: (context) => [
        Text(
          strings.t(
            'Keep comics in the public Download folder so they remain visible in a file manager and survive an app uninstall.',
            '把漫画保存到公共下载目录，方便在文件管理器中找到，卸载应用后文件也不会一起消失。',
          ),
          style: Theme.of(context).textTheme.bodyMedium
              ?.copyWith(color: scheme.onSurfaceVariant),
        ),
        const SizedBox(height: 14),
        SettingsSection(
          title: strings.t('Directory', '目录'),
          icon: Icons.folder_outlined,
          children: [
            SelectableText(path, style: Theme.of(context).textTheme.bodyMedium),
            const SizedBox(height: 8),
            Text(
              strings.t(
                'Only this directory is used. Subdirectories are not supported.',
                '只使用这一层目录，不支持子目录。',
              ),
              style: Theme.of(context).textTheme.bodySmall
                  ?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ],
        ),
        SettingsSection(
          title: strings.t('Permission', '权限'),
          icon: Icons.shield_outlined,
          children: [
            Text(
              (status?.requiresAllFiles ?? true)
                  ? strings.t(
                      'Android does not allow apps to write directly to the public Download folder. Enable All files access for m18c. The system labels the permission as all files, but the app only uses Download/m18c.',
                      'Android 不允许应用直接写入公共 Download 目录。请为 m18c 开启“所有文件访问”。系统会显示为所有文件权限，但应用只会使用 Download/m18c。',
                    )
                  : strings.t(
                      'Allow storage access so m18c can write to Download/m18c.',
                      '请授予存储权限，让 m18c 可以写入 Download/m18c。',
                    ),
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          ],
        ),
        Card(
          color: scheme.surfaceContainerHighest,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Icon(
                      status?.granted ?? false
                          ? Icons.check_circle_outline
                          : Icons.info_outline,
                      color: status?.granted ?? false
                          ? scheme.primary
                          : scheme.onSurfaceVariant,
                    ),
                    const SizedBox(width: 8),
                    Text(
                      status?.granted ?? false
                          ? strings.t('Permission granted', '已授权')
                          : strings.t('Permission not granted', '尚未授权'),
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                  ],
                ),
                if (_openedSettings && !(status?.granted ?? false)) ...[
                  const SizedBox(height: 8),
                  Text(
                    strings.t(
                      'Settings was opened. Turn on All files access for m18c, then return here.',
                      '已打开系统设置。请开启 m18c 的“所有文件访问”，然后返回这里。',
                    ),
                    style: Theme.of(context).textTheme.bodySmall
                        ?.copyWith(color: scheme.onSurfaceVariant),
                  ),
                ],
                if (_error != null) ...[
                  const SizedBox(height: 8),
                  SelectableText(
                    _error!,
                    style: TextStyle(color: scheme.error),
                  ),
                ],
              ],
            ),
          ),
        ),
        const SizedBox(height: 8),
        if (_loading)
          const Center(
            child: Padding(
              padding: EdgeInsets.all(16),
              child: CircularProgressIndicator(),
            ),
          )
        else if (status == null || !status.supported)
          Text(
            strings.t(
              'This system does not support the public Download folder.',
              '当前系统不支持公共下载目录。',
            ),
            style: TextStyle(color: scheme.error),
          )
        else if (!status.granted)
          FilledButton.icon(
            onPressed: _busy ? null : _requestAccess,
            icon: const Icon(Icons.settings_outlined),
            label: Text(strings.t('Open system settings', '前往系统设置授权')),
          )
        else if (!external)
          FilledButton.icon(
            onPressed: _busy ? null : _enable,
            icon: const Icon(Icons.folder_open_outlined),
            label: Text(strings.t('Use Download/m18c', '启用 Download/m18c')),
          ),
        if (external) ...[
          const SizedBox(height: 12),
          OutlinedButton.icon(
            onPressed: _busy ? null : _useDefault,
            icon: const Icon(Icons.settings_backup_restore),
            label: Text(strings.t('Use app storage', '恢复应用默认目录')),
          ),
        ],
        const SizedBox(height: 14),
        Text(
          strings.t(
            'Changing the directory does not move existing downloads. Switch back to app storage to see the old files.',
            '切换目录不会移动已有下载。切回应用默认目录后，仍可看到原来的文件。',
          ),
          style: Theme.of(context).textTheme.bodySmall
              ?.copyWith(color: scheme.onSurfaceVariant),
        ),
      ],
    );
  }
}
