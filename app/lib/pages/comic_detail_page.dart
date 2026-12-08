import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/widgets/fade_image.dart';
import 'package:m18c/download/download_service.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/tag_search_sheet.dart';
import 'package:m18c/reader/chapter_reader_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/selection_bar.dart';

class ComicDetailPage extends StatefulWidget {
  const ComicDetailPage({
    super.key,
    required this.comicId,
    this.initialName,
    this.initialCoverUrl,
    this.localComic,
  });

  final int comicId;
  final String? initialName;
  final String? initialCoverUrl;
  final LibraryComicDto? localComic;

  @override
  State<ComicDetailPage> createState() => _ComicDetailPageState();
}

class _ComicDetailPageState extends State<ComicDetailPage> {
  final _scrollController = ScrollController();
  ComicDetailDto? _comic;
  List<SearchComicDto> _related = const [];
  bool _relatedLoading = false;
  bool _relatedLoadingMore = false;
  bool _relatedHasMore = false;
  int _relatedPage = 0;
  String? _relatedAuthor;
  bool _offline = false;
  String? _error;
  bool _loading = true;
  bool _queueing = false;
  bool _favorite = false;
  bool _selectingChapters = false;
  bool _chaptersExpanded = false;
  bool _viewRecorded = false;
  List<BookmarkDto> _bookmarks = const [];
  final _selectedChapters = <int>{};

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
    _load();
    unawaited(_loadBookmarks());
  }

  @override
  void dispose() {
    _scrollController
      ..removeListener(_onScroll)
      ..dispose();
    super.dispose();
  }

  Future<void> _loadBookmarks() async {
    try {
      final bookmarks = await listBookmarks();
      if (!mounted) return;
      setState(() => _bookmarks = bookmarks);
    } catch (_) {
      // Bookmarks are optional.
    }
  }

  bool get _comicBookmarked => _bookmarks.any(
    (bookmark) =>
        bookmark.comicId == widget.comicId &&
        bookmark.chapterId.toInt() == 0 &&
        bookmark.page == 0,
  );

  Future<void> _toggleComicBookmark() async {
    final comic = _comic;
    if (comic == null) return;
    try {
      if (_comicBookmarked) {
        await removeBookmark(comicId: comic.id, chapterId: 0, page: 0);
      } else {
        await addBookmark(
          comicId: comic.id,
          chapterId: 0,
          page: 0,
          comicName: comic.name,
          chapterTitle: '',
          coverUrl: comic.coverUrl,
        );
      }
      RefreshFlags.instance.markLibraryDirty();
      await _loadBookmarks();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            _comicBookmarked
                ? AppStrings.of(context).t('Bookmark added', '已加入书签')
                : AppStrings.of(context).t('Bookmark removed', '已删除书签'),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  void _onScroll() {
    if (!_relatedHasMore ||
        _relatedLoadingMore ||
        _relatedAuthor == null ||
        !_scrollController.hasClients) {
      return;
    }
    final position = _scrollController.position;
    if (position.pixels >= position.maxScrollExtent - 400) {
      unawaited(_loadAuthorRelated(_relatedAuthor!, page: _relatedPage + 1));
    }
  }

  Future<void> _load() async {
    final local = widget.localComic;
    setState(() {
      _loading = local == null;
      _error = null;
      if (local != null) {
        _comic = _localDetail(local);
        _offline = true;
        _favorite = false;
        _related = const [];
        _recordView(_comic!);
      }
    });
    try {
      final comic = await getComic(id: widget.comicId);
      if (!mounted) return;
      final merged = local == null ? comic : _mergeLocal(comic, local);
      String? author;
      for (final item in comic.author) {
        if (item.trim().isNotEmpty) {
          author = item;
          break;
        }
      }
      setState(() {
        _comic = merged;
        _favorite = comic.isFavorite;
        _related = comic.related;
        _relatedPage = 0;
        _relatedHasMore = false;
        _relatedAuthor = author;
        _offline = local != null;
      });
      _recordView(merged);
      if (comic.related.isEmpty && author != null) {
        unawaited(_loadAuthorRelated(author, page: 1));
      }
    } catch (error) {
      if (!mounted) return;
      if (local != null) {
        setState(() {
          _comic = _localDetail(local);
          _related = const [];
          _offline = true;
          _error = null;
        });
      } else {
        setState(() => _error = error.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  void _recordView(ComicDetailDto comic) {
    if (_viewRecorded) return;
    _viewRecorded = true;
    unawaited(
      recordComicView(
        comicId: comic.id,
        comicName: comic.name,
        coverUrl: comic.coverUrl,
      ).catchError((Object _) {}),
    );
  }

  ComicDetailDto _localDetail(LibraryComicDto comic) {
    return ComicDetailDto(
      id: comic.comicId,
      name: comic.name.isEmpty ? 'Comic ${comic.comicId}' : comic.name,
      author: const [],
      tags: const [],
      description: '',
      coverUrl: comic.coverUrl,
      chapters: [
        for (var index = 0; index < comic.chapters.length; index++)
          ChapterDto(
            id: comic.chapters[index].chapterId,
            title: comic.chapters[index].title.isEmpty
                ? 'Chapter ${comic.chapters[index].chapterId}'
                : comic.chapters[index].title,
            order: index + 1,
          ),
      ],
      related: const [],
      isFavorite: false,
    );
  }

  ComicDetailDto _mergeLocal(ComicDetailDto remote, LibraryComicDto local) {
    final localDetail = _localDetail(local);
    return ComicDetailDto(
      id: localDetail.id,
      name: localDetail.name,
      author: remote.author,
      tags: remote.tags,
      description: remote.description,
      coverUrl: localDetail.coverUrl.isEmpty
          ? remote.coverUrl
          : localDetail.coverUrl,
      chapters: localDetail.chapters,
      related: remote.related,
      isFavorite: remote.isFavorite,
    );
  }

  Future<void> _loadAuthorRelated(String author, {required int page}) async {
    if (_relatedLoading || _relatedLoadingMore) return;
    setState(() {
      if (page == 1) {
        _relatedLoading = true;
      } else {
        _relatedLoadingMore = true;
      }
    });
    try {
      final result = await searchComics(
        keyword: author,
        page: page,
        sort: 'views',
      );
      if (!mounted) return;
      final filtered = result.comics
          .where((comic) => comic.id.toInt() != widget.comicId)
          .toList(growable: false);
      setState(() {
        _related = page == 1 ? filtered : [..._related, ...filtered];
        _relatedPage = page;
        final total = result.total.toInt();
        _relatedHasMore = total > 0 && page * 80 < total;
      });
    } catch (_) {
      if (mounted) setState(() => _relatedHasMore = false);
    } finally {
      if (mounted) {
        setState(() {
          _relatedLoading = false;
          _relatedLoadingMore = false;
        });
      }
    }
  }

  Future<void> _downloadAll() async {
    final comic = _comic;
    if (comic == null) return;
    await DownloadService.ensureNotificationPermission();
    if (!mounted) return;
    setState(() => _queueing = true);
    try {
      final ids = await enqueueComicDownload(
        comicId: comic.id,
        chapterIds: Int64List(0),
      );
      if (!mounted) return;
      final strings = AppStrings.of(context);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Queued ${ids.length} chapter(s). Open Downloads to track progress.',
              '已加入 ${ids.length} 个章节，可在下载页查看进度。',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(context)
                .t('Could not queue download: $error', '加入下载失败：$error'),
          ),
        ),
      );
    } finally {
      if (mounted) setState(() => _queueing = false);
    }
  }

  Future<void> _downloadChapter(
    ComicDetailDto comic,
    ChapterDto chapter,
  ) async {
    await DownloadService.ensureNotificationPermission();
    if (!mounted) return;
    try {
      await enqueueChapterDownload(
        comicId: comic.id,
        comicName: comic.name,
        coverUrl: comic.coverUrl,
        chapterId: chapter.id,
        chapterTitle: chapter.title,
      );
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(context)
                .t('Queued ${chapter.title}.', '已加入下载：${chapter.title}。'),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(context)
                .t('Could not queue chapter: $error', '加入章节下载失败：$error'),
          ),
        ),
      );
    }
  }

  void _toggleChapterSelection(int chapterId) {
    setState(() {
      if (!_selectedChapters.add(chapterId)) {
        _selectedChapters.remove(chapterId);
      }
      _selectingChapters = _selectedChapters.isNotEmpty;
    });
  }

  void _selectAllChapters(ComicDetailDto comic) {
    setState(() {
      _selectedChapters
        ..clear()
        ..addAll(comic.chapters.map((chapter) => chapter.id.toInt()));
      _selectingChapters = _selectedChapters.isNotEmpty;
    });
  }

  void _exitChapterSelection() {
    setState(() {
      _selectedChapters.clear();
      _selectingChapters = false;
    });
  }

  Future<void> _downloadSelected(ComicDetailDto comic) async {
    if (_selectedChapters.isEmpty) return;
    await DownloadService.ensureNotificationPermission();
    if (!mounted) return;
    setState(() => _queueing = true);
    try {
      final ids = await enqueueComicDownload(
        comicId: comic.id,
        chapterIds: Int64List.fromList(_selectedChapters.toList()),
      );
      if (!mounted) return;
      _exitChapterSelection();
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(
              context,
            ).t('Queued ${ids.length} chapter(s).', '已加入 ${ids.length} 个章节。'),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            AppStrings.of(context)
                .t('Could not queue chapters: $error', '加入章节下载失败：$error'),
          ),
        ),
      );
    } finally {
      if (mounted) setState(() => _queueing = false);
    }
  }

  Future<void> _toggleFavorite() async {
    final comic = _comic;
    if (comic == null) return;
    final strings = AppStrings.of(context);
    try {
      await toggleFavorite(comicId: comic.id);
      RefreshFlags.instance.markFavoritesDirty();
      if (!mounted) return;
      setState(() => _favorite = !_favorite);
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Favorite failed (login required?): $error',
              '收藏失败（可能需要登录）：$error',
            ),
          ),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final title =
        _comic?.name ??
        widget.initialName ??
        strings.t('Comic ${widget.comicId}', '漫画 ${widget.comicId}');
    return Scaffold(
      appBar: AppBar(
        title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
        actions: [
          IconButton(
            tooltip: strings.t('Favorite', '收藏'),
            onPressed: _comic == null ? null : _toggleFavorite,
            icon: Icon(
              _favorite ? Icons.favorite : Icons.favorite_border,
              color: _favorite ? Theme.of(context).colorScheme.primary : null,
            ),
          ),
          IconButton(
            tooltip: strings.t('Bookmark this comic', '收藏这部漫画为书签'),
            onPressed: _comic == null ? null : _toggleComicBookmark,
            icon: Icon(
              _comicBookmarked ? Icons.bookmark : Icons.bookmark_border,
              color: _comicBookmarked
                  ? Theme.of(context).colorScheme.primary
                  : null,
            ),
          ),
          IconButton(
            tooltip: strings.t('Download all chapters', '下载全部章节'),
            onPressed: _comic == null || _queueing ? null : _downloadAll,
            icon: _queueing
                ? const SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : const Icon(Icons.download_outlined),
          ),
        ],
      ),
      body: _buildBody(context),
    );
  }

  Widget _buildBody(BuildContext context) {
    final strings = AppStrings.of(context);
    if (_loading && _comic == null) {
      return const Center(child: CircularProgressIndicator());
    }

    if (_error != null && _comic == null) {
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 520),
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Card(
              color: Theme.of(context).colorScheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(20),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(Icons.error_outline, size: 40),
                    const SizedBox(height: 12),
                    Text(strings.t('Failed to load comic', '加载漫画失败')),
                    const SizedBox(height: 8),
                    SelectableText(_error!, textAlign: TextAlign.center),
                    const SizedBox(height: 16),
                    FilledButton.icon(
                      onPressed: _load,
                      icon: const Icon(Icons.refresh),
                      label: Text(strings.t('Retry', '重试')),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    }

    final comic = _comic!;
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(
        controller: _scrollController,
        padding: const EdgeInsets.all(16),
        children: [
          _Header(comic: comic),
          if (_offline) ...[
            const SizedBox(height: 10),
            Card(
              child: ListTile(
                leading: const Icon(Icons.cloud_off_outlined),
                title: Text(strings.t('Local details', '本地详情')),
                subtitle: Text(
                  strings.t(
                    'Using the downloaded chapter list from your library.',
                    '使用本地库存中的已下载章节列表。',
                  ),
                ),
              ),
            ),
          ],
          const SizedBox(height: 16),
          if (comic.description.trim().isNotEmpty) ...[
            _SectionTitle(
              title: strings.t('Description', '简介'),
              trailing: strings.t(
                '${comic.tags.length} tags',
                '${comic.tags.length} 个标签',
              ),
            ),
            const SizedBox(height: 8),
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: SelectableText(
                  comic.description,
                  style: Theme.of(context).textTheme.bodyMedium,
                ),
              ),
            ),
            const SizedBox(height: 16),
          ],
          _SectionTitle(
            title: strings.t('Chapters', '章节'),
            trailing: '${comic.chapters.length}',
          ),
          const SizedBox(height: 8),
          if (_selectingChapters) ...[
            SelectionBar(
              count: _selectedChapters.length,
              onClose: _exitChapterSelection,
              onSelectAll: () => _selectAllChapters(comic),
              actions: [
                IconButton(
                  tooltip: strings.t('Download selected', '下载所选'),
                  onPressed: _queueing ? null : () => _downloadSelected(comic),
                  icon: _queueing
                      ? const SizedBox(
                          width: 20,
                          height: 20,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.download_outlined),
                ),
              ],
            ),
            const SizedBox(height: 8),
          ],
          if (comic.chapters.isEmpty)
            Card(
              child: ListTile(
                leading: const Icon(Icons.info_outline),
                title: Text(
                  strings.t('No chapters returned by the API', '接口没有返回章节'),
                ),
              ),
            )
          else
            AnimatedSize(
              duration: const Duration(milliseconds: 220),
              curve: Curves.easeOut,
              child: Column(
                children: [
                  for (final chapter
                      in (_chaptersExpanded
                          ? comic.chapters
                          : comic.chapters.take(5)))
                    Card(
                      clipBehavior: Clip.antiAlias,
                      color: _selectedChapters.contains(chapter.id.toInt())
                          ? Theme.of(context).colorScheme.secondaryContainer
                          : null,
                      child: ListTile(
                        leading: _selectingChapters
                            ? Checkbox(
                                value: _selectedChapters.contains(
                                  chapter.id.toInt(),
                                ),
                                onChanged: (_) =>
                                    _toggleChapterSelection(chapter.id.toInt()),
                              )
                            : CircleAvatar(child: Text('${chapter.order}')),
                        title: Text(
                          chapter.title,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text(
                          strings.t(
                            'chapter id ${chapter.id}',
                            '章节 ID ${chapter.id}',
                          ),
                        ),
                        trailing: _selectingChapters
                            ? null
                            : Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  IconButton(
                                    tooltip: strings.t(
                                      'Download chapter',
                                      '下载章节',
                                    ),
                                    onPressed: () =>
                                        _downloadChapter(comic, chapter),
                                    icon: const Icon(
                                      Icons.download_outlined,
                                      size: 20,
                                    ),
                                  ),
                                  const Icon(Icons.chevron_right),
                                ],
                              ),
                        onLongPress: () =>
                            _toggleChapterSelection(chapter.id.toInt()),
                        onTap: () {
                          if (_selectingChapters) {
                            _toggleChapterSelection(chapter.id.toInt());
                            return;
                          }
                          Navigator.of(context).push(
                            MaterialPageRoute<void>(
                              builder: (_) => ChapterReaderPage(
                                chapterId: chapter.id.toInt(),
                                comicId: comic.id.toInt(),
                                chapterTitle: chapter.title,
                                comicName: comic.name,
                                comicCoverUrl: comic.coverUrl,
                                chapters: comic.chapters,
                              ),
                            ),
                          );
                        },
                      ),
                    ),
                ],
              ),
            ),
          if (comic.chapters.length > 5)
            Center(
              child: TextButton.icon(
                onPressed: () =>
                    setState(() => _chaptersExpanded = !_chaptersExpanded),
                icon: Icon(
                  _chaptersExpanded ? Icons.expand_less : Icons.expand_more,
                ),
                label: Text(
                  _chaptersExpanded
                      ? strings.t('Collapse', '收起')
                      : strings.t(
                          'Show all ${comic.chapters.length} chapters',
                          '展开全部 ${comic.chapters.length} 章',
                        ),
                ),
              ),
            ),
          if (_related.isNotEmpty || _relatedLoading) ...[
            const SizedBox(height: 24),
            _SectionTitle(
              title: strings.t('Related', '相关推荐'),
              trailing: _relatedLoading ? null : '${_related.length}',
            ),
            const SizedBox(height: 8),
            if (_relatedLoading && _related.isEmpty)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 24),
                child: Center(child: CircularProgressIndicator()),
              )
            else
              ComicList(
                comics: _related,
                columns: columnsFor(
                  SettingsScope.of(context),
                  ComicSurface.related,
                  context,
                ),
                onTap: (comic) {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => ComicDetailPage(
                        comicId: comic.id.toInt(),
                        initialName: comic.name,
                        initialCoverUrl: comic.coverUrl,
                      ),
                    ),
                  );
                },
              ),
            if (_relatedLoadingMore)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Center(
                  child: SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  ),
                ),
              )
            else if (_relatedHasMore)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(
                  strings.t('Scroll down to load more.', '继续向下滚动加载更多。'),
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: Theme.of(context).colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
          ],
          const SizedBox(height: 32),
        ],
      ),
    );
  }
}

class _Header extends StatelessWidget {
  const _Header({required this.comic});

  final ComicDetailDto comic;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final scheme = Theme.of(context).colorScheme;
    final theme = Theme.of(context);

    final cover = ClipRRect(
      borderRadius: BorderRadius.circular(16),
      child: SizedBox(
        width: 150,
        height: 200,
        child: FadeNetworkImage(
          comic.coverUrl,
          fit: BoxFit.cover,
          errorBuilder: (context, error, stack) => ColoredBox(
            color: scheme.surfaceContainerHighest,
            child: Icon(
              Icons.image_not_supported_outlined,
              color: scheme.onSurfaceVariant,
            ),
          ),
        ),
      ),
    );

    final info = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(comic.name, style: theme.textTheme.headlineSmall),
        const SizedBox(height: 8),
        if (comic.author.isNotEmpty)
          Wrap(
            spacing: 4,
            runSpacing: 2,
            children: [
              for (final author in comic.author)
                TextButton(
                  style: TextButton.styleFrom(
                    padding: const EdgeInsets.symmetric(horizontal: 4),
                    minimumSize: Size.zero,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                  onPressed: () =>
                      showAuthorSearchSheet(context: context, author: author),
                  child: Text(
                    author,
                    style: theme.textTheme.titleSmall?.copyWith(
                      color: scheme.primary,
                    ),
                  ),
                ),
            ],
          ),
        const SizedBox(height: 12),
        if (comic.tags.isNotEmpty)
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final tag in comic.tags)
                ActionChip(
                  label: Text(tag),
                  visualDensity: VisualDensity.compact,
                  onPressed: () =>
                      showTagSearchSheet(context: context, tag: tag),
                ),
            ],
          ),
        const SizedBox(height: 12),
        Row(
          children: [
            Icon(
              Icons.menu_book_outlined,
              size: 18,
              color: scheme.onSurfaceVariant,
            ),
            const SizedBox(width: 6),
            Text(
              strings.t(
                '${comic.chapters.length} ${comic.chapters.length == 1 ? 'chapter' : 'chapters'}',
                '${comic.chapters.length} 章',
              ),
              style: theme.textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(width: 16),
            InkWell(
              borderRadius: BorderRadius.circular(8),
              onTap: () async {
                await Clipboard.setData(ClipboardData(text: '${comic.id}'));
                if (!context.mounted) return;
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text(
                      strings.t(
                        'Copied JM ID ${comic.id}',
                        '已复制 JM ID ${comic.id}',
                      ),
                    ),
                  ),
                );
              },
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 2),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(Icons.tag, size: 18, color: scheme.onSurfaceVariant),
                    const SizedBox(width: 6),
                    Text(
                      '${comic.id}',
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                    const SizedBox(width: 4),
                    Icon(Icons.copy, size: 14, color: scheme.onSurfaceVariant),
                  ],
                ),
              ),
            ),
          ],
        ),
      ],
    );

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: LayoutBuilder(
          builder: (context, constraints) {
            if (constraints.maxWidth < 520) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Center(child: cover),
                  const SizedBox(height: 16),
                  info,
                ],
              );
            }
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                cover,
                const SizedBox(width: 20),
                Expanded(child: info),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _SectionTitle extends StatelessWidget {
  const _SectionTitle({required this.title, this.trailing});

  final String title;
  final String? trailing;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Text(title, style: Theme.of(context).textTheme.titleLarge),
        const Spacer(),
        if (trailing != null)
          Text(
            trailing!,
            style: Theme.of(context).textTheme.labelMedium?.copyWith(
              color: Theme.of(context).colorScheme.onSurfaceVariant,
            ),
          ),
      ],
    );
  }
}
