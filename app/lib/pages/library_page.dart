import 'dart:async';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/widgets/fade_image.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/reader/chapter_reader_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/selection_bar.dart';
import 'package:m18c/widgets/settings_widgets.dart';
import 'package:share_plus/share_plus.dart';

SnackBarAction? _exportAction(AppStrings strings, List<String> paths) {
  if (paths.isEmpty) return null;
  if (Platform.isAndroid) {
    return SnackBarAction(
      label: strings.t('Share', '分享'),
      onPressed: () {
        SharePlus.instance.share(
          ShareParams(files: paths.map(XFile.new).toList()),
        );
      },
    );
  }
  return SnackBarAction(
    label: strings.t('Open folder', '打开目录'),
    onPressed: () => openPath(path: File(paths.first).parent.path),
  );
}

class LibraryPage extends StatefulWidget {
  const LibraryPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<LibraryPage> createState() => LibraryPageState();
}

enum _LibrarySort { updated, name, size }

class LibraryPageState extends State<LibraryPage> {
  List<LibraryComicDto> _comics = const [];
  List<ReadingProgressDto> _history = const [];
  List<BookmarkDto> _bookmarks = const [];
  String? _error;
  bool _loading = true;
  int _tab = 0;
  bool _selecting = false;
  final _selectedChapters = <(int comicId, int chapterId)>{};
  final _searchController = TextEditingController();
  final _coverAttempts = <int>{};
  String _query = '';
  _LibrarySort _sort = _LibrarySort.updated;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  Future<void> refresh() => _load();

  List<LibraryComicDto> get _visibleComics {
    final query = _query.trim().toLowerCase();
    final comics = query.isEmpty
        ? List<LibraryComicDto>.of(_comics)
        : _comics
              .where(
                (comic) =>
                    comic.name.toLowerCase().contains(query) ||
                    '${comic.comicId}'.contains(query),
              )
              .toList();
    switch (_sort) {
      case _LibrarySort.updated:
        comics.sort((left, right) => right.updatedAt.compareTo(left.updatedAt));
      case _LibrarySort.name:
        comics.sort(
          (left, right) =>
              left.name.toLowerCase().compareTo(right.name.toLowerCase()),
        );
      case _LibrarySort.size:
        comics.sort((left, right) => right.bytes.compareTo(left.bytes));
    }
    return comics;
  }

  String _sortLabel(AppStrings strings, _LibrarySort sort) => switch (sort) {
    _LibrarySort.updated => strings.t('Updated', '更新时间'),
    _LibrarySort.name => strings.t('Name', '名称'),
    _LibrarySort.size => strings.t('Size', '大小'),
  };

  Future<void> _cacheCovers(List<LibraryComicDto> comics) async {
    final missing = <int>[];
    for (final comic in comics) {
      final id = comic.comicId.toInt();
      final hasCover = comic.localCoverPath?.isNotEmpty ?? false;
      if (!hasCover &&
          comic.coverUrl.isNotEmpty &&
          !_coverAttempts.contains(id)) {
        _coverAttempts.add(id);
        missing.add(id);
      }
    }
    if (missing.isEmpty) return;
    try {
      final covers = await cacheLibraryCovers(
        comicIds: Int64List.fromList(missing),
      );
      if (!mounted || covers.isEmpty) return;
      final refreshed = await scanLibrary();
      if (!mounted) return;
      setState(() => _comics = refreshed);
    } catch (_) {
      // Covers are a best-effort cache; the network may be unavailable.
    }
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final comics = await scanLibrary();
      List<ReadingProgressDto> history = const [];
      try {
        history = await listReadingHistory(limit: 100);
      } catch (_) {
        // History is optional; the library still works.
      }
      List<BookmarkDto> bookmarks = const [];
      try {
        bookmarks = await listBookmarks();
      } catch (_) {
        // Bookmarks are optional.
      }
      RefreshFlags.instance.clearLibrary();
      if (!mounted) return;
      setState(() {
        _comics = comics;
        _history = history;
        _bookmarks = bookmarks;
      });
      unawaited(_cacheCovers(comics));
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
    final columns = columnsFor(
      widget.controller,
      ComicSurface.library,
      context,
    );
    final comics = _visibleComics;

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
                      switch (_tab) {
                        0 =>
                          _comics.isEmpty
                              ? strings.t(
                                  'Downloaded comics appear here.',
                                  '已下载的漫画会显示在这里。',
                                )
                              : strings.t(
                                  '${comics.length} comic(s) · ${_formatBytes(_totalBytes)}',
                                  '${comics.length} 部漫画 · ${_formatBytes(_totalBytes)}',
                                ),
                        2 => strings.t(
                          '${_bookmarks.length} bookmark(s)',
                          '${_bookmarks.length} 个书签',
                        ),
                        _ => strings.t(
                          '${_history.length} recent chapter(s)',
                          '${_history.length} 条最近阅读',
                        ),
                      },
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              if ((_tab == 1 && _history.isNotEmpty) ||
                  (_tab == 2 && _bookmarks.isNotEmpty))
                IconButton(
                  tooltip: _tab == 1
                      ? strings.t('Clear history', '清空历史')
                      : strings.t('Clear bookmarks', '清空书签'),
                  onPressed: _tab == 1 ? _clearHistory : _clearBookmarks,
                  icon: const Icon(Icons.delete_sweep_outlined),
                ),
              ColumnPickerButton(
                value: layoutValue(
                  widget.controller.settings.layout,
                  ComicSurface.library,
                ),
                onChanged: (value) =>
                    setColumns(widget.controller, ComicSurface.library, value),
              ),
              IconButton(
                tooltip: strings.t('Check for updates', '检查更新'),
                onPressed: _comics.isEmpty ? null : () => _checkUpdates(),
                icon: const Icon(Icons.sync),
              ),
              IconButton(
                tooltip: strings.t('Refresh', '刷新'),
                onPressed: _load,
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
          const SizedBox(height: 10),
          SegmentedButton<int>(
            segments: [
              ButtonSegment(
                value: 0,
                label: Text(strings.t('Library', '本地库存')),
                icon: const Icon(Icons.collections_bookmark_outlined),
              ),
              ButtonSegment(
                value: 1,
                label: Text(strings.t('History', '阅读历史')),
                icon: const Icon(Icons.history),
              ),
              ButtonSegment(
                value: 2,
                label: Text(strings.t('Local bookmarks', '本地书签')),
                icon: const Icon(Icons.bookmark_border),
              ),
            ],
            selected: {_tab},
            onSelectionChanged: (selected) {
              setState(() {
                _tab = selected.first;
                if (_tab != 0) {
                  _selectedChapters.clear();
                  _selecting = false;
                }
              });
              if (_tab != 0) unawaited(_load());
            },
          ),
          if (_tab == 0) ...[
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _searchController,
                    onChanged: (value) => setState(() => _query = value),
                    textInputAction: TextInputAction.search,
                    decoration: InputDecoration(
                      isDense: true,
                      hintText: strings.t('Search library', '搜索本地库存'),
                      prefixIcon: const Icon(Icons.search, size: 20),
                      suffixIcon: _query.isEmpty
                          ? null
                          : IconButton(
                              tooltip: strings.t('Clear', '清除'),
                              onPressed: () {
                                _searchController.clear();
                                setState(() => _query = '');
                              },
                              icon: const Icon(Icons.close, size: 18),
                            ),
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                PopupMenuButton<_LibrarySort>(
                  tooltip: strings.t('Sort', '排序'),
                  initialValue: _sort,
                  onSelected: (value) => setState(() => _sort = value),
                  itemBuilder: (context) => [
                    for (final sort in _LibrarySort.values)
                      PopupMenuItem(
                        value: sort,
                        child: Row(
                          children: [
                            Icon(
                              _sort == sort
                                  ? Icons.radio_button_checked
                                  : Icons.radio_button_unchecked,
                              size: 18,
                            ),
                            const SizedBox(width: 8),
                            Text(_sortLabel(strings, sort)),
                          ],
                        ),
                      ),
                  ],
                  child: const Padding(
                    padding: EdgeInsets.all(10),
                    child: Icon(Icons.sort),
                  ),
                ),
              ],
            ),
          ],
          if (_tab == 0 && _selecting) ...[
            const SizedBox(height: 10),
            SelectionBar(
              count: _selectedChapters.length,
              onClose: _exitSelection,
              onSelectAll: _selectAllChapters,
              actions: [
                PopupMenuButton<String>(
                  tooltip: strings.t('Export selected', '导出所选'),
                  onSelected: _exportSelected,
                  itemBuilder: (context) => [
                    PopupMenuItem(
                      value: 'cbz',
                      child: Text(strings.t('Export CBZ', '导出 CBZ')),
                    ),
                    PopupMenuItem(
                      value: 'pdf',
                      child: Text(strings.t('Export PDF', '导出 PDF')),
                    ),
                  ],
                  icon: const Icon(Icons.archive_outlined),
                ),
                IconButton(
                  tooltip: strings.t('Delete selected', '删除所选'),
                  onPressed: _deleteSelected,
                  icon: const Icon(Icons.delete_outline),
                ),
              ],
            ),
          ],
          const SizedBox(height: 12),
          if (_error != null)
            Card(
              color: theme.colorScheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: SelectableText(_error!),
              ),
            ),
          if (_loading && _comics.isEmpty && _history.isEmpty)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 72),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (_tab == 0)
            if (_comics.isEmpty)
              _EmptyLibrary(strings: strings)
            else if (comics.isEmpty)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 48),
                child: Center(
                  child: Text(
                    strings.t('No matching comics', '没有匹配的漫画'),
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
              )
            else if (columns == 1)
              for (final comic in comics) ...[
                _LibraryComicCard(
                  comic: comic,
                  selecting: _selecting,
                  isSelected: (chapter) => _isChapterSelected(comic, chapter),
                  isComicSelected: _isComicSelected(comic),
                  onToggleChapter: (chapter) => _toggleChapter(comic, chapter),
                  onToggleComic: () => _toggleComic(comic),
                ),
                const SizedBox(height: 12),
              ]
            else
              _LibraryGrid(
                comics: comics,
                columns: columns,
                onTap: _openComicDetail,
                onMore: (comic) => _showComicMenu(context, comic),
              )
          else if (_tab == 1)
            _buildHistory(strings, theme)
          else
            _buildBookmarks(strings, theme),
          const SizedBox(height: 24),
        ],
      ),
    );
  }

  Future<void> _checkUpdates([LibraryComicDto? comic]) async {
    final strings = AppStrings.of(context);
    final ids = comic == null
        ? [for (final item in _comics) item.comicId.toInt()]
        : [comic.comicId.toInt()];
    if (ids.isEmpty) return;
    try {
      final report = await _withBusy(
        context,
        () => checkLibraryUpdates(comicIds: Int64List.fromList(ids)),
      );
      if (!mounted) return;
      final message = report.queuedChapters == 0
          ? strings.t(
              report.errors > 0
                  ? 'Checked ${report.checked} comic(s); ${report.errors} failed.'
                  : 'All comics are up to date.',
              report.errors > 0
                  ? '已检查 ${report.checked} 部漫画，${report.errors} 部失败。'
                  : '所有漫画都是最新的。',
            )
          : strings.t(
              'Queued ${report.queuedChapters} new chapter(s) in ${report.comics} comic(s).',
              '已为 ${report.comics} 部漫画加入 ${report.queuedChapters} 个新章节。',
            );
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(message)));
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Check failed: $error', '检查失败：$error')),
        ),
      );
    }
  }

  void _openComicDetail(LibraryComicDto comic) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => ComicDetailPage(
          comicId: comic.comicId.toInt(),
          initialName: comic.name,
          initialCoverUrl: comic.coverUrl,
          localComic: comic,
        ),
      ),
    );
  }

  Future<void> _showComicMenu(
    BuildContext context,
    LibraryComicDto comic,
  ) async {
    final strings = AppStrings.of(context);
    final action = await showModalBottomSheet<String>(
      context: context,
      showDragHandle: true,
      builder: (sheetContext) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              title: Text(
                comic.name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              subtitle: Text(
                strings.t(
                  '${comic.chapters.length} chapter(s) · ${_formatBytes(comic.bytes)}',
                  '${comic.chapters.length} 章 · ${_formatBytes(comic.bytes)}',
                ),
              ),
            ),
            const Divider(height: 1),
            ListTile(
              leading: const Icon(Icons.open_in_new),
              title: Text(strings.t('Open details', '查看详情')),
              onTap: () => Navigator.of(sheetContext).pop('detail'),
            ),
            ListTile(
              leading: const Icon(Icons.sync),
              title: Text(strings.t('Check for updates', '检查更新')),
              onTap: () => Navigator.of(sheetContext).pop('update'),
            ),
            ListTile(
              leading: const Icon(Icons.archive_outlined),
              title: Text(strings.t('Export all CBZ', '全部导出 CBZ')),
              onTap: () => Navigator.of(sheetContext).pop('cbz'),
            ),
            ListTile(
              leading: const Icon(Icons.picture_as_pdf_outlined),
              title: Text(strings.t('Export all PDF', '全部导出 PDF')),
              onTap: () => Navigator.of(sheetContext).pop('pdf'),
            ),
            ListTile(
              leading: Icon(
                Icons.delete_outline,
                color: Theme.of(context).colorScheme.error,
              ),
              title: Text(
                strings.t('Delete local files', '删除本地文件'),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
              onTap: () => Navigator.of(sheetContext).pop('delete'),
            ),
          ],
        ),
      ),
    );
    if (!mounted || action == null) return;
    switch (action) {
      case 'detail':
        _openComicDetail(comic);
      case 'update':
        await _checkUpdates(comic);
      case 'cbz':
        await _exportWholeComic(comic, 'cbz');
      case 'pdf':
        await _exportWholeComic(comic, 'pdf');
      case 'delete':
        await _deleteComic(comic);
    }
  }

  Future<void> _exportWholeComic(LibraryComicDto comic, String format) async {
    final strings = AppStrings.of(context);
    try {
      final mode = await _skipMode();
      if (!mounted) return;
      final result = await _withBusy(
        context,
        () => exportComic(
          comicId: comic.comicId,
          chapterIds: Int64List(0),
          format: format,
          skipExisting: mode != 'overwrite',
        ),
      );
      if (!mounted) return;
      final exported = result.reports.where((report) => !report.skipped).length;
      final skipped = result.reports.length - exported;
      final paths = result.reports
          .where((report) => !report.skipped)
          .map((report) => report.path)
          .toList();
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Exported $exported, skipped $skipped.',
              '已导出 $exported 个，跳过 $skipped 个。',
            ),
          ),
          action: _exportAction(strings, paths),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Export failed: $error', '导出失败：$error')),
        ),
      );
    }
  }

  Future<void> _deleteComic(LibraryComicDto comic) async {
    final strings = AppStrings.of(context);
    var deleteExports = false;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(strings.t('Delete local files?', '删除本地文件？')),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                strings.t(
                  'The downloaded chapters for this comic will be removed.',
                  '这部漫画的已下载章节将被删除。',
                ),
              ),
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Also delete exports', '同时删除导出文件')),
                value: deleteExports,
                onChanged: (value) =>
                    setDialogState(() => deleteExports = value ?? false),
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
    if (confirmed != true || !mounted) return;
    try {
      final report = await _withBusy(
        context,
        () => deleteLibraryComics(
          comicIds: Int64List.fromList([comic.comicId.toInt()]),
          deleteExports: deleteExports,
        ),
      );
      if (!mounted) return;
      await _load();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Deleted ${report.chapters} chapter(s) · ${_formatBytes(report.bytes)}.',
              '已删除 ${report.chapters} 个章节 · ${_formatBytes(report.bytes)}。',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Delete failed: $error', '删除失败：$error')),
        ),
      );
    }
  }

  Widget _buildBookmarks(AppStrings strings, ThemeData theme) {
    if (_bookmarks.isEmpty) return _EmptyBookmarks(strings: strings);
    return Column(
      children: [
        for (final bookmark in _bookmarks) ...[
          _BookmarkCard(
            bookmark: bookmark,
            onOpen: () {
              final detailView = bookmark.chapterId.toInt() == 0;
              Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => detailView
                      ? ComicDetailPage(
                          comicId: bookmark.comicId.toInt(),
                          initialName: bookmark.comicName,
                          initialCoverUrl: bookmark.coverUrl,
                          localComic: _findComic(bookmark.comicId.toInt()),
                        )
                      : ChapterReaderPage(
                          comicId: bookmark.comicId.toInt(),
                          chapterId: bookmark.chapterId.toInt(),
                          chapterTitle: bookmark.chapterTitle,
                          comicName: bookmark.comicName,
                          comicCoverUrl: bookmark.coverUrl,
                          initialPage: bookmark.page > 0 ? bookmark.page : null,
                        ),
                ),
              );
            },
            onRemove: () => _removeBookmark(bookmark),
          ),
          const SizedBox(height: 10),
        ],
      ],
    );
  }

  Future<void> _removeBookmark(BookmarkDto bookmark) async {
    try {
      await removeBookmark(
        comicId: bookmark.comicId,
        chapterId: bookmark.chapterId,
        page: bookmark.page,
      );
      if (!mounted) return;
      setState(() {
        _bookmarks = _bookmarks
            .where(
              (item) =>
                  !(item.comicId == bookmark.comicId &&
                      item.chapterId == bookmark.chapterId &&
                      item.page == bookmark.page),
            )
            .toList(growable: false);
      });
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  Future<void> _clearBookmarks() async {
    final strings = AppStrings.of(context);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(strings.t('Clear bookmarks?', '清空书签？')),
        content: Text(
          strings.t('All local bookmarks will be removed.', '所有本地书签将被删除。'),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(strings.t('Cancel', '取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(strings.t('Clear', '清空')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await clearBookmarks();
      if (!mounted) return;
      setState(() => _bookmarks = const []);
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  LibraryComicDto? _findComic(int comicId) {
    for (final comic in _comics) {
      if (comic.comicId == comicId) return comic;
    }
    return null;
  }

  bool _isChapterSelected(LibraryComicDto comic, LibraryChapterDto chapter) {
    return _selectedChapters.contains((
      comic.comicId.toInt(),
      chapter.chapterId.toInt(),
    ));
  }

  bool _isComicSelected(LibraryComicDto comic) {
    return comic.chapters.isNotEmpty &&
        comic.chapters.every((chapter) => _isChapterSelected(comic, chapter));
  }

  void _toggleChapter(LibraryComicDto comic, LibraryChapterDto chapter) {
    final key = (comic.comicId.toInt(), chapter.chapterId.toInt());
    setState(() {
      if (!_selectedChapters.add(key)) _selectedChapters.remove(key);
      _selecting = _selectedChapters.isNotEmpty;
    });
  }

  void _toggleComic(LibraryComicDto comic) {
    final selected = _isComicSelected(comic);
    setState(() {
      for (final chapter in comic.chapters) {
        final key = (comic.comicId.toInt(), chapter.chapterId.toInt());
        if (selected) {
          _selectedChapters.remove(key);
        } else {
          _selectedChapters.add(key);
        }
      }
      _selecting = _selectedChapters.isNotEmpty;
    });
  }

  void _selectAllChapters() {
    setState(() {
      for (final comic in _comics) {
        for (final chapter in comic.chapters) {
          _selectedChapters.add((
            comic.comicId.toInt(),
            chapter.chapterId.toInt(),
          ));
        }
      }
      _selecting = _selectedChapters.isNotEmpty;
    });
  }

  void _exitSelection() {
    setState(() {
      _selectedChapters.clear();
      _selecting = false;
    });
  }

  Map<int, List<int>> _selectedByComic() {
    final grouped = <int, List<int>>{};
    for (final (comicId, chapterId) in _selectedChapters) {
      grouped.putIfAbsent(comicId, () => []).add(chapterId);
    }
    return grouped;
  }

  Future<String> _skipMode() async {
    try {
      final settings = await loadSettings();
      return settings.export_.skipMode;
    } catch (_) {
      return 'skip';
    }
  }

  Future<T> _withBusy<T>(
    BuildContext context,
    Future<T> Function() action,
  ) async {
    unawaited(
      showDialog<void>(
        context: context,
        barrierDismissible: false,
        builder: (_) => const PopScope(
          canPop: false,
          child: Center(child: CircularProgressIndicator()),
        ),
      ),
    );
    try {
      return await action();
    } finally {
      if (context.mounted) {
        Navigator.of(context, rootNavigator: true).pop();
      }
    }
  }

  Future<void> _exportSelected(String format) async {
    if (_selectedChapters.isEmpty) return;
    final strings = AppStrings.of(context);
    final grouped = _selectedByComic();
    try {
      final mode = await _skipMode();
      if (!mounted) return;
      var exported = 0;
      var skipped = 0;
      var failed = 0;
      final paths = <String>[];
      await _withBusy(context, () async {
        for (final entry in grouped.entries) {
          final result = await exportComic(
            comicId: entry.key,
            chapterIds: Int64List.fromList(entry.value),
            format: format,
            skipExisting: mode != 'overwrite',
          );
          exported += result.reports.where((report) => !report.skipped).length;
          skipped += result.reports.where((report) => report.skipped).length;
          failed += result.failures.length;
          paths.addAll(
            result.reports
                .where((report) => !report.skipped)
                .map((report) => report.path),
          );
        }
        return null;
      });
      if (!mounted) return;
      _exitSelection();
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Exported $exported, skipped $skipped, failed $failed.',
              '已导出 $exported 个，跳过 $skipped 个，失败 $failed 个。',
            ),
          ),
          action: _exportAction(strings, paths),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Export failed: $error', '导出失败：$error')),
        ),
      );
    }
  }

  Future<void> _deleteSelected() async {
    if (_selectedChapters.isEmpty) return;
    final strings = AppStrings.of(context);
    var deleteExports = false;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(strings.t('Delete local files?', '删除本地文件？')),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                strings.t(
                  'Selected chapters and their downloaded pages will be removed.',
                  '所选章节及其已下载页面将被删除。',
                ),
              ),
              const SizedBox(height: 8),
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Also delete exports', '同时删除导出文件')),
                value: deleteExports,
                onChanged: (value) =>
                    setDialogState(() => deleteExports = value ?? false),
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
    if (confirmed != true) return;
    if (!mounted) return;

    final grouped = _selectedByComic();
    try {
      var chapters = 0;
      var comics = 0;
      var bytes = BigInt.zero;
      await _withBusy(context, () async {
        for (final entry in grouped.entries) {
          final report = await deleteLibraryChapters(
            comicId: entry.key,
            chapterIds: Int64List.fromList(entry.value),
            deleteExports: deleteExports,
          );
          chapters += report.chapters;
          comics += report.comics;
          bytes += report.bytes;
        }
        return null;
      });
      if (!mounted) return;
      _exitSelection();
      await _load();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Deleted $chapters chapter(s) from $comics comic(s) · ${_formatBytes(bytes)}.',
              '已删除 $chapters 个章节、$comics 部漫画 · ${_formatBytes(bytes)}。',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Delete failed: $error', '删除失败：$error')),
        ),
      );
    }
  }

  Widget _buildHistory(AppStrings strings, ThemeData theme) {
    if (_history.isEmpty) return _EmptyHistory(strings: strings);
    return Column(
      children: [
        for (final entry in _history) ...[
          _HistoryCard(
            entry: entry,
            comic: _findComic(entry.comicId.toInt()),
            onOpen: () {
              final detailView = entry.chapterId.toInt() == 0;
              Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => detailView
                      ? ComicDetailPage(
                          comicId: entry.comicId.toInt(),
                          initialName: entry.comicName,
                          initialCoverUrl: entry.coverUrl,
                          localComic: _findComic(entry.comicId.toInt()),
                        )
                      : ChapterReaderPage(
                          chapterId: entry.chapterId.toInt(),
                          comicId: entry.comicId.toInt(),
                          chapterTitle: entry.chapterTitle,
                          comicName: entry.comicName,
                          comicCoverUrl: entry.coverUrl,
                        ),
                ),
              );
            },
            onRemove: () => _removeHistory(entry),
          ),
          const SizedBox(height: 10),
        ],
      ],
    );
  }

  Future<void> _removeHistory(ReadingProgressDto entry) async {
    try {
      await removeReadingHistory(
        comicId: entry.comicId,
        chapterId: entry.chapterId,
      );
      if (!mounted) return;
      setState(() {
        _history = _history
            .where((item) => item.chapterId != entry.chapterId)
            .toList(growable: false);
      });
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  Future<void> _clearHistory() async {
    final strings = AppStrings.of(context);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(strings.t('Clear reading history?', '清空阅读历史？')),
        content: Text(
          strings.t(
            'Reading progress for every chapter will be removed. '
                'Downloaded files stay on disk.',
            '所有章节的阅读进度将被删除，已下载的文件不会删除。',
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(strings.t('Cancel', '取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(strings.t('Clear', '清空')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await clearReadingHistory();
      if (!mounted) return;
      setState(() => _history = const []);
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  BigInt get _totalBytes =>
      _comics.fold(BigInt.zero, (sum, comic) => sum + comic.bytes);
}

class _LibraryComicCard extends StatelessWidget {
  const _LibraryComicCard({
    required this.comic,
    required this.selecting,
    required this.isSelected,
    required this.isComicSelected,
    required this.onToggleChapter,
    required this.onToggleComic,
  });

  final LibraryComicDto comic;
  final bool selecting;
  final bool Function(LibraryChapterDto chapter) isSelected;
  final bool isComicSelected;
  final ValueChanged<LibraryChapterDto> onToggleChapter;
  final VoidCallback onToggleComic;

  Future<String> _skipMode() async {
    try {
      final settings = await loadSettings();
      return settings.export_.skipMode;
    } catch (_) {
      return 'skip';
    }
  }

  Future<T> _withBusy<T>(
    BuildContext context,
    Future<T> Function() action,
  ) async {
    unawaited(
      showDialog<void>(
        context: context,
        barrierDismissible: false,
        builder: (_) => const PopScope(
          canPop: false,
          child: Center(child: CircularProgressIndicator()),
        ),
      ),
    );
    try {
      return await action();
    } finally {
      if (context.mounted) {
        Navigator.of(context, rootNavigator: true).pop();
      }
    }
  }

  Future<void> _exportChapter(
    BuildContext context,
    LibraryChapterDto chapter,
    String format,
  ) async {
    final strings = AppStrings.of(context);
    try {
      final mode = await _skipMode();
      if (!context.mounted) return;
      var report = await _withBusy(
        context,
        () => exportChapter(
          comicId: comic.comicId,
          chapterId: chapter.chapterId,
          format: format,
          skipExisting: mode != 'overwrite',
        ),
      );
      if (report.skipped && mode == 'ask' && context.mounted) {
        final overwrite = await showDialog<bool>(
          context: context,
          builder: (dialogContext) => AlertDialog(
            title: Text(strings.t('File already exists', '文件已存在')),
            content: Text(
              strings.t('Overwrite the existing export?', '是否覆盖已有导出文件？'),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.of(dialogContext).pop(false),
                child: Text(strings.t('Cancel', '取消')),
              ),
              FilledButton(
                onPressed: () => Navigator.of(dialogContext).pop(true),
                child: Text(strings.t('Overwrite', '覆盖')),
              ),
            ],
          ),
        );
        if (overwrite != true) return;
        if (!context.mounted) return;
        report = await _withBusy(
          context,
          () => exportChapter(
            comicId: comic.comicId,
            chapterId: chapter.chapterId,
            format: format,
            skipExisting: false,
          ),
        );
      }
      if (!context.mounted) return;
      final folder = File(report.path).parent.path;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              report.skipped
                  ? 'Already exported: ${report.path}'
                  : 'Exported to ${report.path}',
              report.skipped ? '已导出过：${report.path}' : '已导出到 ${report.path}',
            ),
          ),
          action: Platform.isAndroid
              ? SnackBarAction(
                  label: strings.t('Share', '分享'),
                  onPressed: () {
                    SharePlus.instance.share(
                      ShareParams(files: [XFile(report.path)]),
                    );
                  },
                )
              : SnackBarAction(
                  label: strings.t('Open folder', '打开目录'),
                  onPressed: () => openPath(path: folder),
                ),
        ),
      );
    } catch (error) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Export failed: $error', '导出失败：$error')),
        ),
      );
    }
  }

  Future<void> _exportAll(BuildContext context, String format) async {
    final strings = AppStrings.of(context);
    try {
      final mode = await _skipMode();
      if (!context.mounted) return;
      final result = await _withBusy(
        context,
        () => exportComic(
          comicId: comic.comicId,
          chapterIds: Int64List(0),
          format: format,
          skipExisting: mode != 'overwrite',
        ),
      );
      if (!context.mounted) return;
      final exported = result.reports.where((report) => !report.skipped).length;
      final skipped = result.reports.length - exported;
      final paths = result.reports
          .where((report) => !report.skipped)
          .map((report) => report.path)
          .toList();
      final message = result.failures.isEmpty
          ? strings.t(
              'Exported $exported chapter(s), skipped $skipped.',
              '已导出 $exported 个章节，跳过 $skipped 个。',
            )
          : strings.t(
              'Exported $exported, skipped $skipped, failed ${result.failures.length}.',
              '已导出 $exported 个，跳过 $skipped 个，失败 ${result.failures.length} 个。',
            );
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(message), action: _exportAction(strings, paths)),
      );
    } catch (error) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(strings.t('Export failed: $error', '导出失败：$error')),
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
      color: selecting && isComicSelected ? scheme.secondaryContainer : null,
      child: ExpansionTile(
        shape: const Border(),
        collapsedShape: const Border(),
        trailing: selecting
            ? Checkbox(
                value: isComicSelected,
                onChanged: (_) => onToggleComic(),
              )
            : null,
        leading: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: SizedBox(
            width: 44,
            height: 58,
            child: _LibraryCover(comic: comic),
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
          if (!selecting && comic.chapters.any((chapter) => chapter.completed))
            Align(
              alignment: Alignment.centerRight,
              child: Wrap(
                spacing: 4,
                children: [
                  TextButton.icon(
                    onPressed: () => _exportAll(context, 'cbz'),
                    icon: const Icon(Icons.archive_outlined, size: 18),
                    label: Text(strings.t('All CBZ', '全部 CBZ')),
                  ),
                  TextButton.icon(
                    onPressed: () => _exportAll(context, 'pdf'),
                    icon: const Icon(Icons.picture_as_pdf_outlined, size: 18),
                    label: Text(strings.t('All PDF', '全部 PDF')),
                  ),
                ],
              ),
            ),
          for (final chapter in comic.chapters)
            ListTile(
              dense: true,
              selected: selecting && isSelected(chapter),
              leading: selecting
                  ? Checkbox(
                      value: isSelected(chapter),
                      onChanged: (_) => onToggleChapter(chapter),
                    )
                  : Icon(
                      chapter.completed
                          ? Icons.check_circle_outline
                          : Icons.incomplete_circle,
                      color: chapter.completed
                          ? scheme.primary
                          : scheme.outline,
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
              trailing: selecting
                  ? null
                  : Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        PopupMenuButton<String>(
                          tooltip: strings.t('Export', '导出'),
                          enabled: chapter.completed,
                          onSelected: (format) =>
                              _exportChapter(context, chapter, format),
                          itemBuilder: (context) => [
                            PopupMenuItem(
                              value: 'cbz',
                              child: Text(strings.t('Export CBZ', '导出 CBZ')),
                            ),
                            PopupMenuItem(
                              value: 'pdf',
                              child: Text(strings.t('Export PDF', '导出 PDF')),
                            ),
                          ],
                          icon: const Icon(Icons.archive_outlined, size: 20),
                        ),
                        const Icon(Icons.chevron_right),
                      ],
                    ),
              onLongPress: () => onToggleChapter(chapter),
              onTap: () {
                if (selecting) {
                  onToggleChapter(chapter);
                  return;
                }
                Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => ComicDetailPage(
                      comicId: comic.comicId.toInt(),
                      initialName: comic.name,
                      initialCoverUrl: comic.coverUrl,
                      localComic: comic,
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

class _LibraryCover extends StatelessWidget {
  const _LibraryCover({required this.comic});

  final LibraryComicDto comic;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final local = comic.localCoverPath;
    Widget placeholder() => ColoredBox(
      color: scheme.surfaceContainerHighest,
      child: Icon(Icons.menu_book_outlined, color: scheme.onSurfaceVariant),
    );
    if (local != null && local.isNotEmpty) {
      return FadeImage(
        image: FileImage(File(local)),
        fit: BoxFit.cover,
        errorBuilder: (context, error, stack) => placeholder(),
      );
    }
    if (comic.coverUrl.isEmpty) return placeholder();
    return FadeNetworkImage(
      comic.coverUrl,
      fit: BoxFit.cover,
      errorBuilder: (context, error, stack) => placeholder(),
    );
  }
}

class _LibraryGrid extends StatelessWidget {
  const _LibraryGrid({
    required this.comics,
    required this.columns,
    required this.onTap,
    required this.onMore,
  });

  final List<LibraryComicDto> comics;
  final int columns;
  final ValueChanged<LibraryComicDto> onTap;
  final ValueChanged<LibraryComicDto> onMore;

  @override
  Widget build(BuildContext context) {
    return GridView.builder(
      shrinkWrap: true,
      physics: const NeverScrollableScrollPhysics(),
      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
        crossAxisCount: columns,
        crossAxisSpacing: 10,
        mainAxisSpacing: 10,
        childAspectRatio: 0.62,
      ),
      itemCount: comics.length,
      itemBuilder: (context, index) {
        final comic = comics[index];
        final completed = comic.chapters
            .where((chapter) => chapter.completed)
            .length;
        final scheme = Theme.of(context).colorScheme;
        return Card(
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: () => onTap(comic),
            onLongPress: () => onMore(comic),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: SizedBox(
                    width: double.infinity,
                    child: _LibraryCover(comic: comic),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(10, 8, 10, 10),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        comic.name.isEmpty
                            ? 'Comic ${comic.comicId}'
                            : comic.name,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.titleSmall,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        AppStrings.of(context).t(
                          '$completed/${comic.chapters.length} · ${_formatBytes(comic.bytes)}',
                          '$completed/${comic.chapters.length} 章 · ${_formatBytes(comic.bytes)}',
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.bodySmall
                            ?.copyWith(color: scheme.onSurfaceVariant),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
      },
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
            style: Theme.of(context).textTheme.bodyMedium
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

class _HistoryCard extends StatelessWidget {
  const _HistoryCard({
    required this.entry,
    required this.comic,
    required this.onOpen,
    required this.onRemove,
  });

  final ReadingProgressDto entry;
  final LibraryComicDto? comic;
  final VoidCallback onOpen;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    final theme = Theme.of(context);

    final comicName = entry.comicName.isNotEmpty
        ? entry.comicName
        : (comic?.name.isNotEmpty ?? false)
        ? comic!.name
        : strings.t('Comic ${entry.comicId}', '漫画 ${entry.comicId}');
    final detailView = entry.chapterId.toInt() == 0;
    var chapterTitle = detailView
        ? strings.t('Comic details', '浏览详情')
        : entry.chapterTitle;
    if (!detailView && chapterTitle.isEmpty && comic != null) {
      for (final chapter in comic!.chapters) {
        if (chapter.chapterId == entry.chapterId) {
          chapterTitle = chapter.title;
          break;
        }
      }
    }
    if (!detailView && chapterTitle.isEmpty) {
      chapterTitle = strings.t(
        'Chapter ${entry.chapterId}',
        '章节 ${entry.chapterId}',
      );
    }
    final coverUrl = entry.coverUrl.isNotEmpty
        ? entry.coverUrl
        : (comic?.coverUrl ?? '');
    final total = entry.total == 0 ? 1 : entry.total;
    final progress = ((entry.page + 1) / total).clamp(0.0, 1.0);

    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onOpen,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(12, 12, 4, 12),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: SizedBox(
                  width: 52,
                  height: 70,
                  child: coverUrl.isEmpty
                      ? ColoredBox(
                          color: scheme.surfaceContainerHighest,
                          child: Icon(
                            Icons.history,
                            color: scheme.onSurfaceVariant,
                          ),
                        )
                      : FadeNetworkImage(
                          coverUrl,
                          fit: BoxFit.cover,
                          errorBuilder: (context, error, stack) => ColoredBox(
                            color: scheme.surfaceContainerHighest,
                            child: Icon(
                              Icons.history,
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ),
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      comicName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.titleMedium,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      chapterTitle,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                    if (!detailView) ...[
                      const SizedBox(height: 8),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(999),
                        child: LinearProgressIndicator(
                          value: progress,
                          minHeight: 4,
                          backgroundColor: scheme.surfaceContainerHighest,
                        ),
                      ),
                    ],
                    const SizedBox(height: 4),
                    Text(
                      detailView
                          ? _formatTime(entry.updatedAt.toInt())
                          : strings.t(
                              'page ${entry.page + 1}/${entry.total} · ${_formatTime(entry.updatedAt.toInt())}',
                              '第 ${entry.page + 1}/${entry.total} 页 · ${_formatTime(entry.updatedAt.toInt())}',
                            ),
                      style: theme.textTheme.labelSmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: strings.t('Remove from history', '从历史中删除'),
                onPressed: onRemove,
                icon: const Icon(Icons.delete_outline, size: 20),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _BookmarkCard extends StatelessWidget {
  const _BookmarkCard({
    required this.bookmark,
    required this.onOpen,
    required this.onRemove,
  });

  final BookmarkDto bookmark;
  final VoidCallback onOpen;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    final detailView = bookmark.chapterId.toInt() == 0;
    final chapterView = !detailView && bookmark.page == 0;
    final label = detailView
        ? strings.t('Comic bookmark', '漫画书签')
        : chapterView
        ? strings.t('Chapter bookmark', '章节书签')
        : strings.t('Page ${bookmark.page + 1}', '第 ${bookmark.page + 1} 页');
    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onOpen,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(12, 12, 4, 12),
          child: Row(
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: SizedBox(
                  width: 52,
                  height: 70,
                  child: bookmark.coverUrl.isEmpty
                      ? ColoredBox(
                          color: scheme.surfaceContainerHighest,
                          child: Icon(
                            Icons.bookmark,
                            color: scheme.onSurfaceVariant,
                          ),
                        )
                      : FadeNetworkImage(
                          bookmark.coverUrl,
                          fit: BoxFit.cover,
                          errorBuilder: (context, error, stack) => ColoredBox(
                            color: scheme.surfaceContainerHighest,
                            child: Icon(
                              Icons.bookmark,
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ),
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      bookmark.comicName.isEmpty
                          ? strings.t(
                              'Comic ${bookmark.comicId}',
                              '漫画 ${bookmark.comicId}',
                            )
                          : bookmark.comicName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 3),
                    Text(
                      bookmark.chapterTitle.isEmpty
                          ? label
                          : '${bookmark.chapterTitle} · $label',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall
                          ?.copyWith(color: scheme.onSurfaceVariant),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      _formatTime(bookmark.createdAt.toInt()),
                      style: Theme.of(context).textTheme.labelSmall
                          ?.copyWith(color: scheme.onSurfaceVariant),
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: strings.t('Remove bookmark', '删除书签'),
                onPressed: onRemove,
                icon: const Icon(Icons.delete_outline, size: 20),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _EmptyBookmarks extends StatelessWidget {
  const _EmptyBookmarks({required this.strings});

  final AppStrings strings;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 64),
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
              Icons.bookmark_border,
              size: 38,
              color: scheme.onSecondaryContainer,
            ),
          ),
          const SizedBox(height: 20),
          Text(
            strings.t('No bookmarks yet', '还没有书签'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 6),
          Text(
            strings.t('Add one from the reader toolbar.', '可在阅读器工具栏添加书签。'),
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

class _EmptyHistory extends StatelessWidget {
  const _EmptyHistory({required this.strings});

  final AppStrings strings;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 64),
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
              Icons.history,
              size: 38,
              color: scheme.onSecondaryContainer,
            ),
          ),
          const SizedBox(height: 20),
          Text(
            strings.t('No reading history yet', '还没有阅读历史'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 6),
          Text(
            strings.t('Chapters you read will appear here.', '读过的章节会显示在这里。'),
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

String _formatTime(int unixSeconds) {
  if (unixSeconds <= 0) return '';
  final time = DateTime.fromMillisecondsSinceEpoch(unixSeconds * 1000);
  final now = DateTime.now();
  final diff = now.difference(time);
  if (diff.inMinutes < 1) return 'now';
  if (diff.inHours < 1) return '${diff.inMinutes}m';
  if (diff.inDays < 1) return '${diff.inHours}h';
  if (diff.inDays < 7) return '${diff.inDays}d';
  String two(int value) => value.toString().padLeft(2, '0');
  return '${time.year}-${two(time.month)}-${two(time.day)}';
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
