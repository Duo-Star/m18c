import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/src/rust/api.dart';

/// Queue, progress and controls for chapter downloads.
class DownloadsPage extends StatefulWidget {
  const DownloadsPage({super.key});

  @override
  State<DownloadsPage> createState() => _DownloadsPageState();
}

class _DownloadsPageState extends State<DownloadsPage> {
  StreamSubscription<DownloadEventDto>? _subscription;
  List<DownloadJobDto> _jobs = const [];
  String? _error;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
    _subscription = downloadEvents().listen(
      (event) {
        if (!mounted) return;
        setState(() {
          _jobs = event.jobs;
          _loading = false;
          _error = null;
        });
      },
      onError: (Object error) {
        if (!mounted) return;
        setState(() {
          _loading = false;
          _error = error.toString();
        });
      },
    );
  }

  @override
  void dispose() {
    _subscription?.cancel();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final jobs = await listDownloads();
      if (!mounted) return;
      setState(() {
        _jobs = jobs;
        _loading = false;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _error = error.toString();
      });
    }
  }

  Future<void> _action(
    Future<bool> Function() action,
    String failureMessage,
  ) async {
    bool ok;
    try {
      ok = await action();
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('$failureMessage $error')),
      );
      return;
    }
    if (!mounted) return;
    if (!ok) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(failureMessage)),
      );
    }
    await _load();
  }

  @override
  Widget build(BuildContext context) {
    final jobs = _jobs.reversed.toList(growable: false);
    final active = jobs
        .where((job) => job.status == 'running' || job.status == 'queued')
        .length;

    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Downloads',
                      style: Theme.of(context).textTheme.headlineSmall,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      active == 0
                          ? '${jobs.length} chapter(s)'
                          : '${jobs.length} chapter(s) · $active active',
                      style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: Theme.of(context).colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: 'Refresh',
                onPressed: _load,
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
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
            const _EmptyDownloads()
          else
            for (final job in jobs) ...[
              _DownloadCard(
                job: job,
                onPause: job.status == 'running' || job.status == 'queued'
                    ? () => _action(
                        () => pauseDownload(id: job.id),
                        'Could not pause this download.',
                      )
                    : null,
                onResume: job.status == 'paused'
                    ? () => _action(
                        () => resumeDownload(id: job.id),
                        'Could not resume this download.',
                      )
                    : job.status == 'failed'
                    ? () => _action(
                        () => resumeDownload(id: job.id),
                        'Could not retry this download.',
                      )
                    : null,
                onRemove: () => _action(
                  () => removeDownload(id: job.id),
                  'Could not remove this download.',
                ),
              ),
              const SizedBox(height: 12),
            ],
          const SizedBox(height: 24),
        ],
      ),
    );
  }
}

class _DownloadCard extends StatelessWidget {
  const _DownloadCard({
    required this.job,
    required this.onPause,
    required this.onResume,
    required this.onRemove,
  });

  final DownloadJobDto job;
  final VoidCallback? onPause;
  final VoidCallback? onResume;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final progress = job.total <= 0
        ? null
        : (job.downloaded / job.total).clamp(0.0, 1.0);
    final percent = job.total <= 0
        ? ''
        : '${(progress! * 100).round()}%';

    return Card(
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 14, 12, 10),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        job.comicName.isEmpty
                            ? 'Comic ${job.comicId}'
                            : job.comicName,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.titleMedium,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        job.chapterTitle.isEmpty
                            ? 'chapter ${job.chapterId}'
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
                      ? 'preparing…'
                      : '${job.downloaded} / ${job.total} pages',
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
                const Spacer(),
                if (onPause != null)
                  IconButton(
                    tooltip: 'Pause',
                    onPressed: onPause,
                    icon: const Icon(Icons.pause_circle_outline),
                  ),
                if (onResume != null)
                  IconButton(
                    tooltip: job.status == 'failed' ? 'Retry' : 'Resume',
                    onPressed: onResume,
                    icon: Icon(
                      job.status == 'failed' ? Icons.refresh : Icons.play_arrow,
                    ),
                  ),
                IconButton(
                  tooltip: 'Remove',
                  onPressed: onRemove,
                  icon: const Icon(Icons.delete_outline),
                ),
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
    );
  }
}

class _StatusChip extends StatelessWidget {
  const _StatusChip({required this.status});

  final String status;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final (label, icon, background, foreground) = switch (status) {
      'running' => (
        'Downloading',
        Icons.downloading,
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
      ),
      'queued' => (
        'Queued',
        Icons.schedule,
        scheme.secondaryContainer,
        scheme.onSecondaryContainer,
      ),
      'paused' => (
        'Paused',
        Icons.pause,
        scheme.tertiaryContainer,
        scheme.onTertiaryContainer,
      ),
      'completed' => (
        'Completed',
        Icons.check,
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
      ),
      'failed' => (
        'Failed',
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
            style: Theme.of(context).textTheme.labelSmall?.copyWith(
              color: foreground,
            ),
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
            'No downloads yet',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 6),
          Text(
            'Open a comic and tap the download button.',
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium?.copyWith(
              color: scheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}
