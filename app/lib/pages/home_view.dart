import 'package:material_ui/material_ui.dart';
import 'package:m18c/widgets/fade_image.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/pages/promote_list_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class HomeView extends StatefulWidget {
  const HomeView({
    super.key,
    required this.controller,
    required this.onSearchTap,
    required this.onWeeklyTap,
    required this.onRankingTap,
    required this.onSerializationTap,
  });

  final SettingsController controller;
  final VoidCallback onSearchTap;
  final VoidCallback onWeeklyTap;
  final VoidCallback onRankingTap;
  final VoidCallback onSerializationTap;

  @override
  State<HomeView> createState() => _HomeViewState();
}

class _HomeViewState extends State<HomeView> {
  List<PromoteSectionDto> _sections = const [];
  List<SearchComicDto> _latest = const [];
  bool _loading = true;
  bool _loadingMore = false;
  bool _latestHasMore = false;
  int _latestPage = 1;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    var failed = false;
    try {
      final sections = await promoteHome();
      if (!mounted) return;
      setState(() => _sections = sections);
    } catch (error) {
      failed = true;
      if (mounted) setState(() => _error = error.toString());
    }
    try {
      final latest = await latestComics(page: 1);
      if (!mounted) return;
      setState(() {
        _latest = latest;
        _latestPage = 1;
        _latestHasMore = latest.length >= 80;
      });
    } catch (error) {
      failed = true;
      if (mounted && _error == null) {
        setState(() => _error = error.toString());
      }
    }
    if (mounted) {
      setState(() {
        _loading = false;
        if (!failed) _error = null;
      });
    }
  }

  Future<void> _loadMoreLatest() async {
    if (_loadingMore || !_latestHasMore) return;
    setState(() => _loadingMore = true);
    try {
      final next = await latestComics(page: _latestPage + 1);
      if (!mounted) return;
      setState(() {
        _latest = [..._latest, ...next];
        _latestPage += 1;
        _latestHasMore = next.length >= 80;
      });
    } catch (_) {
      if (mounted) setState(() => _latestHasMore = false);
    } finally {
      if (mounted) setState(() => _loadingMore = false);
    }
  }

  void _openComic(SearchComicDto comic) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => ComicDetailPage(
          comicId: comic.id.toInt(),
          initialName: comic.name,
          initialCoverUrl: comic.coverUrl,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final columns = columnsFor(widget.controller, ComicSurface.home, context);
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      strings.t('Discover', '发现'),
                      style: theme.textTheme.headlineSmall,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      strings.t(
                        'Updates, shelves and weekly picks.',
                        '更新、推荐与每周必看。',
                      ),
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: strings.t('Refresh', '刷新'),
                onPressed: _loading ? null : _load,
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
          const SizedBox(height: 12),
          TextField(
            readOnly: true,
            onTap: widget.onSearchTap,
            decoration: InputDecoration(
              hintText: strings.t('Search comics or JM id', '搜索漫画或 JM 号'),
              prefixIcon: const Icon(Icons.search),
              border: const OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: 14),
          Row(
            children: [
              Expanded(
                child: _DiscoveryButton(
                  icon: Icons.calendar_month,
                  label: strings.t('Weekly', '每周'),
                  onTap: widget.onWeeklyTap,
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _DiscoveryButton(
                  icon: Icons.leaderboard_outlined,
                  label: strings.t('Rankings', '排行榜'),
                  onTap: widget.onRankingTap,
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _DiscoveryButton(
                  icon: Icons.update,
                  label: strings.t('Serialization', '连载'),
                  onTap: widget.onSerializationTap,
                ),
              ),
            ],
          ),
          if (_error != null) ...[
            const SizedBox(height: 12),
            Card(
              color: scheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(14),
                child: SelectableText(_error!),
              ),
            ),
          ],
          if (_loading && _sections.isEmpty && _latest.isEmpty)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 64),
              child: Center(child: CircularProgressIndicator()),
            ),
          for (final section in _sections) ...[
            const SizedBox(height: 20),
            _SectionHeading(
              title: section.title,
              trailing: '${section.comics.length}',
              action: TextButton.icon(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => PromoteListPage(
                        sectionId: section.id,
                        title: section.title,
                      ),
                    ),
                  );
                },
                icon: const Icon(Icons.chevron_right, size: 18),
                label: Text(strings.t('View all', '查看全部')),
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              height: 188,
              child: ListView.separated(
                scrollDirection: Axis.horizontal,
                itemCount: section.comics.length,
                separatorBuilder: (_, _) => const SizedBox(width: 10),
                itemBuilder: (context, index) => _ShelfCard(
                  comic: section.comics[index],
                  onTap: () => _openComic(section.comics[index]),
                ),
              ),
            ),
          ],
          if (_latest.isNotEmpty) ...[
            const SizedBox(height: 24),
            Row(
              children: [
                Expanded(
                  child: _SectionHeading(
                    title: strings.t('Latest updates', '最新更新'),
                    trailing: '${_latest.length}',
                  ),
                ),
                ColumnPickerButton(
                  value: layoutValue(
                    widget.controller.settings.layout,
                    ComicSurface.home,
                  ),
                  onChanged: (value) =>
                      setColumns(widget.controller, ComicSurface.home, value),
                ),
              ],
            ),
            const SizedBox(height: 8),
            ComicList(comics: _latest, columns: columns, onTap: _openComic),
            if (_loadingMore)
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
            else if (_latestHasMore)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Center(
                  child: OutlinedButton.icon(
                    onPressed: _loadMoreLatest,
                    icon: const Icon(Icons.expand_more),
                    label: Text(strings.t('Load more', '加载更多')),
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

class _DiscoveryButton extends StatelessWidget {
  const _DiscoveryButton({
    required this.icon,
    required this.label,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      clipBehavior: Clip.antiAlias,
      margin: EdgeInsets.zero,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 14),
          child: Column(
            children: [
              Icon(icon, color: scheme.primary, size: 26),
              const SizedBox(height: 6),
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.labelLarge,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SectionHeading extends StatelessWidget {
  const _SectionHeading({
    required this.title,
    required this.trailing,
    this.action,
  });

  final String title;
  final String trailing;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Expanded(
          child: Text(
            title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        Text(
          trailing,
          style: Theme.of(context).textTheme.labelMedium
              ?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant),
        ),
      ],
    );
  }
}

class _ShelfCard extends StatelessWidget {
  const _ShelfCard({required this.comic, required this.onTap});

  final SearchComicDto comic;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return SizedBox(
      width: 112,
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: onTap,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ClipRRect(
              borderRadius: BorderRadius.circular(8),
              child: SizedBox(
                width: 112,
                height: 148,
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
            const SizedBox(height: 4),
            Text(
              comic.name,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: Theme.of(context).textTheme.labelMedium,
            ),
          ],
        ),
      ),
    );
  }
}
