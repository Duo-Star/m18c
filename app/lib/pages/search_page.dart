import 'package:material_ui/material_ui.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/src/rust/api.dart';

class SearchPage extends StatefulWidget {
  const SearchPage({super.key});

  @override
  State<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends State<SearchPage> {
  final _controller = TextEditingController();
  final _scrollController = ScrollController();

  _SortOption _sort = _sortOptions.first;
  SearchPageDto? _page;
  String? _error;
  bool _loading = false;
  int _currentPage = 1;

  static const _sortOptions = <_SortOption>[
    _SortOption('latest', 'Latest'),
    _SortOption('views', 'Most viewed'),
    _SortOption('pictures', 'Most pages'),
    _SortOption('likes', 'Most liked'),
  ];

  @override
  void dispose() {
    _controller.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  Future<void> _search({int page = 1}) async {
    final keyword = _controller.text.trim();
    if (keyword.isEmpty) {
      setState(() => _error = 'Enter a keyword or a JM id.');
      return;
    }

    setState(() {
      _loading = true;
      _error = null;
    });

    try {
      final result = await searchComics(
        keyword: keyword,
        page: page,
        sort: _sort.value,
      );
      if (!mounted) return;
      setState(() {
        _page = result;
        _currentPage = page;
      });
      if (_scrollController.hasClients) {
        _scrollController.animateTo(
          0,
          duration: const Duration(milliseconds: 200),
          curve: Curves.easeOut,
        );
      }
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  int get _totalPages {
    final total = _page?.total.toInt() ?? 0;
    if (total <= 0) return 0;
    return (total + 79) ~/ 80;
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    return ListView(
      controller: _scrollController,
      padding: const EdgeInsets.all(16),
      children: [
        Row(
          children: [
            Expanded(
              child: TextField(
                controller: _controller,
                textInputAction: TextInputAction.search,
                onSubmitted: (_) => _search(),
                decoration: const InputDecoration(
                  labelText: 'Keyword or JM id',
                  hintText: 'e.g. 蓦然回首 or 384524',
                  prefixIcon: Icon(Icons.search),
                  border: OutlineInputBorder(),
                ),
              ),
            ),
            const SizedBox(width: 12),
            FilledButton.icon(
              onPressed: _loading ? null : () => _search(),
              icon: _loading
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.search),
              label: const Text('Search'),
            ),
          ],
        ),
        const SizedBox(height: 12),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final option in _sortOptions)
              ChoiceChip(
                label: Text(option.label),
                selected: _sort.value == option.value,
                onSelected: (_) {
                  setState(() => _sort = option);
                  if (_page != null) _search();
                },
              ),
          ],
        ),
        const SizedBox(height: 16),
        if (_error != null)
          Card(
            color: scheme.errorContainer,
            child: ListTile(
              leading: Icon(Icons.error_outline, color: scheme.onErrorContainer),
              title: Text(
                'Search failed',
                style: TextStyle(color: scheme.onErrorContainer),
              ),
              subtitle: SelectableText(
                _error!,
                style: TextStyle(color: scheme.onErrorContainer),
              ),
              trailing: IconButton(
                tooltip: 'Retry',
                onPressed: _loading ? null : () => _search(page: _currentPage),
                icon: Icon(Icons.refresh, color: scheme.onErrorContainer),
              ),
            ),
          ),
        if (_page == null && !_loading && _error == null)
          _EmptyState(
            icon: Icons.travel_explore,
            title: 'Find something to read',
            description:
                'Search by keyword or JM id. Results open the reader without '
                'downloading the chapter first.',
          ),
        if (_page != null) ...[
          Text(
            '${_page!.comics.length} results · page $_currentPage/$_totalPages',
            style: theme.textTheme.labelLarge?.copyWith(
              color: scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 8),
          for (final comic in _page!.comics) ...[
            _ComicCard(
              comic: comic,
              onTap: () {
                Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => ComicDetailPage(
                      comicId: comic.id.toInt(),
                      initialName: comic.name,
                      initialCoverUrl: comic.coverUrl,
                    ),
                  ),
                );
              },
            ),
            const SizedBox(height: 8),
          ],
          if (_totalPages > 1)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  OutlinedButton.icon(
                    onPressed: _currentPage > 1 && !_loading
                        ? () => _search(page: _currentPage - 1)
                        : null,
                    icon: const Icon(Icons.chevron_left),
                    label: const Text('Previous'),
                  ),
                  const SizedBox(width: 12),
                  Text('$_currentPage / $_totalPages'),
                  const SizedBox(width: 12),
                  OutlinedButton.icon(
                    onPressed: _currentPage < _totalPages && !_loading
                        ? () => _search(page: _currentPage + 1)
                        : null,
                    icon: const Icon(Icons.chevron_right),
                    label: const Text('Next'),
                  ),
                ],
              ),
            ),
        ],
      ],
    );
  }
}

class _ComicCard extends StatelessWidget {
  const _ComicCard({required this.comic, required this.onTap});

  final SearchComicDto comic;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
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
                  child: Image.network(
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
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.primary,
                      ),
                    ),
                    const SizedBox(height: 6),
                    Text(
                      [comic.category, comic.categorySub]
                          .where((value) => value.isNotEmpty)
                          .join(' · '),
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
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

class _EmptyState extends StatelessWidget {
  const _EmptyState({
    required this.icon,
    required this.title,
    required this.description,
  });

  final IconData icon;
  final String title;
  final String description;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 48),
      child: Column(
        children: [
          Icon(icon, size: 56, color: scheme.primary),
          const SizedBox(height: 16),
          Text(title, style: Theme.of(context).textTheme.titleLarge),
          const SizedBox(height: 8),
          Text(
            description,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodyMedium?.copyWith(
              color: scheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}

class _SortOption {
  const _SortOption(this.value, this.label);

  final String value;
  final String label;
}
