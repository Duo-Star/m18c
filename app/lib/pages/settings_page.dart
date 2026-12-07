import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/src/rust/api.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  static const _presets = <Color>[
    Color(0xFF6750A4),
    Color(0xFF00639B),
    Color(0xFF006A60),
    Color(0xFF5B6236),
    Color(0xFF8B5000),
    Color(0xFF8E4585),
  ];
  static const _cacheLimits = <int>[0, 128, 256, 512, 1024, 2048];

  late SettingsDto _draft;
  late final TextEditingController _proxyController;
  late final TextEditingController _mirrorsController;
  late final TextEditingController _rootController;
  Timer? _saveTimer;
  CacheStatsDto? _cacheStats;
  String _resolvedRoot = '';
  String? _error;
  bool _saving = false;
  bool _dirty = false;

  @override
  void initState() {
    super.initState();
    _draft = widget.controller.settings;
    widget.controller.addListener(_syncFromController);
    _proxyController = TextEditingController(text: _draft.network.proxyUrl);
    _mirrorsController = TextEditingController(
      text: _draft.network.mirrors.join(', '),
    );
    _rootController = TextEditingController(text: _draft.download.root);
    _loadCache();
    _loadRoot();
  }

  @override
  void dispose() {
    widget.controller.removeListener(_syncFromController);
    _saveTimer?.cancel();
    _proxyController.dispose();
    _mirrorsController.dispose();
    _rootController.dispose();
    super.dispose();
  }

  void _syncFromController() {
    if (!mounted) return;
    final next = widget.controller.settings;
    if (next == _draft) return;
    setState(() => _draft = next);
  }

  Future<void> _loadCache() async {
    try {
      final stats = await getCacheStats();
      if (!mounted) return;
      setState(() => _cacheStats = stats);
    } catch (_) {
      // Cache stats are informational; keep the page usable.
    }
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

  void _update(SettingsDto next, {bool immediate = false}) {
    setState(() => _draft = next);
    widget.controller.applyLocal(next);
    _saveTimer?.cancel();
    if (immediate) {
      _save();
    } else {
      _saveTimer = Timer(const Duration(milliseconds: 600), _save);
    }
  }

  Future<void> _save() async {
    if (_saving) {
      _dirty = true;
      return;
    }
    _saving = true;
    do {
      _dirty = false;
      final snapshot = _draft;
      try {
        await saveSettings(settings: snapshot);
        if (mounted) setState(() => _error = null);
        await _loadRoot();
      } catch (error) {
        if (!mounted) return;
        setState(() => _error = error.toString());
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              AppStrings.of(context).t(
                'Could not save settings: $error',
                '保存设置失败：$error',
              ),
            ),
          ),
        );
      }
    } while (_dirty && mounted);
    _saving = false;
    if (mounted) setState(() {});
  }

  Future<void> _clearCache() async {
    try {
      final freed = await clearPageCache();
      await _loadCache();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(context).t(
              'Cache cleared (${_formatBytes(freed)} freed).',
              '缓存已清理（释放 ${_formatBytes(freed)}）。',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('$error')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);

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
                      'Appearance, network, downloads and cache.',
                      '外观、网络、下载与缓存。',
                    ),
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            if (_saving)
              const SizedBox(
                width: 18,
                height: 18,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
            IconButton(
              tooltip: strings.t('Refresh', '刷新'),
              onPressed: () {
                _loadCache();
                _loadRoot();
              },
              icon: const Icon(Icons.refresh),
            ),
          ],
        ),
        if (_error != null) ...[
          const SizedBox(height: 12),
          Card(
            color: theme.colorScheme.errorContainer,
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: SelectableText(_error!),
            ),
          ),
        ],
        const SizedBox(height: 16),
        _Section(
          title: strings.t('Appearance', '外观'),
          icon: Icons.palette_outlined,
          children: [
            _label(strings.t('Theme', '主题')),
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
              selected: {_draft.ui.themeMode},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  ui: _draft.ui.copyWith(themeMode: selected.first),
                ),
                immediate: true,
              ),
            ),
            const SizedBox(height: 18),
            _label(strings.t('Color', '颜色')),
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
              selected: {_draft.ui.colorMode},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  ui: _draft.ui.copyWith(colorMode: selected.first),
                ),
                immediate: true,
              ),
            ),
            if (_draft.ui.colorMode == 'preset') ...[
              const SizedBox(height: 14),
              Wrap(
                spacing: 12,
                runSpacing: 10,
                children: [
                  for (final color in _presets)
                    _ColorDot(
                      color: color,
                      selected:
                          colorToHex(color) == _draft.ui.seedColor,
                      onTap: () => _update(
                        _draft.copyWith(
                          ui: _draft.ui.copyWith(
                            seedColor: colorToHex(color),
                          ),
                        ),
                        immediate: true,
                      ),
                    ),
                ],
              ),
            ],
            const SizedBox(height: 18),
            _label(strings.t('Language', '语言')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'system',
                  label: Text(strings.t('System', '跟随')),
                ),
                ButtonSegment(value: 'zh', label: const Text('中文')),
                ButtonSegment(value: 'en', label: const Text('English')),
              ],
              selected: {_draft.ui.language},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  ui: _draft.ui.copyWith(language: selected.first),
                ),
                immediate: true,
              ),
            ),
          ],
        ),
        _Section(
          title: strings.t('Network', '网络'),
          icon: Icons.lan_outlined,
          children: [
            _label(strings.t('Proxy', '代理')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'system',
                  label: Text(strings.t('System', '系统')),
                ),
                ButtonSegment(
                  value: 'direct',
                  label: Text(strings.t('Direct', '直连')),
                ),
                ButtonSegment(
                  value: 'custom',
                  label: Text(strings.t('Custom', '自定义')),
                ),
              ],
              selected: {_draft.network.proxyMode},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  network: _draft.network.copyWith(
                    proxyMode: selected.first,
                  ),
                ),
              ),
            ),
            if (_draft.network.proxyMode == 'custom') ...[
              const SizedBox(height: 12),
              TextField(
                controller: _proxyController,
                decoration: InputDecoration(
                  labelText: strings.t('Proxy URL', '代理地址'),
                  hintText: 'http://127.0.0.1:7890',
                  border: const OutlineInputBorder(),
                ),
                onChanged: (value) => _update(
                  _draft.copyWith(
                    network: _draft.network.copyWith(proxyUrl: value),
                  ),
                ),
              ),
            ],
            const SizedBox(height: 18),
            _label(strings.t('Mirrors', '线路')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'auto',
                  label: Text(strings.t('Automatic', '自动')),
                ),
                ButtonSegment(
                  value: 'custom',
                  label: Text(strings.t('Custom', '自定义')),
                ),
              ],
              selected: {_draft.network.mirrorMode},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  network: _draft.network.copyWith(
                    mirrorMode: selected.first,
                  ),
                ),
              ),
            ),
            if (_draft.network.mirrorMode == 'custom') ...[
              const SizedBox(height: 12),
              TextField(
                controller: _mirrorsController,
                minLines: 2,
                maxLines: 4,
                decoration: InputDecoration(
                  labelText: strings.t('Mirror hosts', '线路域名'),
                  hintText: 'www.example.com, www.example.net',
                  border: const OutlineInputBorder(),
                ),
                onChanged: (value) => _update(
                  _draft.copyWith(
                    network: _draft.network.copyWith(
                      mirrors: value
                          .split(RegExp(r'[\s,]+'))
                          .where((item) => item.trim().isNotEmpty)
                          .toList(),
                    ),
                  ),
                ),
              ),
            ],
            const SizedBox(height: 18),
            _label(
              '${strings.t('Timeout', '超时')} · ${_draft.network.timeoutSecs}s',
            ),
            Slider(
              value: _draft.network.timeoutSecs.toDouble(),
              min: 5,
              max: 60,
              divisions: 11,
              label: '${_draft.network.timeoutSecs}s',
              onChanged: (value) => _update(
                _draft.copyWith(
                  network: _draft.network.copyWith(
                    timeoutSecs: value.round(),
                  ),
                ),
              ),
            ),
          ],
        ),
        _Section(
          title: strings.t('Downloads', '下载'),
          icon: Icons.download_outlined,
          children: [
            _label(strings.t('Download location', '下载位置')),
            TextField(
              controller: _rootController,
              enabled: !Platform.isAndroid,
              decoration: InputDecoration(
                hintText: _resolvedRoot.isEmpty
                    ? strings.t('Default app storage', '应用默认目录')
                    : _resolvedRoot,
                helperText: Platform.isAndroid
                    ? strings.t(
                        'Android uses the app storage directory.',
                        'Android 使用应用存储目录。',
                      )
                    : strings.t(
                        'Leave empty to use the app data directory.',
                        '留空则使用应用数据目录。',
                      ),
                border: const OutlineInputBorder(),
                suffixIcon: IconButton(
                  tooltip: strings.t('Use default', '恢复默认'),
                  onPressed: Platform.isAndroid
                      ? null
                      : () {
                          _rootController.clear();
                          _update(
                            _draft.copyWith(
                              download: _draft.download.copyWith(root: ''),
                            ),
                          );
                        },
                  icon: const Icon(Icons.settings_backup_restore),
                ),
              ),
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(root: value),
                ),
              ),
            ),
            const SizedBox(height: 18),
            _label(
              '${strings.t('Active chapters', '活动章节')} · ${_draft.download.activeChapters}',
            ),
            Slider(
              value: _draft.download.activeChapters.toDouble(),
              min: 1,
              max: 4,
              divisions: 3,
              label: '${_draft.download.activeChapters}',
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(
                    activeChapters: value.round(),
                  ),
                ),
              ),
            ),
            _label(
              '${strings.t('Page workers', '每章并发')} · ${_draft.download.pageWorkers}',
            ),
            Slider(
              value: _draft.download.pageWorkers.toDouble(),
              min: 1,
              max: 8,
              divisions: 7,
              label: '${_draft.download.pageWorkers}',
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(
                    pageWorkers: value.round(),
                  ),
                ),
              ),
            ),
            _label(
              '${strings.t('Retry attempts', '重试次数')} · ${_draft.download.retryAttempts}',
            ),
            Slider(
              value: _draft.download.retryAttempts.toDouble(),
              min: 0,
              max: 5,
              divisions: 5,
              label: '${_draft.download.retryAttempts}',
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(
                    retryAttempts: value.round(),
                  ),
                ),
              ),
            ),
            _label(
              '${strings.t('Retry delay', '重试间隔')} · ${_draft.download.retryBaseMs}ms',
            ),
            Slider(
              value: _draft.download.retryBaseMs.toDouble(),
              min: 100,
              max: 5000,
              divisions: 49,
              label: '${_draft.download.retryBaseMs}ms',
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(
                    retryBaseMs: (value / 100).round() * 100,
                  ),
                ),
              ),
            ),
            _label(
              '${strings.t('Page interval', '页面间隔')} · ${_draft.download.pageIntervalMs}ms',
            ),
            Slider(
              value: _draft.download.pageIntervalMs.toDouble(),
              min: 0,
              max: 2000,
              divisions: 40,
              label: '${_draft.download.pageIntervalMs}ms',
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(
                    pageIntervalMs: (value / 50).round() * 50,
                  ),
                ),
              ),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Resume on startup', '启动时自动恢复')),
              subtitle: Text(
                strings.t(
                  'Continue queued chapter downloads when the app starts.',
                  '应用启动后继续下载队列中的章节。',
                ),
              ),
              value: _draft.download.autoResume,
              onChanged: (value) => _update(
                _draft.copyWith(
                  download: _draft.download.copyWith(autoResume: value),
                ),
                immediate: true,
              ),
            ),
            if (Platform.isAndroid)
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Background downloads', '后台下载')),
                subtitle: Text(
                  strings.t(
                    'Keep downloading with a foreground notification when the app is in the background.',
                    '应用进入后台后通过前台服务继续下载并显示通知。',
                  ),
                ),
                value: _draft.download.backgroundService,
                onChanged: (value) => _update(
                  _draft.copyWith(
                    download: _draft.download.copyWith(
                      backgroundService: value,
                    ),
                  ),
                  immediate: true,
                ),
              ),
          ],
        ),
        _Section(
          title: strings.t('Reader', '阅读器'),
          icon: Icons.auto_stories_outlined,
          children: [
            _label(strings.t('Layout', '布局')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'auto',
                  label: Text(strings.t('Auto', '自动')),
                ),
                ButtonSegment(
                  value: 'paged',
                  label: Text(strings.t('Paged', '翻页')),
                ),
                ButtonSegment(
                  value: 'vertical',
                  label: Text(strings.t('Scroll', '纵向')),
                ),
              ],
              selected: {_draft.reader.mode},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(mode: selected.first),
                ),
                immediate: true,
              ),
            ),
            const SizedBox(height: 18),
            _label(strings.t('Background', '背景')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'black',
                  label: Text(strings.t('Black', '黑色')),
                ),
                ButtonSegment(
                  value: 'dark',
                  label: Text(strings.t('Dark', '深灰')),
                ),
                ButtonSegment(
                  value: 'white',
                  label: Text(strings.t('White', '白色')),
                ),
              ],
              selected: {_draft.reader.background},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(background: selected.first),
                ),
                immediate: true,
              ),
            ),
            const SizedBox(height: 18),
            _label(strings.t('Reading direction', '阅读方向')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'ltr',
                  label: Text(strings.t('Left to right', '从左到右')),
                ),
                ButtonSegment(
                  value: 'rtl',
                  label: Text(strings.t('Right to left', '从右到左')),
                ),
              ],
              selected: {_draft.reader.direction},
              onSelectionChanged: (selected) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(direction: selected.first),
                ),
                immediate: true,
              ),
            ),
            const SizedBox(height: 8),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Tap zones', '点击区域')),
              subtitle: Text(
                strings.t(
                  'Tap the left or right edge to change pages.',
                  '点击左右边缘翻页，中间区域切换工具栏。',
                ),
              ),
              value: _draft.reader.tapZones,
              onChanged: (value) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(tapZones: value),
                ),
                immediate: true,
              ),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Double-tap zoom', '双击缩放')),
              subtitle: Text(
                strings.t(
                  'Zoom in on the tapped point.',
                  '在双击位置放大。',
                ),
              ),
              value: _draft.reader.doubleTapZoom,
              onChanged: (value) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(doubleTapZoom: value),
                ),
                immediate: true,
              ),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Keep screen on', '屏幕常亮')),
              subtitle: Text(
                strings.t(
                  'Prevent the screen from sleeping while reading.',
                  '阅读时保持屏幕常亮。',
                ),
              ),
              value: _draft.reader.keepScreenOn,
              onChanged: (value) => _update(
                _draft.copyWith(
                  reader: _draft.reader.copyWith(keepScreenOn: value),
                ),
                immediate: true,
              ),
            ),
          ],
        ),
        _Section(
          title: strings.t('Export', '导出'),
          icon: Icons.archive_outlined,
          children: [
            _label(strings.t('Existing files', '已有文件')),
            DropdownButtonFormField<String>(
              initialValue: _draft.export_.skipMode,
              decoration: const InputDecoration(
                border: OutlineInputBorder(),
              ),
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
              onChanged: (value) => _update(
                _draft.copyWith(
                  exportSettings: _draft.export_.copyWith(
                    skipMode: value ?? 'ask',
                  ),
                ),
                immediate: true,
              ),
            ),
          ],
        ),
        _Section(
          title: strings.t('Cache', '缓存'),
          icon: Icons.storage_outlined,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    _cacheStats == null
                        ? strings.t('Calculating…', '计算中…')
                        : strings.t(
                            '${_cacheStats!.files} files · ${_formatBytes(_cacheStats!.bytes)}',
                            '${_cacheStats!.files} 个文件 · ${_formatBytes(_cacheStats!.bytes)}',
                          ),
                    style: theme.textTheme.bodyMedium,
                  ),
                ),
                TextButton.icon(
                  onPressed: _clearCache,
                  icon: const Icon(Icons.delete_sweep_outlined),
                  label: Text(strings.t('Clear', '清理')),
                ),
              ],
            ),
            const SizedBox(height: 8),
            DropdownButtonFormField<int>(
              initialValue: _cacheLimits.contains(_draft.cache.pageCacheMaxMb)
                  ? _draft.cache.pageCacheMaxMb
                  : 0,
              decoration: InputDecoration(
                labelText: strings.t('Page cache limit', '页面缓存上限'),
                border: const OutlineInputBorder(),
              ),
              items: [
                for (final limit in _cacheLimits)
                  DropdownMenuItem(
                    value: limit,
                    child: Text(
                      limit == 0
                          ? strings.t('Unlimited', '不限制')
                          : '$limit MB',
                    ),
                  ),
              ],
              onChanged: (value) => _update(
                _draft.copyWith(
                  cache: _draft.cache.copyWith(pageCacheMaxMb: value ?? 0),
                ),
                immediate: true,
              ),
            ),
          ],
        ),
        const SizedBox(height: 32),
      ],
    );
  }

  Widget _label(String text) => Padding(
    padding: const EdgeInsets.only(bottom: 6),
    child: Text(
      text,
      style: Theme.of(context).textTheme.labelLarge?.copyWith(
        color: Theme.of(context).colorScheme.onSurfaceVariant,
      ),
    ),
  );

  String _formatBytes(BigInt bytes) {
    final value = bytes.toDouble();
    if (value < 1024) return '${bytes.toInt()} B';
    if (value < 1024 * 1024) return '${(value / 1024).toStringAsFixed(1)} KB';
    if (value < 1024 * 1024 * 1024) {
      return '${(value / 1024 / 1024).toStringAsFixed(1)} MB';
    }
    return '${(value / 1024 / 1024 / 1024).toStringAsFixed(2)} GB';
  }
}

class _Section extends StatelessWidget {
  const _Section({
    required this.title,
    required this.icon,
    required this.children,
  });

  final String title;
  final IconData icon;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      margin: const EdgeInsets.only(bottom: 14),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 16, 18, 18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(icon, size: 20, color: scheme.primary),
                const SizedBox(width: 8),
                Text(
                  title,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ],
            ),
            const SizedBox(height: 14),
            ...children,
          ],
        ),
      ),
    );
  }
}

class _ColorDot extends StatelessWidget {
  const _ColorDot({
    required this.color,
    required this.selected,
    required this.onTap,
  });

  final Color color;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return InkWell(
      borderRadius: BorderRadius.circular(999),
      onTap: onTap,
      child: Container(
        width: 42,
        height: 42,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: color,
          border: Border.all(
            color: selected ? scheme.onSurface : Colors.transparent,
            width: 3,
          ),
        ),
        child: selected
            ? const Icon(Icons.check, color: Colors.white, size: 20)
            : null,
      ),
    );
  }
}
