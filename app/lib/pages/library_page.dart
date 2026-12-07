import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/chapter_reader_page.dart';
import 'package:m18c/src/rust/api.dart';

class LibraryPage extends StatefulWidget {
  const LibraryPage({super.key});

  @override
  State<LibraryPage> createState() => _LibraryPageState();
}

class _LibraryPageState extends State<LibraryPage> {
  List<LibraryComicDto> _comics = const [];
  String? _error;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final comics = await scanLibrary();
      if (!mounted) return;
      setState(() => _comics = comics);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);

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
                      strings.t('Library', '本地库存'),
                      style: theme.textTheme.headlineSmall,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      _comics.isEmpty
                          ? strings.t(
                              'Downloaded comics appear here.',
                              '已下载的漫画会显示在这里。',
                            )
                          : strings.t(
                              '${_comics.length} comic(s) · ${_formatBytes(_totalBytes)}',
                              '${_comics.length} 部漫画 · ${_formatBytes(_totalBytes)}',
                            ),
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: strings.t('Refresh', '刷新'),
                onPressed: _load,
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
          const SizedBox(height: 12),
          if (_error != null)
            Card(
              color: theme.colorScheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: SelectableText(_error!),
              ),
            ),
          if (_loading && _comics.isEmpty)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 72),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (_comics.isEmpty)
            _EmptyLibrary(strings: strings)
          else
            for (final comic in _comics) ...[
              _LibraryComicCard(comic: comic),
              const SizedBox(height: 12),
            ],
          const SizedBox(height: 24),
        ],
      ),
    );
  }

  BigInt get _totalBytes =>
      _comics.fold(BigInt.zero, (sum, comic) => sum + comic.bytes);
}

class _LibraryComicCard extends StatelessWidget {
  const _LibraryComicCard({required this.comic});

  final LibraryComicDto comic;

  Future<void> _exportChapter(
    BuildContext context,
    LibraryChapterDto chapter,
  ) async {
    final strings = AppStrings.of(context);
    try {
      final report = await exportChapterCbz(
        comicId: comic.comicId,
        chapterId: chapter.chapterId,
      );
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Exported to ${report.path}',
              '已导出到 ${report.path}',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t('Export failed: $error', '导出失败：$error'),
          ),
        ),
      );
    }
  }

  Future<void> _exportAll(BuildContext context) async {
    final strings = AppStrings.of(context);
    try {
      final result = await exportComicCbz(
        comicId: comic.comicId,
        chapterIds: Int64List(0),
      );
      if (!context.mounted) return;
      final message = result.failures.isEmpty
          ? strings.t(
              'Exported ${result.reports.length} chapter(s).',
              '已导出 ${result.reports.length} 个章节。',
            )
          : strings.t(
              'Exported ${result.reports.length}, failed ${result.failures.length}.',
              '已导出 ${result.reports.length} 个，失败 ${result.failures.length} 个。',
            );
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(message)),
      );
    } catch (error) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t('Export failed: $error', '导出失败：$error'),
          ),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final completed = comic.chapters
        .where((chapter) => chapter.completed)
        .length;

    return Card(
      clipBehavior: Clip.antiAlias,
      child: ExpansionTile(
        shape: const Border(),
        collapsedShape: const Border(),
        leading: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: SizedBox(
            width: 44,
            height: 58,
            child: comic.coverUrl.isEmpty
                ? _CoverPlaceholder(scheme: scheme)
                : Image.network(
                    comic.coverUrl,
                    fit: BoxFit.cover,
                    errorBuilder: (context, error, stack) =>
                        _CoverPlaceholder(scheme: scheme),
                  ),
          ),
        ),
        title: Text(
          comic.name.isEmpty ? 'Comic ${comic.comicId}' : comic.name,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        subtitle: Text(
          strings.t(
            '$completed/${comic.chapters.length} chapters · ${_formatBytes(comic.bytes)}',
            '$completed/${comic.chapters.length} 章 · ${_formatBytes(comic.bytes)}',
          ),
        ),
        children: [
          if (comic.chapters.any((chapter) => chapter.completed))
            Align(
              alignment: Alignment.centerRight,
              child: TextButton.icon(
                onPressed: () => _exportAll(context),
                icon: const Icon(Icons.archive_outlined, size: 18),
                label: Text(strings.t('Export all CBZ', '导出全部 CBZ')),
              ),
            ),
          for (final chapter in comic.chapters)
            ListTile(
              dense: true,
              leading: Icon(
                chapter.completed
                    ? Icons.check_circle_outline
                    : Icons.incomplete_circle,
                color: chapter.completed ? scheme.primary : scheme.outline,
              ),
              title: Text(
                chapter.title.isEmpty
                    ? 'Chapter ${chapter.chapterId}'
                    : chapter.title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              subtitle: Text(
                strings.t(
                  '${chapter.downloaded}/${chapter.pages} pages',
                  '${chapter.downloaded}/${chapter.pages} 页',
                ),
              ),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  IconButton(
                    tooltip: strings.t('Export CBZ', '导出 CBZ'),
                    onPressed: chapter.completed
                        ? () => _exportChapter(context, chapter)
                        : null,
                    icon: const Icon(Icons.archive_outlined, size: 20),
                  ),
                  const Icon(Icons.chevron_right),
                ],
              ),
              onTap: () {
                Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => ChapterReaderPage(
                      chapterId: chapter.chapterId,
                      comicId: comic.comicId,
                      chapterTitle: chapter.title,
                      comicName: comic.name,
                    ),
                  ),
                );
              },
            ),
        ],
      ),
    );
  }
}

class _CoverPlaceholder extends StatelessWidget {
  const _CoverPlaceholder({required this.scheme});

  final ColorScheme scheme;

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: scheme.surfaceContainerHighest,
      child: Icon(
        Icons.menu_book_outlined,
        color: scheme.onSurfaceVariant,
        size: 22,
      ),
    );
  }
}

class _EmptyLibrary extends StatelessWidget {
  const _EmptyLibrary({required this.strings});

  final AppStrings strings;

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
              Icons.collections_bookmark_outlined,
              size: 38,
              color: scheme.onSecondaryContainer,
            ),
          ),
          const SizedBox(height: 20),
          Text(
            strings.t('Nothing downloaded yet', '还没有下载内容'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 6),
          Text(
            strings.t(
              'Download a comic, then read it here without a network.',
              '下载漫画后，可以在这里离线阅读。',
            ),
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

String _formatBytes(BigInt bytes) {
  final value = bytes.toDouble();
  if (value < 1024) return '${bytes.toInt()} B';
  if (value < 1024 * 1024) return '${(value / 1024).toStringAsFixed(1)} KB';
  if (value < 1024 * 1024 * 1024) {
    return '${(value / 1024 / 1024).toStringAsFixed(1)} MB';
  }
  return '${(value / 1024 / 1024 / 1024).toStringAsFixed(2)} GB';
}
