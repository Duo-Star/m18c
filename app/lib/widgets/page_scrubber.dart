import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

class PageScrubber extends StatefulWidget {
  const PageScrubber({
    super.key,
    required this.value,
    required this.max,
    required this.onSeek,
    required this.onInteractionStart,
    required this.onInteractionEnd,
    this.onPreview,
    this.activeColor,
    this.inactiveColor,
    this.thumbColor,
  });

  final int value;
  final int max;
  final ValueChanged<int> onSeek;
  final VoidCallback onInteractionStart;
  final VoidCallback onInteractionEnd;
  final ValueChanged<int>? onPreview;
  final Color? activeColor;
  final Color? inactiveColor;
  final Color? thumbColor;

  @override
  State<PageScrubber> createState() => PageScrubberState();
}

class PageScrubberState extends State<PageScrubber> {
  double? _dragRatio;

  double get _ratio {
    if (widget.max <= 0) return 0;
    return (_dragRatio ?? widget.value / widget.max).clamp(0.0, 1.0);
  }

  double _ratioFor(double dx, double width) {
    const padding = 14.0;
    final usable = (width - padding * 2).clamp(1.0, double.infinity);
    return ((dx - padding) / usable).clamp(0.0, 1.0);
  }

  void _update(double dx, double width) {
    final ratio = _ratioFor(dx, width);
    setState(() => _dragRatio = ratio);
    final page = (ratio * widget.max).round();
    widget.onPreview?.call(page);
  }

  void _finish() {
    if (_dragRatio == null) return;
    final page = (_ratio * widget.max).round();
    setState(() => _dragRatio = null);
    widget.onSeek(page);
    widget.onInteractionEnd();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ratio = _ratio;
    final page = (ratio * widget.max).round();
    const padding = 14.0;
    const thumbSize = 18.0;

    return SizedBox(
      key: const ValueKey('reader-page-scrubber'),
      height: 58,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final width = constraints.maxWidth;
          final usable = (width - padding * 2).clamp(1.0, double.infinity);
          final thumbX = padding + usable * ratio;

          return Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned.fill(
                top: 22,
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onHorizontalDragStart: (details) {
                    widget.onInteractionStart();
                    _update(details.localPosition.dx, width);
                  },
                  onHorizontalDragUpdate: (details) =>
                      _update(details.localPosition.dx, width),
                  onHorizontalDragEnd: (_) => _finish(),
                  onHorizontalDragCancel: _finish,
                  child: CustomPaint(
                    painter: ScrubberPainter(
                      ratio: ratio,
                      thumbX: thumbX,
                      padding: padding,
                      thumbSize: thumbSize,
                      active: widget.activeColor ?? scheme.primary,
                      inactive: widget.inactiveColor ?? Colors.white24,
                      thumb: widget.thumbColor ?? scheme.primary,
                      pressed: _dragRatio != null,
                    ),
                  ),
                ),
              ),
              if (_dragRatio != null)
                Positioned(
                  left: math.max(0.0, math.min(thumbX - 38, width - 76)),
                  top: 0,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: scheme.surfaceContainerHighest,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 10,
                        vertical: 3,
                      ),
                      child: Text(
                        '${page + 1} / ${widget.max + 1}',
                        style: TextStyle(
                          color: scheme.onSurface,
                          fontSize: 12,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

class ScrubberPainter extends CustomPainter {
  const ScrubberPainter({
    required this.ratio,
    required this.thumbX,
    required this.padding,
    required this.thumbSize,
    required this.active,
    required this.inactive,
    required this.thumb,
    required this.pressed,
  });

  final double ratio;
  final double thumbX;
  final double padding;
  final double thumbSize;
  final Color active;
  final Color inactive;
  final Color thumb;
  final bool pressed;

  @override
  void paint(Canvas canvas, Size size) {
    const trackHeight = 3.0;
    final centerY = size.height / 2;
    final track = Rect.fromLTWH(
      padding,
      centerY - trackHeight / 2,
      size.width - padding * 2,
      trackHeight,
    );
    canvas.drawRRect(
      RRect.fromRectAndRadius(track, const Radius.circular(2)),
      Paint()..color = inactive,
    );
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(
          padding,
          centerY - trackHeight / 2,
          (thumbX - padding).clamp(0.0, track.width),
          trackHeight,
        ),
        const Radius.circular(2),
      ),
      Paint()..color = active,
    );

    final thumbCenter = Offset(thumbX, centerY);

    // Pressed halo: soft, restrained, but clearly visible while dragging.
    if (pressed) {
      canvas.drawCircle(
        thumbCenter,
        thumbSize / 2 + 9,
        Paint()..color = thumb.withValues(alpha: 0.18),
      );
      canvas.drawCircle(
        thumbCenter,
        thumbSize / 2 + 2,
        Paint()..color = Colors.black.withValues(alpha: 0.22),
      );
    }

    canvas.drawCircle(
      thumbCenter,
      thumbSize / 2,
      Paint()..color = thumb,
    );
  }

  @override
  bool shouldRepaint(covariant ScrubberPainter oldDelegate) {
    return oldDelegate.ratio != ratio ||
        oldDelegate.thumbX != thumbX ||
        oldDelegate.active != active ||
        oldDelegate.inactive != inactive ||
        oldDelegate.pressed != pressed;
  }
}

