import 'package:material_ui/material_ui.dart';
import 'package:m18c/reader/reader_page_image.dart';
import 'package:m18c/reader/reader_settings.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:scrollable_positioned_list/scrollable_positioned_list.dart';

class ContinuousReaderView extends StatelessWidget {
  const ContinuousReaderView({
    super.key,
    required this.chapter,
    required this.itemScrollController,
    required this.positionsListener,
    required this.initialPage,
    required this.settings,
    required this.palette,
    required this.decodeWidth,
    required this.pagePath,
    required this.onTapZone,
    required this.onRetry,
  });

  final ReaderChapterDto chapter;
  final ItemScrollController itemScrollController;
  final ItemPositionsListener positionsListener;
  final int initialPage;
  final ReaderSettingsDto settings;
  final ReaderPalette palette;
  final int decodeWidth;
  final Future<String> Function(int index) pagePath;
  final ValueChanged<ReaderTapZone> onTapZone;
  final ValueChanged<int> onRetry;

  @override
  Widget build(BuildContext context) {
    return ScrollablePositionedList.builder(
      itemCount: chapter.images.length,
      itemScrollController: itemScrollController,
      itemPositionsListener: positionsListener,
      initialScrollIndex: initialPage,
      minCacheExtent: 320,
      addAutomaticKeepAlives: false,
      padding: EdgeInsets.zero,
      itemBuilder: (context, index) {
        final page = ReaderContinuousPage(
          key: ValueKey(index),
          future: pagePath(index),
          decodeWidth: decodeWidth,
          palette: palette,
          rtl: settings.direction == 'rtl',
          tapZones: settings.tapZones,
          doubleTapZoom: settings.doubleTapZoom,
          onTapZone: onTapZone,
          onRetry: () => onRetry(index),
        );
        if (!settings.pageGap || index == chapter.images.length - 1) {
          return page;
        }
        return Padding(padding: const EdgeInsets.only(bottom: 8), child: page);
      },
    );
  }
}
