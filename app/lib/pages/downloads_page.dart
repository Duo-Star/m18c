import 'dart:async';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/download/download_monitor.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/selection_bar.dart';

/// Queue, progress and controls for chapter downloads.
class DownloadsPage extends StatefulWidget {
  const DownloadsPage({super.key});

  @override
  State<DownloadsPage> createState() => _DownloadsPageState();
}

class _DownloadsPageState extends State<DownloadsPage> {
  late final DownloadMonitor _monitor;
  List<DownloadJobDto> _jobs = const [];
  String? _error;
  bool _loading = true;
  bool _selecting = false;
  final _selected = <int>{};

  @override
  void initState() {
    super.initState();
    _monitor = DownloadMonitor.instance;
    _monitor.addListener(_syncFromMonitor);
    _jobs = _monitor.jobs;
    _loading = _monitor.loading;
    _error = _monitor.error;
    _monitor.start();
  }

  @override
  void dispose() {
    _monitor.removeListener(_syncFromMonitor);
    super.dispose();
  }

  void _syncFromMonitor() {
    if (!mounted) return;
    setState(() {
      _jobs = _monitor.jobs;
      _loading = _monitor.loading;
      _error = _monitor.error;
      final alive = _jobs.map((job) => job.id).toSet();
      _selected.removeWhere((id) => !alive.contains(id));
      if (_selected.isEmpty) _selecting = false;
    });
  }

  Future<void> _load() => _monitor.refresh();

  Future<void> _action(
    Future<bool> Function() action,
    String failureMessage,
  ) async {
    bool ok;
    try {
      ok = await action();
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$failureMessage $error')));
      return;
    }
    if (!mounted) return;
    if (!ok) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(failureMessage)));
    }
    await _load();
  }

  void _toggleSelection(int id) {
    setState(() {
      if (!_selected.add(id)) _selected.remove(id);
      _selecting = _selected.isNotEmpty;
    });
  }

  void _selectAll() {
    setState(() {
      _selected
        ..clear()
        ..addAll(_jobs.map((job) => job.id));
      _selecting = _selected.isNotEmpty;
    });
  }

  void _exitSelection() {
    setState(() {
      _selected.clear();
      _selecting = false;
    });
  }

  Future<void> _runBatch(
    Future<int> Function(Int64List ids) action,
    String Function(int count) message,
  ) async {
    final ids = _selected.toList(growable: false);
    if (ids.isEmpty) return;
    try {
      final count = await action(Int64List.fromList(ids));
      if (!mounted) return;
      _exitSelection();
      await _load();
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(message(count))));
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  Future<bool?> _confirmDelete({
    required String title,
    required String content,
  }) async {
    final strings = AppStrings.of(context);
    var deleteFiles = false;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(title),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(content),
              const SizedBox(height: 8),
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Also delete local files', '一并删除本地文件')),
                value: deleteFiles,
                onChanged: (value) =>
                    setDialogState(() => deleteFiles = value ?? false),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: Text(strings.t('Cancel', '取消')),
            ),
            FilledButton(
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: Text(strings.t('Delete', '删除')),
            ),
          ],
        ),
      ),
    );
    if (confirmed != true) return null;
    return deleteFiles;
  }

  Future<void> _removeSelected() async {
    final strings = AppStrings.of(context);
    final deleteFiles = await _confirmDelete(
      title: strings.t('Remove selected downloads?', '删除所选下载？'),
      content: strings.t(
        'Only the download records are removed unless you also delete the files.',
        '默认只删除下载记录，本地文件会保留。',
      ),
    );
    if (deleteFiles == null) return;
    await _runBatch(
      (ids) => removeDownloads(ids: ids, deleteFiles: deleteFiles),
      (count) => strings.t('Removed $count task(s).', '已删除 $count 个任务。'),
    );
    if (deleteFiles) RefreshFlags.instance.markLibraryDirty();
  }

  Future<void> _removeAll() async {
    if (_jobs.isEmpty) return;
    final strings = AppStrings.of(context);
    final deleteFiles = await _confirmDelete(
      title: strings.t('Delete all download records?', '删除全部下载记录？'),
      content: strings.t(
        'All download records will be removed. Local files are kept unless you select the option below.',
        '全部下载记录将被删除。未勾选时，本地文件会保留。',
      ),
    );
    if (deleteFiles == null || !mounted) return;
    try {
      final count = await removeDownloads(
        ids: Int64List.fromList(_jobs.map((job) => job.id).toList()),
        deleteFiles: deleteFiles,
      );
      if (!mounted) return;
      _exitSelection();
      await _load();
      if (deleteFiles) RefreshFlags.instance.markLibraryDirty();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Deleted $count download record(s).',
              '已删除 $count 条下载记录。',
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

  Future<void> _confirmRemoveJob(DownloadJobDto job) async {
    final strings = AppStrings.of(context);
    final deleteFiles = await _confirmDelete(
      title: strings.t('Remove download record?', '删除下载记录？'),
      content: strings.t(
        'The download record will be removed. Local files are kept unless you select the option below.',
        '将删除这条下载记录。未勾选时，本地文件会保留。',
      ),
    );
    if (deleteFiles == null || !mounted) return;
    await _action(
      () => removeDownload(id: job.id, deleteFiles: deleteFiles),
      strings.t('Could not remove this download.', '无法删除该下载。'),
    );
    if (deleteFiles) RefreshFlags.instance.markLibraryDirty();
  }

  @override
  Widget build(BuildContext context) {
    final jobs = _jobs.reversed.toList(growable: false);
    final active = jobs
        .where((job) => job.status == 'running' || job.status == 'queued')
        .length;

    final strings = AppStrings.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(strings.t('Downloads', '下载')),
        actions: [
          IconButton(
            tooltip: strings.t('Delete all', '删除全部'),
            onPressed: _jobs.isEmpty ? null : _removeAll,
            icon: const Icon(Icons.delete_sweep_outlined),
          ),
        ],
      ),
      body: RefreshIndicator(
        onRefresh: _load,
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            Text(
              active == 0
                  ? strings.t('${jobs.length} chapter(s)', '${jobs.length} 个章节')
                  : strings.t(
                      '${jobs.length} chapter(s) · $active active',
                      '${jobs.length} 个章节 · $active 个进行中',
                    ),
              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                color: Theme.of(context).colorScheme.onSurfaceVariant,
              ),
            ),
            if (_selecting) ...[
              const SizedBox(height: 12),
              SelectionBar(
                count: _selected.length,
                onClose: _exitSelection,
                onSelectAll: _selectAll,
                actions: [
                  IconButton(
                    tooltip: strings.t('Pause', '暂停'),
                    onPressed:
                        _selected.any(
                          (id) => _jobs.any(
                            (job) =>
                                job.id == id &&
                                (job.status == 'running' ||
                                    job.status == 'queued'),
                          ),
                        )
                        ? () => _runBatch(
                            (ids) => pauseDownloads(ids: ids),
                            (count) => strings.t(
                              'Paused $count task(s).',
                              '已暂停 $count 个任务。',
                            ),
                          )
                        : null,
                    icon: const Icon(Icons.pause_circle_outline),
                  ),
                  IconButton(
                    tooltip: strings.t('Resume', '继续'),
                    onPressed:
                        _selected.any(
                          (id) => _jobs.any(
                            (job) =>
                                job.id == id &&
                                (job.status == 'paused' ||
                                    job.status == 'failed'),
                          ),
                        )
                        ? () => _runBatch(
                            (ids) => resumeDownloads(ids: ids),
                            (count) => strings.t(
                              'Resumed $count task(s).',
                              '已继续 $count 个任务。',
                            ),
                          )
                        : null,
                    icon: const Icon(Icons.play_arrow),
                  ),
                  IconButton(
                    tooltip: strings.t('Remove', '删除'),
                    onPressed: _removeSelected,
                    icon: const Icon(Icons.delete_outline),
                  ),
                ],
              ),
            ],
            const SizedBox(height: 16),
            if (_error != null)
              Card(
                color: Theme.of(context).colorScheme.errorContainer,
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: SelectableText(_error!),
                ),
              ),
            if (_loading && jobs.isEmpty)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 64),
                child: Center(child: CircularProgressIndicator()),
              )
            else if (jobs.isEmpty)
              _EmptyDownloads()
            else
              for (final job in jobs) ...[
                _DownloadCard(
                  job: job,
                  selecting: _selecting,
                  selected: _selected.contains(job.id),
                  onTap: _selecting ? () => _toggleSelection(job.id) : null,
                  onLongPress: () => _toggleSelection(job.id),
                  onPause: job.status == 'running' || job.status == 'queued'
                      ? () => _action(
                          () => pauseDownload(id: job.id),
                          strings.t(
                            'Could not pause this download.',
                            '无法暂停该下载。',
                          ),
                        )
                      : null,
                  onResume: job.status == 'paused'
                      ? () => _action(
                          () => resumeDownload(id: job.id),
                          strings.t(
                            'Could not resume this download.',
                            '无法继续该下载。',
                          ),
                        )
                      : job.status == 'failed'
                      ? () => _action(
                          () => resumeDownload(id: job.id),
                          strings.t(
                            'Could not retry this download.',
                            '无法重试该下载。',
                          ),
                        )
                      : null,
                  onRemove: () => _confirmRemoveJob(job),
                ),
                const SizedBox(height: 12),
              ],
            const SizedBox(height: 24),
          ],
        ),
      ),
    );
  }
}

class _DownloadCard extends StatelessWidget {
  const _DownloadCard({
    required this.job,
    required this.selecting,
    required this.selected,
    required this.onTap,
    required this.onLongPress,
    required this.onPause,
    required this.onResume,
    required this.onRemove,
  });

  final DownloadJobDto job;
  final bool selecting;
  final bool selected;
  final VoidCallback? onTap;
  final VoidCallback onLongPress;
  final VoidCallback? onPause;
  final VoidCallback? onResume;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final progress = job.total <= 0
        ? null
        : (job.downloaded / job.total).clamp(0.0, 1.0);
    final percent = job.total <= 0 ? '' : '${(progress! * 100).round()}%';

    return Card(
      clipBehavior: Clip.antiAlias,
      color: selected ? scheme.secondaryContainer : null,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 14, 12, 10),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (selecting)
                    Padding(
                      padding: const EdgeInsets.only(right: 4),
                      child: Checkbox(
                        value: selected,
                        onChanged: (_) => onTap?.call(),
                      ),
                    ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          job.comicName.isEmpty
                              ? strings.t(
                                  'Comic ${job.comicId}',
                                  '漫画 ${job.comicId}',
                                )
                              : job.comicName,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: theme.textTheme.titleMedium,
                        ),
                        const SizedBox(height: 2),
                        Text(
                          job.chapterTitle.isEmpty
                              ? strings.t(
                                  'chapter ${job.chapterId}',
                                  '章节 ${job.chapterId}',
                                )
                              : job.chapterTitle,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: theme.textTheme.bodySmall?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 12),
                  _StatusChip(status: job.status),
                ],
              ),
              const SizedBox(height: 12),
              ClipRRect(
                borderRadius: BorderRadius.circular(999),
                child: LinearProgressIndicator(
                  value: job.status == 'completed' ? 1 : progress,
                  minHeight: 6,
                  backgroundColor: scheme.surfaceContainerHighest,
                ),
              ),
              const SizedBox(height: 6),
              Row(
                children: [
                  Text(
                    job.total <= 0
                        ? strings.t('preparing…', '准备中…')
                        : strings.t(
                            '${job.downloaded} / ${job.total} pages',
                            '${job.downloaded} / ${job.total} 页',
                          ),
                    style: theme.textTheme.labelMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  if (percent.isNotEmpty) ...[
                    const SizedBox(width: 8),
                    Text(
                      percent,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                  if (job.status == 'running' &&
                      job.speedBps > BigInt.zero) ...[
                    const SizedBox(width: 10),
                    Text(
                      '${_formatSpeed(job.speedBps)} · ${_formatEta(job.etaSecs)}',
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: scheme.primary,
                      ),
                    ),
                  ],
                  const Spacer(),
                  if (!selecting) ...[
                    if (onPause != null)
                      IconButton(
                        tooltip: strings.t('Pause', '暂停'),
                        onPressed: onPause,
                        icon: const Icon(Icons.pause_circle_outline),
                      ),
                    if (onResume != null)
                      IconButton(
                        tooltip: job.status == 'failed'
                            ? strings.t('Retry', '重试')
                            : strings.t('Resume', '继续'),
                        onPressed: onResume,
                        icon: Icon(
                          job.status == 'failed'
                              ? Icons.refresh
                              : Icons.play_arrow,
                        ),
                      ),
                    IconButton(
                      tooltip: strings.t('Remove', '删除'),
                      onPressed: onRemove,
                      icon: const Icon(Icons.delete_outline),
                    ),
                  ],
                ],
              ),
              if (job.error.isNotEmpty) ...[
                const SizedBox(height: 4),
                Text(
                  job.error,
                  maxLines: 3,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: scheme.error,
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _StatusChip extends StatelessWidget {
  const _StatusChip({required this.status});

  final String status;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    final (label, icon, background, foreground) = switch (status) {
      'running' => (
        strings.t('Downloading', '下载中'),
        Icons.downloading,
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
      ),
      'queued' => (
        strings.t('Queued', '排队中'),
        Icons.schedule,
        scheme.secondaryContainer,
        scheme.onSecondaryContainer,
      ),
      'paused' => (
        strings.t('Paused', '已暂停'),
        Icons.pause,
        scheme.tertiaryContainer,
        scheme.onTertiaryContainer,
      ),
      'completed' => (
        strings.t('Completed', '已完成'),
        Icons.check,
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
      ),
      'failed' => (
        strings.t('Failed', '失败'),
        Icons.error_outline,
        scheme.errorContainer,
        scheme.onErrorContainer,
      ),
      _ => (
        status,
        Icons.help_outline,
        scheme.surfaceContainerHighest,
        scheme.onSurfaceVariant,
      ),
    };

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 14, color: foreground),
          const SizedBox(width: 4),
          Text(
            label,
            style: Theme.of(context).textTheme.labelSmall
                ?.copyWith(color: foreground),
          ),
        ],
      ),
    );
  }
}

class _EmptyDownloads extends StatelessWidget {
  const _EmptyDownloads();

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 72),
      child: Column(
        children: [
          Container(
            width: 84,
            height: 84,
            decoration: BoxDecoration(
              color: scheme.secondaryContainer,
              borderRadius: BorderRadius.circular(28),
            ),
            child: Icon(
              Icons.download_done_outlined,
              size: 38,
              color: scheme.onSecondaryContainer,
            ),
          ),
          const SizedBox(height: 20),
          Text(
            strings.t('No downloads yet', '还没有下载任务'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 6),
          Text(
            strings.t(
              'Open a comic and tap the download button.',
              '打开漫画并点击下载按钮。',
            ),
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

String _formatSpeed(BigInt bytesPerSecond) {
  final value = bytesPerSecond.toDouble();
  if (value <= 0) return '';
  if (value < 1024) return '${value.toStringAsFixed(0)} B/s';
  if (value < 1024 * 1024) {
    return '${(value / 1024).toStringAsFixed(1)} KB/s';
  }
  return '${(value / 1024 / 1024).toStringAsFixed(1)} MB/s';
}

String _formatEta(int seconds) {
  if (seconds <= 0) return '0s';
  if (seconds < 60) return '${seconds}s';
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '${minutes}m ${rest.toString().padLeft(2, '0')}s';
}
