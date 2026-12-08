import 'package:material_ui/material_ui.dart';

typedef FadeImageErrorBuilder = Widget Function(
  BuildContext context,
  Object error,
  StackTrace? stackTrace,
);

/// Image that fades in on its first decoded frame.
class FadeImage extends StatelessWidget {
  const FadeImage({
    super.key,
    required this.image,
    this.fit = BoxFit.cover,
    this.width,
    this.height,
    this.alignment = Alignment.center,
    this.errorBuilder,
  });

  final ImageProvider image;
  final BoxFit fit;
  final double? width;
  final double? height;
  final Alignment alignment;
  final FadeImageErrorBuilder? errorBuilder;

  @override
  Widget build(BuildContext context) {
    return Image(
      image: image,
      fit: fit,
      width: width,
      height: height,
      alignment: alignment,
      gaplessPlayback: true,
      errorBuilder: errorBuilder,
      frameBuilder: (context, child, frame, wasSynchronouslyLoaded) {
        if (wasSynchronouslyLoaded) return child;
        return AnimatedOpacity(
          opacity: frame == null ? 0 : 1,
          duration: const Duration(milliseconds: 220),
          curve: Curves.easeOut,
          child: child,
        );
      },
    );
  }
}

class FadeNetworkImage extends StatelessWidget {
  const FadeNetworkImage(
    this.url, {
    super.key,
    this.fit = BoxFit.cover,
    this.width,
    this.height,
    this.alignment = Alignment.center,
    this.errorBuilder,
  });

  final String url;
  final BoxFit fit;
  final double? width;
  final double? height;
  final Alignment alignment;
  final FadeImageErrorBuilder? errorBuilder;

  @override
  Widget build(BuildContext context) {
    return FadeImage(
      image: NetworkImage(url),
      fit: fit,
      width: width,
      height: height,
      alignment: alignment,
      errorBuilder: errorBuilder,
    );
  }
}
