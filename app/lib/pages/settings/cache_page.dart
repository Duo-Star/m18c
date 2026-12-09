import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class CacheSettingsPage extends StatefulWidget {
  const CacheSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  State<CacheSettingsPage> createState() => _CacheSettingsPageState();
}

class _CacheSettingsPageState extends State<CacheSettingsPage> {
  static const _limits = <int>[0, 128, 256, 512, 1024, 2048];
  CacheStatsDto? _stats;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final stats = await getCacheStats();
      if (!mounted) return;
      setState(() => _stats = stats);
    } catch (_) {
      // Cache stats are informational.
    }
  }

  Future<void> _clear() async {
    final strings = AppStrings.of(context);
    try {
      final freed = await clearPageCache();
      await _load();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Cache cleared (${_formatBytes(freed)} freed).',
              '缓存已清理（释放 ${_formatBytes(freed)}）。',
            ),
          ),
        ),
      );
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
    return SettingsSubpage(
      title: strings.t('Cache', '缓存'),
      controller: widget.controller,
      builder: (context) {
        final draft = widget.controller.draft;
        return [
          SettingsSection(
            title: strings.t('Page cache', '页面缓存'),
            icon: Icons.storage_outlined,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      _stats == null
                          ? strings.t('Calculating…', '计算中…')
                          : strings.t(
                              '${_stats!.files} files · ${_formatBytes(_stats!.bytes)}',
                              '${_stats!.files} 个文件 · ${_formatBytes(_stats!.bytes)}',
                            ),
                      style: theme.textTheme.bodyMedium,
                    ),
                  ),
                  TextButton.icon(
                    onPressed: _clear,
                    icon: const Icon(Icons.delete_sweep_outlined),
                    label: Text(strings.t('Clear', '清理')),
                  ),
                ],
              ),
              const SizedBox(height: 8),
              DropdownButtonFormField<int>(
                initialValue: _limits.contains(draft.cache.pageCacheMaxMb)
                    ? draft.cache.pageCacheMaxMb
                    : 0,
                decoration: InputDecoration(
                  labelText: strings.t('Page cache limit', '页面缓存上限'),
                  border: const OutlineInputBorder(),
                ),
                items: [
                  for (final limit in _limits)
                    DropdownMenuItem(
                      value: limit,
                      child: Text(
                        limit == 0
                            ? strings.t('Unlimited', '不限制')
                            : '$limit MB',
                      ),
                    ),
                ],
                onChanged: (value) async {
                  widget.controller.update(
                    draft.copyWith(
                      cache: draft.cache.copyWith(pageCacheMaxMb: value ?? 0),
                    ),
                  );
                  await widget.controller.save();
                  await _load();
                },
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
