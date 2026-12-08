import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/reader/reader_settings.dart';
import 'package:m18c/widgets/fade_image.dart';

enum ReaderTapZone { previous, center, next }

/// One page in horizontal paged mode. Owns its zoom state.
class ReaderPagedPage extends StatefulWidget {
  const ReaderPagedPage({
    super.key,
    required this.future,
    required this.decodeWidth,
    required this.palette,
    required this.active,
    required this.rtl,
    required this.tapZones,
    required this.doubleTapZoom,
    required this.onTapZone,
    required this.onRetry,
    this.secondaryFuture,
    this.onSecondaryRetry,
  });

  final Future<String> future;
  final Future<String>? secondaryFuture;
  final int decodeWidth;
  final ReaderPalette palette;
  final bool active;
  final bool rtl;
  final bool tapZones;
  final bool doubleTapZoom;
  final ValueChanged<ReaderTapZone> onTapZone;
  final VoidCallback onRetry;
  final VoidCallback? onSecondaryRetry;

  @override
  State<ReaderPagedPage> createState() => _ReaderPagedPageState();
}

class _ReaderPagedPageState extends State<ReaderPagedPage> {
  final _transform = TransformationController();
  Offset? _doubleTapPosition;
  bool _zoomed = false;

  @override
  void initState() {
    super.initState();
    _transform.addListener(_onTransform);
  }

  @override
  void didUpdateWidget(covariant ReaderPagedPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.active && !widget.active) _resetZoom();
  }

  @override
  void dispose() {
    _transform.removeListener(_onTransform);
    _transform.dispose();
    super.dispose();
  }

  void _onTransform() {
    final zoomed = _transform.value.getMaxScaleOnAxis() > 1.01;
    if (zoomed != _zoomed && mounted) {
      setState(() => _zoomed = zoomed);
    }
  }

  void _resetZoom() {
    _transform.value = Matrix4.identity();
    if (_zoomed && mounted) setState(() => _zoomed = false);
  }

  void _handleTapUp(TapUpDetails details) {
    if (_zoomed) {
      _resetZoom();
      return;
    }
    if (!widget.tapZones) {
      widget.onTapZone(ReaderTapZone.center);
      return;
    }
    final width = context.size?.width ?? MediaQuery.sizeOf(context).width;
    final x = details.localPosition.dx;
    if (x < width * 0.25) {
      widget.onTapZone(
        widget.rtl ? ReaderTapZone.next : ReaderTapZone.previous,
      );
    } else if (x > width * 0.75) {
      widget.onTapZone(
        widget.rtl ? ReaderTapZone.previous : ReaderTapZone.next,
      );
    } else {
      widget.onTapZone(ReaderTapZone.center);
    }
  }

  void _handleDoubleTap() {
    if (_zoomed) {
      _resetZoom();
      return;
    }
    final size = context.size ?? MediaQuery.sizeOf(context);
    final point = _doubleTapPosition ?? Offset(size.width / 2, size.height / 2);
    const scale = 2.5;
    final matrix = Matrix4.identity()
      ..scaleByDouble(scale, scale, 1.0, 1.0)
      ..setTranslationRaw(-point.dx * (scale - 1), -point.dy * (scale - 1), 0);
    _transform.value = matrix;
  }

  Widget _page(Future<String> future, VoidCallback onRetry) {
    return FutureBuilder<String>(
      future: future,
      builder: (context, snapshot) {
        if (snapshot.connectionState != ConnectionState.done) {
          return _ReaderLoading(palette: widget.palette);
        }
        final path = snapshot.data;
        if (snapshot.hasError || path == null) {
          return _ReaderError(palette: widget.palette, onRetry: onRetry);
        }
        return _ReaderImage(
          path: path,
          decodeWidth: widget.decodeWidth,
          fit: BoxFit.contain,
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final secondary = widget.secondaryFuture;
    final content = secondary == null
        ? _page(widget.future, widget.onRetry)
        : Row(
            children: [
              Expanded(
                child: _page(
                  widget.rtl ? secondary : widget.future,
                  widget.rtl
                      ? (widget.onSecondaryRetry ?? widget.onRetry)
                      : widget.onRetry,
                ),
              ),
              Expanded(
                child: _page(
                  widget.rtl ? widget.future : secondary,
                  widget.rtl
                      ? widget.onRetry
                      : (widget.onSecondaryRetry ?? widget.onRetry),
                ),
              ),
            ],
          );
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTapUp: _handleTapUp,
      onDoubleTapDown: widget.doubleTapZoom
          ? (details) => _doubleTapPosition = details.localPosition
          : null,
      onDoubleTap: widget.doubleTapZoom ? _handleDoubleTap : null,
      child: InteractiveViewer(
        transformationController: _transform,
        minScale: 1,
        maxScale: 4,
        clipBehavior: Clip.none,
        child: SizedBox.expand(child: content),
      ),
    );
  }
}

/// One page in vertical continuous mode. No inline zoom; double tap opens a
/// dedicated zoom overlay so vertical drag remains a scroll gesture.
class ReaderContinuousPage extends StatelessWidget {
  const ReaderContinuousPage({
    super.key,
    required this.future,
    required this.decodeWidth,
    required this.palette,
    required this.rtl,
    required this.tapZones,
    required this.doubleTapZoom,
    required this.onTapZone,
    required this.onRetry,
  });

  final Future<String> future;
  final int decodeWidth;
  final ReaderPalette palette;
  final bool rtl;
  final bool tapZones;
  final bool doubleTapZoom;
  final ValueChanged<ReaderTapZone> onTapZone;
  final VoidCallback onRetry;

  void _handleTapUp(BuildContext context, TapUpDetails details) {
    if (!tapZones) {
      onTapZone(ReaderTapZone.center);
      return;
    }
    final width = MediaQuery.sizeOf(context).width;
    final x = details.localPosition.dx;
    if (x < width * 0.25) {
      onTapZone(rtl ? ReaderTapZone.next : ReaderTapZone.previous);
    } else if (x > width * 0.75) {
      onTapZone(rtl ? ReaderTapZone.previous : ReaderTapZone.next);
    } else {
      onTapZone(ReaderTapZone.center);
    }
  }

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTapUp: (details) => _handleTapUp(context, details),
      onDoubleTap: doubleTapZoom
          ? () => showReaderZoom(context, future, decodeWidth)
          : null,
      child: FutureBuilder<String>(
        future: future,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return SizedBox(
              height: 260,
              child: _ReaderLoading(palette: palette),
            );
          }
          final path = snapshot.data;
          if (snapshot.hasError || path == null) {
            return SizedBox(
              height: 260,
              child: _ReaderError(palette: palette, onRetry: onRetry),
            );
          }
          return _ReaderImage(
            path: path,
            decodeWidth: decodeWidth,
            fit: BoxFit.fitWidth,
            width: double.infinity,
          );
        },
      ),
    );
  }
}

class _ReaderImage extends StatelessWidget {
  const _ReaderImage({
    required this.path,
    required this.decodeWidth,
    required this.fit,
    this.width,
  });

  final String path;
  final int decodeWidth;
  final BoxFit fit;
  final double? width;

  @override
  Widget build(BuildContext context) {
    return FadeImage(
      image: ResizeImage(FileImage(File(path)), width: decodeWidth),
      width: width,
      fit: fit,
      alignment: Alignment.topCenter,
      errorBuilder: (context, error, stack) => const Center(
        child: Icon(
          Icons.broken_image_outlined,
          color: Colors.white54,
          size: 48,
        ),
      ),
    );
  }
}

class _ReaderLoading extends StatelessWidget {
  const _ReaderLoading({required this.palette});

  final ReaderPalette palette;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: SizedBox(
        width: 28,
        height: 28,
        child: CircularProgressIndicator(
          strokeWidth: 2,
          color: palette.secondary,
        ),
      ),
    );
  }
}

class _ReaderError extends StatelessWidget {
  const _ReaderError({required this.palette, required this.onRetry});

  final ReaderPalette palette;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.broken_image_outlined, color: palette.secondary, size: 40),
          const SizedBox(height: 12),
          Text(
            strings.t('Page failed to load', '页面加载失败'),
            style: TextStyle(color: palette.secondary),
          ),
          const SizedBox(height: 12),
          OutlinedButton(
            onPressed: onRetry,
            child: Text(strings.t('Retry', '重试')),
          ),
        ],
      ),
    );
  }
}

Future<void> showReaderZoom(
  BuildContext context,
  Future<String> future,
  int decodeWidth,
) {
  return Navigator.of(context).push(
    MaterialPageRoute<void>(
      fullscreenDialog: true,
      builder: (_) => _ReaderZoomPage(future: future, decodeWidth: decodeWidth),
    ),
  );
}

class _ReaderZoomPage extends StatelessWidget {
  const _ReaderZoomPage({required this.future, required this.decodeWidth});

  final Future<String> future;
  final int decodeWidth;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colors.black,
      body: Stack(
        children: [
          Positioned.fill(
            child: FutureBuilder<String>(
              future: future,
              builder: (context, snapshot) {
                if (snapshot.connectionState != ConnectionState.done) {
                  return const Center(child: CircularProgressIndicator());
                }
                final path = snapshot.data;
                if (snapshot.hasError || path == null) {
                  return const Center(
                    child: Icon(
                      Icons.broken_image_outlined,
                      color: Colors.white54,
                      size: 48,
                    ),
                  );
                }
                return InteractiveViewer(
                  minScale: 1,
                  maxScale: 6,
                  child: Center(
                    child: FadeImage(
                      image: ResizeImage(
                        FileImage(File(path)),
                        width: decodeWidth * 2,
                      ),
                      fit: BoxFit.contain,
                    ),
                  ),
                );
              },
            ),
          ),
          SafeArea(
            child: Align(
              alignment: Alignment.topLeft,
              child: IconButton(
                tooltip: AppStrings.of(context).t('Close', '关闭'),
                onPressed: () => Navigator.of(context).pop(),
                icon: const Icon(Icons.close, color: Colors.white),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
