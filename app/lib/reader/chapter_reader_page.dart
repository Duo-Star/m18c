import 'dart:async';
import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/reader/continuous_reader_view.dart';
import 'package:m18c/reader/paged_reader_view.dart';
import 'package:m18c/reader/reader_page_image.dart';
import 'package:m18c/reader/reader_settings.dart';
import 'package:m18c/reader/reader_settings_sheet.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/page_scrubber.dart';
import 'package:scrollable_positioned_list/scrollable_positioned_list.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

class ChapterReaderPage extends StatefulWidget {
  const ChapterReaderPage({
    super.key,
    required this.chapterId,
    this.comicId = 0,
    this.chapterTitle,
    this.comicName,
    this.comicCoverUrl,
    this.initialPage,
    this.chapters,
  });

  final int chapterId;
  final int comicId;
  final String? chapterTitle;
  final String? comicName;
  final String? comicCoverUrl;
  final int? initialPage;
  final List<ChapterDto>? chapters;

  @override
  State<ChapterReaderPage> createState() => _ChapterReaderPageState();
}

class _ChapterReaderPageState extends State<ChapterReaderPage> {
  final _pageController = PageController();
  final _itemScrollController = ItemScrollController();
  final _positionsListener = ItemPositionsListener.create();
  final _pageCache = <int, Future<String>>{};
  final _requestIds = <int, int>{};
  int _nextRequestId = 1;

  Timer? _hideTimer;
  Timer? _saveTimer;
  Timer? _previewTimer;
  Timer? _positionsTimer;
  Timer? _settingsTimer;
  int? _pendingPreview;

  ReaderChapterDto? _chapter;
  List<BookmarkDto> _bookmarks = const [];
  ReaderSettingsDto _reader = defaultReaderSettings;
  ReaderMode _mode = ReaderMode.paged;
  bool _modeReady = false;
  String? _error;
  bool _loading = true;
  bool _chromeVisible = true;
  int _currentPage = 0;
  bool _doublePage = false;
  bool _openingNext = false;
  String? _appliedBackground;

  @override
  void initState() {
    super.initState();
    _positionsListener.itemPositions.addListener(_onPositionsChanged);
    SystemChrome.setEnabledSystemUIMode(SystemUiMode.immersiveSticky);
    _loadChapter();
  }

  @override
  void dispose() {
    _hideTimer?.cancel();
    _saveTimer?.cancel();
    _previewTimer?.cancel();
    _positionsTimer?.cancel();
    _settingsTimer?.cancel();
    _positionsListener.itemPositions.removeListener(_onPositionsChanged);
    _cancelAllPageLoads();
    _saveProgress();
    _pageController.dispose();
    unawaited(WakelockPlus.disable().catchError((Object _) {}));
    SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
    SystemChrome.setSystemUIOverlayStyle(const SystemUiOverlayStyle());
    super.dispose();
  }

  Future<void> _loadChapter() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final chapter = await getChapterForReading(
        comicId: widget.comicId,
        chapterId: widget.chapterId,
      );
      final progress = await getReadingProgress(
        comicId: widget.comicId,
        chapterId: widget.chapterId,
      );
      var reader = defaultReaderSettings;
      try {
        reader = (await loadSettings()).reader;
      } catch (_) {
        // Reader preferences are optional; keep defaults.
      }
      if (!mounted) return;

      final start =
          progress != null &&
              progress.page > 0 &&
              progress.page < chapter.images.length
          ? progress.page
          : 0;

      _cancelAllPageLoads();
      setState(() {
        _chapter = chapter;
        _reader = reader;
        _currentPage = start;
        _pageCache.clear();
        _modeReady = false;
      });

      _applyKeepAwake();
      unawaited(_loadBookmarks());
      _prefetchRange(start, start + 1);
      if (start > 0 && _mode == ReaderMode.paged) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (_pageController.hasClients) {
            _pageController.jumpToPage(_doublePage ? start ~/ 2 : start);
          }
        });
      }
      _scheduleHideChrome();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  ReaderPalette get _palette => ReaderPalette.from(_reader.background);

  Future<void> _loadBookmarks() async {
    try {
      final bookmarks = await listBookmarks();
      if (!mounted) return;
      setState(() => _bookmarks = bookmarks);
    } catch (_) {
      // Bookmarks are optional.
    }
  }

  bool _hasBookmark(int chapterId, int page) {
    return _bookmarks.any(
      (bookmark) =>
          bookmark.comicId.toInt() == widget.comicId &&
          bookmark.chapterId.toInt() == chapterId &&
          bookmark.page == page,
    );
  }

  Future<void> _toggleBookmark({
    required int chapterId,
    required int page,
    required String chapterTitle,
  }) async {
    final existing = _hasBookmark(chapterId, page);
    try {
      if (existing) {
        await removeBookmark(
          comicId: widget.comicId,
          chapterId: chapterId,
          page: page,
        );
      } else {
        await addBookmark(
          comicId: widget.comicId,
          chapterId: chapterId,
          page: page,
          comicName: widget.comicName ?? '',
          chapterTitle: chapterTitle,
          coverUrl: widget.comicCoverUrl ?? '',
        );
      }
      RefreshFlags.instance.markLibraryDirty();
      await _loadBookmarks();
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            existing
                ? AppStrings.of(context).t('Bookmark removed', '已删除书签')
                : AppStrings.of(context).t('Bookmark added', '已添加书签'),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  Future<void> _showBookmarkMenu() async {
    final chapter = _chapter;
    if (chapter == null) return;
    final title = widget.chapterTitle ?? chapter.title;
    final pageSaved = _hasBookmark(widget.chapterId, _currentPage);
    final chapterSaved = _hasBookmark(widget.chapterId, 0);
    final comicSaved = _hasBookmark(0, 0);
    final scheme = Theme.of(context).colorScheme;
    Widget tile({
      required IconData icon,
      required bool saved,
      required String label,
      required String value,
      required String subtitle,
    }) {
      return ListTile(
        leading: Icon(
          saved ? Icons.bookmark : icon,
          color: saved ? scheme.primary : null,
        ),
        title: Text(label),
        subtitle: Text(subtitle),
        trailing: saved
            ? Icon(Icons.check_circle, color: scheme.primary, size: 20)
            : null,
        onTap: () => Navigator.of(context).pop(value),
      );
    }

    final action = await showModalBottomSheet<String>(
      context: context,
      showDragHandle: true,
      builder: (sheetContext) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            tile(
              icon: Icons.bookmark_border,
              saved: pageSaved,
              label: AppStrings.of(context).t('This page', '本页'),
              value: 'page',
              subtitle: pageSaved
                  ? AppStrings.of(context).t('Saved', '已加入书签')
                  : AppStrings.of(context).t('Add bookmark', '加入书签'),
            ),
            tile(
              icon: Icons.bookmarks_outlined,
              saved: chapterSaved,
              label: AppStrings.of(context).t('This chapter', '本章'),
              value: 'chapter',
              subtitle: chapterSaved
                  ? AppStrings.of(context).t('Saved', '已加入书签')
                  : AppStrings.of(context).t('Add bookmark', '加入书签'),
            ),
            tile(
              icon: Icons.menu_book_outlined,
              saved: comicSaved,
              label: AppStrings.of(context).t('This comic', '这部漫画'),
              value: 'comic',
              subtitle: comicSaved
                  ? AppStrings.of(context).t('Saved', '已加入书签')
                  : AppStrings.of(context).t('Add bookmark', '加入书签'),
            ),
          ],
        ),
      ),
    );
    if (!mounted || action == null) return;
    switch (action) {
      case 'page':
        await _toggleBookmark(
          chapterId: widget.chapterId,
          page: _currentPage,
          chapterTitle: title,
        );
      case 'chapter':
        await _toggleBookmark(
          chapterId: widget.chapterId,
          page: 0,
          chapterTitle: title,
        );
      case 'comic':
        await _toggleBookmark(chapterId: 0, page: 0, chapterTitle: '');
    }
  }

  void _applyKeepAwake() {
    if (_reader.keepScreenOn) {
      unawaited(WakelockPlus.enable().catchError((Object _) {}));
    } else {
      unawaited(WakelockPlus.disable().catchError((Object _) {}));
    }
  }

  void _updateReader(ReaderSettingsDto next) {
    if (next == _reader) return;
    setState(() => _reader = next);
    _applyKeepAwake();
    _settingsTimer?.cancel();
    _settingsTimer = Timer(const Duration(milliseconds: 300), () {
      unawaited(saveReaderSettings(reader: _reader).catchError((Object _) {}));
    });
  }

  Future<String> _pagePath(int index) {
    return _pageCache.putIfAbsent(index, () async {
      final chapter = _chapter!;
      final filename = chapter.images[index];
      final local = await getLocalPagePath(
        comicId: widget.comicId,
        chapterId: widget.chapterId,
        index: index,
        filename: filename,
      );
      if (local != null) return local;

      final requestId = _nextRequestId++;
      _requestIds[index] = requestId;
      try {
        final path = await getPagePathCancellable(
          requestId: requestId,
          chapterId: widget.chapterId,
          filename: filename,
        );
        if (path == null) throw const _PageCancelled();
        return path;
      } finally {
        _requestIds.remove(index);
      }
    });
  }

  int _decodeWidth(BuildContext context, ReaderMode mode) {
    final size = MediaQuery.sizeOf(context);
    final dpr = MediaQuery.devicePixelRatioOf(context);
    final doublePage = useDoublePage(mode, size);
    final width = doublePage ? size.width / 2 : size.width;
    final factor = mode == ReaderMode.vertical ? 1.0 : 1.5;
    return (width * dpr * factor).round();
  }

  void _prefetch(int index) {
    final chapter = _chapter;
    if (chapter == null || index < 0 || index >= chapter.images.length) return;
    if (!mounted) return;

    final decodeWidth = _decodeWidth(context, _mode);
    _pagePath(index).then((path) {
      if (!mounted) return;
      final provider = ResizeImage(FileImage(File(path)), width: decodeWidth);
      precacheImage(provider, context).ignore();
    }).ignore();
  }

  void _prefetchRange(int first, int last) {
    final chapter = _chapter;
    if (chapter == null) return;
    final start = math.max(0, first - 1);
    final end = math.min(chapter.images.length - 1, last + 1);
    for (var index = start; index <= end; index++) {
      _prefetch(index);
    }
  }

  void _cancelOutsideRange(int first, int last) {
    final chapter = _chapter;
    if (chapter == null) return;
    final keep = <int>{
      for (
        var index = math.max(0, first - 1);
        index <= math.min(chapter.images.length - 1, last + 1);
        index++
      )
        index,
    };
    for (final entry in _requestIds.entries.toList()) {
      if (keep.contains(entry.key)) continue;
      cancelPageLoad(requestId: entry.value);
      _requestIds.remove(entry.key);
      _pageCache.remove(entry.key);
    }
  }

  void _cancelAllPageLoads() {
    for (final requestId in _requestIds.values.toList()) {
      cancelPageLoad(requestId: requestId);
    }
    _requestIds.clear();
  }

  void _onPositionsChanged() {
    if (_positionsTimer != null) return;
    _positionsTimer = Timer(const Duration(milliseconds: 80), () {
      _positionsTimer = null;
      _processPositions();
    });
  }

  void _processPositions() {
    if (!mounted || _chapter == null || _mode != ReaderMode.vertical) return;
    final positions = _positionsListener.itemPositions.value;
    if (positions.isEmpty) return;

    int? center;
    double bestVisible = -1;
    var first = 1 << 30;
    var last = -1;
    for (final position in positions) {
      final visible =
          math.min(position.itemTrailingEdge, 1.0) -
          math.max(position.itemLeadingEdge, 0.0);
      if (visible <= 0) continue;
      first = math.min(first, position.index);
      last = math.max(last, position.index);
      if (visible > bestVisible) {
        bestVisible = visible;
        center = position.index;
      }
    }
    if (center == null) return;

    if (center != _currentPage) {
      setState(() => _currentPage = center!);
      _scheduleSave();
    }
    _prefetchRange(first, last);
    _cancelOutsideRange(first, last);
  }

  void _onScrubPreview(int page) {
    if (_chapter == null) return;
    _pendingPreview = page;
    if (page == _currentPage) return;

    // Throttle preview prefetch to ~120ms instead of resetting a debounce on
    // every pixel. This warms intermediate targets during a long drag while
    // cancellation drops the ones the finger has already passed.
    if (_previewTimer != null) return;
    _previewTimer = Timer(const Duration(milliseconds: 120), () {
      _previewTimer = null;
      final target = _pendingPreview;
      if (target == null) return;
      _prefetchRange(target, target);
      _cancelOutsideRange(target, target);
    });
  }

  void _retryPage(int index) {
    final requestId = _requestIds.remove(index);
    if (requestId != null) cancelPageLoad(requestId: requestId);
    setState(() => _pageCache.remove(index));
  }

  bool get _hasNextChapter {
    final chapters = widget.chapters;
    if (chapters == null) return false;
    final index = chapters.indexWhere(
      (chapter) => chapter.id.toInt() == widget.chapterId,
    );
    return index >= 0 && index + 1 < chapters.length;
  }

  Future<void> _openNextChapter({bool force = false}) async {
    final chapters = widget.chapters;
    if (chapters == null || _openingNext) return;
    if (!force && !_reader.autoNext) return;
    final index = chapters.indexWhere(
      (chapter) => chapter.id.toInt() == widget.chapterId,
    );
    if (index < 0 || index + 1 >= chapters.length) return;
    final next = chapters[index + 1];
    _openingNext = true;
    try {
      await Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => ChapterReaderPage(
            chapterId: next.id.toInt(),
            comicId: widget.comicId,
            chapterTitle: next.title,
            comicName: widget.comicName,
            comicCoverUrl: widget.comicCoverUrl,
            chapters: chapters,
          ),
        ),
      );
    } finally {
      _openingNext = false;
    }
  }

  KeyEventResult _handleKey(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.escape) {
      Navigator.of(context).maybePop();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.arrowRight ||
        key == LogicalKeyboardKey.arrowDown ||
        key == LogicalKeyboardKey.space ||
        key == LogicalKeyboardKey.pageDown) {
      if (_atLastPage) {
        unawaited(_openNextChapter());
      } else {
        _goToPage(_currentPage + _pageStep);
      }
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.arrowLeft ||
        key == LogicalKeyboardKey.arrowUp ||
        key == LogicalKeyboardKey.pageUp) {
      _goToPage(_currentPage - _pageStep);
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  void _onPointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent || _mode != ReaderMode.paged) return;
    if (event.scrollDelta.dy > 0) {
      _goToPage(_currentPage + _pageStep);
    } else if (event.scrollDelta.dy < 0) {
      _goToPage(_currentPage - _pageStep);
    }
  }

  void _onPageChanged(int index) {
    final first = _doublePage ? index * 2 : index;
    setState(() => _currentPage = first);
    _prefetchRange(first, first + 3);
    _cancelOutsideRange(first, first + 1);
    _scheduleSave();
    _scheduleHideChrome();
  }

  bool get _atLastPage {
    final total = _chapter?.images.length ?? 1;
    return _doublePage ? _currentPage + 2 >= total : _currentPage >= total - 1;
  }

  int get _pageStep => _doublePage ? 2 : 1;

  String get _pageLabel {
    final chapter = _chapter;
    if (chapter == null) return '';
    final total = chapter.images.length;
    if (!_doublePage) return '${_currentPage + 1} / $total';
    final start = _currentPage + 1;
    final end = math.min(_currentPage + 2, total);
    return start == end ? '$start / $total' : '$start-$end / $total';
  }

  void _handleTapZone(ReaderTapZone zone) {
    switch (zone) {
      case ReaderTapZone.center:
        _toggleChrome();
      case ReaderTapZone.previous:
        _goToPage(_currentPage - _pageStep);
      case ReaderTapZone.next:
        _goToPage(_currentPage + _pageStep);
    }
  }

  void _toggleChrome() {
    setState(() => _chromeVisible = !_chromeVisible);
    if (_chromeVisible) _scheduleHideChrome();
  }

  void _scheduleHideChrome() {
    _hideTimer?.cancel();
    _hideTimer = Timer(const Duration(seconds: 3), () {
      if (mounted && _chromeVisible) {
        setState(() => _chromeVisible = false);
      }
    });
  }

  void _scheduleSave() {
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 700), _saveProgress);
  }

  void _saveProgress() {
    final chapter = _chapter;
    if (chapter == null) return;
    unawaited(
      saveReadingProgress(
        chapterId: widget.chapterId,
        comicId: widget.comicId,
        page: _currentPage,
        total: chapter.images.length,
        comicName: widget.comicName,
        coverUrl: widget.comicCoverUrl,
        chapterTitle: widget.chapterTitle ?? chapter.title,
      ).catchError((Object error) {
        // Persistence failure must never break reading.
        return;
      }),
    );
  }

  void _goToPage(int index) {
    final chapter = _chapter;
    if (chapter == null) return;
    final target = index.clamp(0, chapter.images.length - 1);

    _previewTimer?.cancel();
    _previewTimer = null;
    _prefetchRange(target, target);
    _cancelOutsideRange(target, target);

    if (_mode == ReaderMode.vertical) {
      if (_itemScrollController.isAttached) {
        _itemScrollController.scrollTo(
          index: target,
          duration: const Duration(milliseconds: 240),
          curve: Curves.easeOut,
          alignment: 0,
        );
      }
      if (target != _currentPage) {
        setState(() => _currentPage = target);
        _scheduleSave();
      }
      return;
    }

    final spread = _doublePage ? target ~/ 2 : target;
    final currentSpread = _doublePage ? _currentPage ~/ 2 : _currentPage;
    if (spread == currentSpread) return;

    // Animate only adjacent pages. A far seek should jump directly instead of
    // scrolling through every page, which would trigger dozens of image loads.
    if ((spread - currentSpread).abs() <= 1) {
      _pageController.animateToPage(
        spread,
        duration: const Duration(milliseconds: 180),
        curve: Curves.easeOut,
      );
    } else {
      _pageController.jumpToPage(spread);
    }
  }

  Future<void> _openSettings() async {
    _hideTimer?.cancel();
    await showReaderSettingsSheet(
      context: context,
      settings: _reader,
      onChanged: _updateReader,
    );
    if (mounted) _scheduleHideChrome();
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final palette = _palette;

    if (_appliedBackground != _reader.background) {
      _appliedBackground = _reader.background;
      SystemChrome.setSystemUIOverlayStyle(
        SystemUiOverlayStyle(
          statusBarColor: Colors.transparent,
          statusBarIconBrightness: palette.isLight
              ? Brightness.dark
              : Brightness.light,
          systemNavigationBarColor: palette.background,
          systemNavigationBarIconBrightness: palette.isLight
              ? Brightness.dark
              : Brightness.light,
        ),
      );
    }

    final size = MediaQuery.sizeOf(context);
    final mode = resolveReaderMode(_reader, size.width);
    final doublePage = useDoublePage(mode, size);
    if (!_modeReady || mode != _mode) {
      final wasReady = _modeReady;
      _mode = mode;
      _modeReady = true;
      if (wasReady && mode == ReaderMode.paged) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && _pageController.hasClients) {
            _pageController.jumpToPage(
              doublePage ? _currentPage ~/ 2 : _currentPage,
            );
          }
        });
      }
    }
    if (doublePage != _doublePage) {
      _doublePage = doublePage;
      if (doublePage && _currentPage.isOdd) _currentPage -= 1;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _pageController.hasClients) {
          _pageController.jumpToPage(
            _doublePage ? _currentPage ~/ 2 : _currentPage,
          );
        }
      });
    }

    final title =
        widget.chapterTitle ?? _chapter?.title ?? strings.t('Chapter', '章节');

    return Focus(
      autofocus: true,
      onKeyEvent: _handleKey,
      child: Listener(
        onPointerSignal: _onPointerSignal,
        child: Scaffold(
          backgroundColor: palette.background,
          body: Stack(
            children: [
              Positioned.fill(
                child: NotificationListener<ScrollNotification>(
                  onNotification: (notification) {
                    if (notification is OverscrollNotification &&
                        notification.overscroll > 0 &&
                        _atLastPage) {
                      unawaited(_openNextChapter());
                    }
                    return false;
                  },
                  child: _buildBody(context, mode, palette),
                ),
              ),
              Positioned(
                left: 0,
                right: 0,
                top: 0,
                child: _Chrome(
                  visible: _chromeVisible,
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  color: palette.chromeStart,
                  child: SafeArea(
                    bottom: false,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 4,
                      ),
                      child: Row(
                        children: [
                          IconButton(
                            tooltip: strings.t('Back', '返回'),
                            onPressed: () => Navigator.of(context).pop(),
                            icon: Icon(
                              Icons.arrow_back,
                              color: palette.foreground,
                            ),
                          ),
                          const SizedBox(width: 4),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                if (widget.comicName != null)
                                  Text(
                                    widget.comicName!,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: TextStyle(
                                      color: palette.secondary,
                                      fontSize: 12,
                                    ),
                                  ),
                                Text(
                                  title,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                    color: palette.foreground,
                                    fontSize: 15,
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                              ],
                            ),
                          ),
                          if (_chapter != null)
                            Padding(
                              padding: const EdgeInsets.only(right: 8),
                              child: Text(
                                _pageLabel,
                                style: TextStyle(color: palette.secondary),
                              ),
                            ),
                          IconButton(
                            tooltip: strings.t('Bookmarks', '书签'),
                            onPressed: _showBookmarkMenu,
                            icon: Icon(
                              _hasBookmark(widget.chapterId, _currentPage)
                                  ? Icons.bookmark
                                  : Icons.bookmark_border,
                              color: palette.foreground,
                            ),
                          ),
                          IconButton(
                            tooltip: strings.t('Reader settings', '阅读器设置'),
                            onPressed: _openSettings,
                            icon: Icon(Icons.tune, color: palette.foreground),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              if (_chapter != null)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: _Chrome(
                    visible: _chromeVisible,
                    begin: Alignment.bottomCenter,
                    end: Alignment.topCenter,
                    color: palette.chromeStart,
                    child: SafeArea(
                      top: false,
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
                        child: Row(
                          children: [
                            Icon(
                              _mode == ReaderMode.vertical
                                  ? Icons.view_stream_outlined
                                  : Icons.menu_book,
                              color: palette.secondary,
                              size: 18,
                            ),
                            Expanded(
                              child: PageScrubber(
                                value: _currentPage,
                                max: _chapter!.images.length - 1,
                                onSeek: _goToPage,
                                onPreview: _onScrubPreview,
                                onInteractionStart: () => _hideTimer?.cancel(),
                                onInteractionEnd: _scheduleHideChrome,
                                activeColor: Theme.of(context)
                                    .colorScheme
                                    .primary,
                                inactiveColor: palette.secondary.withValues(
                                  alpha: 0.28,
                                ),
                                thumbColor: Theme.of(context)
                                    .colorScheme
                                    .primary,
                              ),
                            ),
                            if (_hasNextChapter)
                              TextButton(
                                onPressed: () => _openNextChapter(force: true),
                                child: Text(strings.t('Next', '下一章')),
                              )
                            else
                              Text(
                                '${_chapter!.images.length} pages',
                                style: TextStyle(
                                  color: palette.secondary,
                                  fontSize: 12,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildBody(
    BuildContext context,
    ReaderMode mode,
    ReaderPalette palette,
  ) {
    if (_loading) {
      return Center(child: CircularProgressIndicator(color: palette.secondary));
    }

    if (_error != null || _chapter == null) {
      final strings = AppStrings.of(context);
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                Icons.broken_image_outlined,
                color: palette.secondary,
                size: 48,
              ),
              const SizedBox(height: 12),
              Text(
                strings.t('Failed to load chapter', '加载章节失败'),
                style: TextStyle(color: palette.foreground),
              ),
              const SizedBox(height: 8),
              SelectableText(
                _error ?? strings.t('unknown error', '未知错误'),
                textAlign: TextAlign.center,
                style: TextStyle(color: palette.secondary, fontSize: 12),
              ),
              const SizedBox(height: 16),
              FilledButton.icon(
                onPressed: _loadChapter,
                icon: const Icon(Icons.refresh),
                label: Text(strings.t('Retry', '重试')),
              ),
            ],
          ),
        ),
      );
    }

    final chapter = _chapter!;
    final decodeWidth = _decodeWidth(context, mode);
    if (mode == ReaderMode.vertical) {
      return ContinuousReaderView(
        chapter: chapter,
        itemScrollController: _itemScrollController,
        positionsListener: _positionsListener,
        initialPage: _currentPage,
        settings: _reader,
        palette: palette,
        decodeWidth: decodeWidth,
        pagePath: _pagePath,
        onTapZone: _handleTapZone,
        onRetry: _retryPage,
      );
    }

    return PagedReaderView(
      chapter: chapter,
      controller: _pageController,
      currentPage: _currentPage,
      settings: _reader,
      palette: palette,
      decodeWidth: decodeWidth,
      pagePath: _pagePath,
      onPageChanged: _onPageChanged,
      onTapZone: _handleTapZone,
      onRetry: _retryPage,
      doublePage: _doublePage,
    );
  }
}

class _Chrome extends StatelessWidget {
  const _Chrome({
    required this.visible,
    required this.begin,
    required this.end,
    required this.color,
    required this.child,
  });

  final bool visible;
  final Alignment begin;
  final Alignment end;
  final Color color;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      ignoring: !visible,
      child: AnimatedOpacity(
        opacity: visible ? 1 : 0,
        duration: const Duration(milliseconds: 180),
        child: DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: begin,
              end: end,
              colors: [color, color.withValues(alpha: 0)],
            ),
          ),
          child: child,
        ),
      ),
    );
  }
}

class _PageCancelled implements Exception {
  const _PageCancelled();
}
