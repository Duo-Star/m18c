import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';
import 'package:share_plus/share_plus.dart';

class ExportSettingsPage extends StatefulWidget {
  const ExportSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  State<ExportSettingsPage> createState() => _ExportSettingsPageState();
}

class _ExportSettingsPageState extends State<ExportSettingsPage> {
  ExportListDto? _exports;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _loadExports();
  }

  Future<void> _loadExports() async {
    setState(() => _loading = true);
    try {
      final exports = await listExports();
      if (!mounted) return;
      setState(() {
        _exports = exports;
        _loading = false;
      });
    } catch (_) {
      if (!mounted) return;
      setState(() => _loading = false);
    }
  }

  Future<void> _share(ExportFileDto file) async {
    if (Platform.isAndroid) {
      await SharePlus.instance.share(ShareParams(files: [XFile(file.path)]));
      return;
    }
    try {
      await openPath(path: file.path);
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return SettingsSubpage(
      title: strings.t('Export', '导出'),
      controller: widget.controller,
      builder: (context) {
        final draft = widget.controller.draft;
        final exports = _exports;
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
                onChanged: (value) => widget.controller.update(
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
          SettingsSection(
            title: strings.t('Export files', '导出文件'),
            icon: Icons.folder_open_outlined,
            children: [
              Row(
                children: [
                  Expanded(
                    child: SelectableText(
                      exports?.root ?? '',
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ),
                  IconButton(
                    tooltip: strings.t('Refresh', '刷新'),
                    onPressed: _loading ? null : _loadExports,
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              if (_loading)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 20),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (exports == null || exports.files.isEmpty)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 12),
                  child: Text(
                    strings.t('No exported files yet.', '还没有导出文件。'),
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                )
              else
                for (final file in exports.files)
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: Icon(
                      file.format == 'pdf'
                          ? Icons.picture_as_pdf_outlined
                          : Icons.archive_outlined,
                    ),
                    title: Text(
                      file.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    subtitle: Text(
                      '${file.relativePath}\n'
                      '${_formatBytes(file.bytes)} · ${_formatTime(file.updatedAt)}',
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                    isThreeLine: true,
                    trailing: IconButton(
                      tooltip: strings.t('Share', '分享'),
                      onPressed: () => _share(file),
                      icon: const Icon(Icons.share_outlined),
                    ),
                    onTap: () => _share(file),
                  ),
            ],
          ),
        ];
      },
    );
  }
}

String _formatBytes(BigInt bytes) {
  final value = bytes.toDouble();
  if (value < 1024) return '${bytes.toInt()} B';
  if (value < 1024 * 1024) return '${(value / 1024).toStringAsFixed(1)} KB';
  if (value < 1024 * 1024 * 1024) {
    return '${(value / 1024 / 1024).toStringAsFixed(1)} MB';
  }
  return '${(value / 1024 / 1024 / 1024).toStringAsFixed(2)} GB';
}

String _formatTime(BigInt seconds) {
  if (seconds == BigInt.zero) return '-';
  final date = DateTime.fromMillisecondsSinceEpoch(seconds.toInt() * 1000)
      .toLocal();
  String two(int value) => value.toString().padLeft(2, '0');
  return '${date.year}-${two(date.month)}-${two(date.day)} '
      '${two(date.hour)}:${two(date.minute)}';
}
