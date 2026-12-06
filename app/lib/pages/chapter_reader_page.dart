import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/page_scrubber.dart';

class ChapterReaderPage extends StatefulWidget {
  const ChapterReaderPage({
    super.key,
    required this.chapterId,
    this.comicId = 0,
    this.chapterTitle,
    this.comicName,
  });

  final int chapterId;
  final int comicId;
  final String? chapterTitle;
  final String? comicName;

  @override
  State<ChapterReaderPage> createState() => _ChapterReaderPageState();
}

class _ChapterReaderPageState extends State<ChapterReaderPage> {
  final _pageController = PageController();
  final _pageCache = <int, Future<String>>{};
  final _requestIds = <int, int>{};
  int _nextRequestId = 1;

  Timer? _hideTimer;
  Timer? _saveTimer;
  Timer? _previewTimer;
  int? _pendingPreview;

  ReaderChapterDto? _chapter;
  String? _error;
  bool _loading = true;
  bool _chromeVisible = true;
  int _currentPage = 0;

  @override
  void initState() {
    super.initState();
    SystemChrome.setEnabledSystemUIMode(SystemUiMode.immersiveSticky);
    _loadChapter();
  }

  @override
  void dispose() {
    _hideTimer?.cancel();
    _saveTimer?.cancel();
    _previewTimer?.cancel();
    _cancelAllPageLoads();
    _saveProgress();
    _pageController.dispose();
    SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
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
      final progress = await getReadingProgress(chapterId: widget.chapterId);
      if (!mounted) return;

      final start = progress != null &&
              progress.page > 0 &&
              progress.page < chapter.images.length
          ? progress.page
          : 0;

      _cancelAllPageLoads();
      setState(() {
        _chapter = chapter;
        _currentPage = start;
        _pageCache.clear();
      });

      _prefetch(start);
      _prefetch(start + 1);
      if (start > 0) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (_pageController.hasClients) {
            _pageController.jumpToPage(start);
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

  void _cancelOutsideWindow(int center, {Set<int> keepAlso = const {}}) {
    final keep = {center - 1, center, center + 1, ...keepAlso};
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

  int _decodeWidth(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final dpr = MediaQuery.devicePixelRatioOf(context);
    return (size.width * dpr * 1.5).round();
  }

  void _prefetch(int index) {
    final chapter = _chapter;
    if (chapter == null || index < 0 || index >= chapter.images.length) return;

    final decodeWidth = _decodeWidth(context);
    _pagePath(index).then((path) {
      if (!mounted) return;
      final provider = ResizeImage(FileImage(File(path)), width: decodeWidth);
      precacheImage(provider, context).ignore();
    }).ignore();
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
      _cancelOutsideWindow(target, keepAlso: {_currentPage});
      _prefetch(target);
    });
  }

  void _retryPage(int index) {
    final requestId = _requestIds.remove(index);
    if (requestId != null) cancelPageLoad(requestId: requestId);
    setState(() => _pageCache.remove(index));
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
      ).catchError((Object error) {
        // Persistence failure must never break reading.
        return;
      }),
    );
  }

  void _goToPage(int index) {
    if (_chapter == null) return;
    final target = index.clamp(0, _chapter!.images.length - 1);
    if (target == _currentPage) return;

    _previewTimer?.cancel();
    _previewTimer = null;
    _cancelOutsideWindow(target, keepAlso: {_currentPage});
    _prefetch(target);

    // Animate only adjacent pages. A far seek should jump directly instead of
    // scrolling through every page, which would trigger dozens of image loads.
    if ((target - _currentPage).abs() <= 1) {
      _pageController.animateToPage(
        target,
        duration: const Duration(milliseconds: 180),
        curve: Curves.easeOut,
      );
    } else {
      _pageController.jumpToPage(target);
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final title = widget.chapterTitle ??
        _chapter?.title ??
        strings.t('Chapter', '章节');
    return Scaffold(
      backgroundColor: Colors.black,
      body: Stack(
        children: [
          Positioned.fill(child: _buildBody(context)),
          Positioned(
            left: 0,
            right: 0,
            top: 0,
            child: _Chrome(
              visible: _chromeVisible,
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              child: SafeArea(
                bottom: false,
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                  child: Row(
                    children: [
                      IconButton(
                        tooltip: strings.t('Back', '返回'),
                        onPressed: () => Navigator.of(context).pop(),
                        icon: const Icon(Icons.arrow_back, color: Colors.white),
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
                                style: const TextStyle(
                                  color: Colors.white70,
                                  fontSize: 12,
                                ),
                              ),
                            Text(
                              title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                color: Colors.white,
                                fontSize: 15,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ],
                        ),
                      ),
                      if (_chapter != null)
                        Padding(
                          padding: const EdgeInsets.only(right: 12),
                          child: Text(
                            '${_currentPage + 1} / ${_chapter!.images.length}',
                            style: const TextStyle(color: Colors.white70),
                          ),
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
              child: SafeArea(
                top: false,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
                  child: Row(
                    children: [
                      const Icon(Icons.menu_book, color: Colors.white70, size: 18),
                      Expanded(
                        child: PageScrubber(
                          value: _currentPage,
                          max: _chapter!.images.length - 1,
                          onSeek: _goToPage,
                          onPreview: _onScrubPreview,
                          onInteractionStart: () => _hideTimer?.cancel(),
                          onInteractionEnd: _scheduleHideChrome,
                        ),
                      ),
                      Text(
                        '${_chapter!.images.length} pages',
                        style: const TextStyle(color: Colors.white70, fontSize: 12),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildBody(BuildContext context) {
    if (_loading) {
      return const Center(child: CircularProgressIndicator());
    }

    if (_error != null || _chapter == null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.broken_image_outlined,
                  color: Colors.white54, size: 48),
              const SizedBox(height: 12),
              Text(
                AppStrings.of(context).t(
                  'Failed to load chapter',
                  '加载章节失败',
                ),
                style: const TextStyle(color: Colors.white),
              ),
              const SizedBox(height: 8),
              SelectableText(
                _error ??
                    AppStrings.of(context).t('unknown error', '未知错误'),
                textAlign: TextAlign.center,
                style: const TextStyle(color: Colors.white54, fontSize: 12),
              ),
              const SizedBox(height: 16),
              FilledButton.icon(
                onPressed: _loadChapter,
                icon: const Icon(Icons.refresh),
                label: Text(
                  AppStrings.of(context).t('Retry', '重试'),
                ),
              ),
            ],
          ),
        ),
      );
    }

    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: _toggleChrome,
      child: PageView.builder(
        controller: _pageController,
        itemCount: _chapter!.images.length,
        onPageChanged: (index) {
          setState(() => _currentPage = index);
          _cancelOutsideWindow(index);
          _prefetch(index + 1);
          _scheduleSave();
          _scheduleHideChrome();
        },
        itemBuilder: (context, index) {
          return _ReaderPage(
            future: _pagePath(index),
            decodeWidth: _decodeWidth(context),
            onRetry: () => _retryPage(index),
          );
        },
      ),
    );
  }
}

class _ReaderPage extends StatelessWidget {
  const _ReaderPage({
    required this.future,
    required this.decodeWidth,
    required this.onRetry,
  });

  final Future<String> future;
  final int decodeWidth;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<String>(
      future: future,
      builder: (context, snapshot) {
        if (snapshot.connectionState != ConnectionState.done) {
          return const Center(
            child: SizedBox(
              width: 28,
              height: 28,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          );
        }

        final path = snapshot.data;
        if (snapshot.error is _PageCancelled) {
          return const Center(
            child: SizedBox(
              width: 28,
              height: 28,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          );
        }
        if (snapshot.hasError || path == null) {
          return Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                const Icon(Icons.broken_image_outlined,
                    color: Colors.white54, size: 40),
                const SizedBox(height: 12),
                Text(
                  AppStrings.of(context).t(
                    'Page failed to load',
                    '页面加载失败',
                  ),
                  style: const TextStyle(color: Colors.white70),
                ),
                const SizedBox(height: 12),
                OutlinedButton(
                  onPressed: onRetry,
                  child: Text(
                    AppStrings.of(context).t('Retry', '重试'),
                  ),
                ),
              ],
            ),
          );
        }

        return InteractiveViewer(
          minScale: 1,
          maxScale: 3,
          child: Center(
            child: Image(
              image: ResizeImage(
                FileImage(File(path)),
                width: decodeWidth,
              ),
              fit: BoxFit.contain,
              gaplessPlayback: true,
              errorBuilder: (context, error, stack) => const Center(
                child: Icon(Icons.broken_image_outlined,
                    color: Colors.white54, size: 48),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _Chrome extends StatelessWidget {
  const _Chrome({
    required this.visible,
    required this.begin,
    required this.end,
    required this.child,
  });

  final bool visible;
  final Alignment begin;
  final Alignment end;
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
              colors: const [Colors.black87, Colors.transparent],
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
