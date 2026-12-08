import 'package:material_ui/material_ui.dart';
import 'package:m18c/reader/reader_page_image.dart';
import 'package:m18c/reader/reader_settings.dart';
import 'package:m18c/src/rust/api.dart';

class PagedReaderView extends StatelessWidget {
  const PagedReaderView({
    super.key,
    required this.chapter,
    required this.controller,
    required this.currentPage,
    required this.settings,
    required this.palette,
    required this.decodeWidth,
    required this.pagePath,
    required this.onPageChanged,
    required this.onTapZone,
    required this.onRetry,
    this.doublePage = false,
  });

  final ReaderChapterDto chapter;
  final PageController controller;
  final int currentPage;
  final ReaderSettingsDto settings;
  final ReaderPalette palette;
  final int decodeWidth;
  final Future<String> Function(int index) pagePath;
  final ValueChanged<int> onPageChanged;
  final ValueChanged<ReaderTapZone> onTapZone;
  final ValueChanged<int> onRetry;
  final bool doublePage;

  @override
  Widget build(BuildContext context) {
    final rtl = settings.direction == 'rtl';
    final itemCount = doublePage
        ? (chapter.images.length + 1) ~/ 2
        : chapter.images.length;
    return PageView.builder(
      controller: controller,
      reverse: rtl,
      itemCount: itemCount,
      onPageChanged: onPageChanged,
      itemBuilder: (context, index) {
        final first = doublePage ? index * 2 : index;
        final second = doublePage && first + 1 < chapter.images.length
            ? first + 1
            : null;
        return ReaderPagedPage(
          key: ValueKey(index),
          future: pagePath(first),
          secondaryFuture: second == null ? null : pagePath(second),
          decodeWidth: decodeWidth,
          palette: palette,
          active:
              first == currentPage || (second != null && second == currentPage),
          rtl: rtl,
          tapZones: settings.tapZones,
          doubleTapZoom: settings.doubleTapZoom,
          onTapZone: onTapZone,
          onRetry: () => onRetry(first),
          onSecondaryRetry: second == null ? null : () => onRetry(second),
        );
      },
    );
  }
}
