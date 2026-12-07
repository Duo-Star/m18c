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

  @override
  Widget build(BuildContext context) {
    final rtl = settings.direction == 'rtl';
    return PageView.builder(
      controller: controller,
      reverse: rtl,
      itemCount: chapter.images.length,
      onPageChanged: onPageChanged,
      itemBuilder: (context, index) => ReaderPagedPage(
        key: ValueKey(index),
        future: pagePath(index),
        decodeWidth: decodeWidth,
        palette: palette,
        active: index == currentPage,
        rtl: rtl,
        tapZones: settings.tapZones,
        doubleTapZoom: settings.doubleTapZoom,
        onTapZone: onTapZone,
        onRetry: () => onRetry(index),
      ),
    );
  }
}
