import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/widgets/fade_image.dart';
import 'package:m18c/src/rust/api.dart';

/// Responsive list/grid for search-comic DTOs.
class ComicList extends StatelessWidget {
  const ComicList({
    super.key,
    required this.comics,
    required this.columns,
    required this.onTap,
    this.onLongPress,
    this.localComicIds = const {},
  });

  final List<SearchComicDto> comics;
  final int columns;
  final ValueChanged<SearchComicDto> onTap;
  final ValueChanged<SearchComicDto>? onLongPress;
  final Set<int> localComicIds;

  @override
  Widget build(BuildContext context) {
    if (columns <= 1) {
      return Column(
        children: [
          for (final comic in comics)
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: ComicRowCard(
                comic: comic,
                local: localComicIds.contains(comic.id.toInt()),
                onTap: () => onTap(comic),
                onLongPress: onLongPress == null
                    ? null
                    : () => onLongPress!(comic),
              ),
            ),
        ],
      );
    }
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
      itemBuilder: (context, index) => ComicGridCard(
        comic: comics[index],
        local: localComicIds.contains(comics[index].id.toInt()),
        onTap: () => onTap(comics[index]),
        onLongPress: onLongPress == null
            ? null
            : () => onLongPress!(comics[index]),
      ),
    );
  }
}

class ComicGridCard extends StatelessWidget {
  const ComicGridCard({
    super.key,
    required this.comic,
    required this.onTap,
    this.onLongPress,
    this.local = false,
  });

  final SearchComicDto comic;
  final VoidCallback onTap;
  final VoidCallback? onLongPress;
  final bool local;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final theme = Theme.of(context);
    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: SizedBox(
                width: double.infinity,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    comic.coverUrl.isEmpty
                        ? ColoredBox(
                            color: scheme.surfaceContainerHighest,
                            child: Icon(
                              Icons.image_not_supported_outlined,
                              color: scheme.onSurfaceVariant,
                            ),
                          )
                        : FadeNetworkImage(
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
                    if (local)
                      const Positioned(top: 6, right: 6, child: _LocalBadge()),
                  ],
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 8, 10, 10),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    comic.name,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.titleSmall,
                  ),
                  const SizedBox(height: 2),
                  Text(
                    comic.author,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.primary,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class ComicRowCard extends StatelessWidget {
  const ComicRowCard({
    super.key,
    required this.comic,
    required this.onTap,
    this.onLongPress,
    this.local = false,
  });

  final SearchComicDto comic;
  final VoidCallback onTap;
  final VoidCallback? onLongPress;
  final bool local;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        child: Padding(
          padding: const EdgeInsets.all(10),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(10),
                child: SizedBox(
                  width: 64,
                  height: 88,
                  child: comic.coverUrl.isEmpty
                      ? ColoredBox(
                          color: scheme.surfaceContainerHighest,
                          child: Icon(
                            Icons.image_not_supported_outlined,
                            color: scheme.onSurfaceVariant,
                          ),
                        )
                      : FadeNetworkImage(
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
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      comic.name,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      comic.author,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall
                          ?.copyWith(color: scheme.primary),
                    ),
                    const SizedBox(height: 6),
                    Text(
                      [
                        comic.category,
                        comic.categorySub,
                      ].where((value) => value.isNotEmpty).join(' · '),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall
                          ?.copyWith(color: scheme.onSurfaceVariant),
                    ),
                  ],
                ),
              ),
              const Icon(Icons.chevron_right),
            ],
          ),
        ),
      ),
    );
  }
}

class _LocalBadge extends StatelessWidget {
  const _LocalBadge();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Tooltip(
      message: AppStrings.of(context).t('In local library', '已在本地库存'),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: scheme.primaryContainer,
          shape: BoxShape.circle,
        ),
        child: Padding(
          padding: const EdgeInsets.all(4),
          child: Icon(
            Icons.download_done,
            size: 14,
            color: scheme.onPrimaryContainer,
          ),
        ),
      ),
    );
  }
}
