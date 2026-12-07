import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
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
  List<SearchHistoryDto> _history = const [];

  static const _sortOptions = <_SortOption>[
    _SortOption('latest', 'Latest', '最新'),
    _SortOption('views', 'Most viewed', '最多浏览'),
    _SortOption('pictures', 'Most pages', '最多页数'),
    _SortOption('likes', 'Most liked', '最多点赞'),
  ];

  @override
  void initState() {
    super.initState();
    _loadHistory();
  }

  @override
  void dispose() {
    _controller.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  Future<void> _loadHistory() async {
    try {
      final history = await listSearchHistory(limit: 8);
      if (!mounted) return;
      setState(() => _history = history);
    } catch (_) {
      // Search history is optional; keep search usable.
    }
  }

  Future<void> _removeHistory(String keyword) async {
    try {
      await removeSearchHistory(keyword: keyword);
      await _loadHistory();
    } catch (_) {
      // Ignore history write failures.
    }
  }

  Future<void> _clearHistory() async {
    try {
      await clearSearchHistory();
      await _loadHistory();
    } catch (_) {
      // Ignore history write failures.
    }
  }

  Future<void> _search({int page = 1}) async {
    final keyword = _controller.text.trim();
    if (keyword.isEmpty) {
      setState(
        () => _error = AppStrings.of(context).t(
          'Enter a keyword or a JM id.',
          '请输入关键词或 JM 号。',
        ),
      );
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
      unawaited(
        recordSearch(keyword: keyword)
            .then((_) => _loadHistory())
            .catchError((Object _) {}),
      );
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
    final strings = AppStrings.of(context);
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
                decoration: InputDecoration(
                  labelText: strings.t('Keyword or JM id', '关键词或 JM 号'),
                  hintText: strings.t(
                    'e.g. 蓦然回首 or 384524',
                    '例如：蓦然回首 或 384524',
                  ),
                  prefixIcon: const Icon(Icons.search),
                  border: const OutlineInputBorder(),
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
              label: Text(strings.t('Search', '搜索')),
            ),
          ],
        ),
        if (_page == null && _history.isNotEmpty) ...[
          const SizedBox(height: 12),
          Row(
            children: [
              Text(
                strings.t('Recent searches', '最近搜索'),
                style: theme.textTheme.labelLarge?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
              const Spacer(),
              TextButton(
                onPressed: _clearHistory,
                child: Text(strings.t('Clear', '清空')),
              ),
            ],
          ),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final entry in _history)
                InputChip(
                  label: Text(entry.keyword),
                  onPressed: () {
                    _controller.text = entry.keyword;
                    _search();
                  },
                  onDeleted: () => _removeHistory(entry.keyword),
                ),
            ],
          ),
        ],
        const SizedBox(height: 12),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final option in _sortOptions)
              ChoiceChip(
                label: Text(strings.t(option.label, option.labelZh)),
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
                strings.t('Search failed', '搜索失败'),
                style: TextStyle(color: scheme.onErrorContainer),
              ),
              subtitle: SelectableText(
                _error!,
                style: TextStyle(color: scheme.onErrorContainer),
              ),
              trailing: IconButton(
                tooltip: strings.t('Retry', '重试'),
                onPressed: _loading ? null : () => _search(page: _currentPage),
                icon: Icon(Icons.refresh, color: scheme.onErrorContainer),
              ),
            ),
          ),
        if (_page == null && !_loading && _error == null)
          _EmptyState(
            icon: Icons.travel_explore,
            title: strings.t('Find something to read', '找点想看的'),
            description: strings.t(
              'Search by keyword or JM id. Results open the reader without '
              'downloading the chapter first.',
              '按关键词或 JM 号搜索，结果可直接进入阅读，无需先下载章节。',
            ),
          ),
        if (_page != null) ...[
          Text(
            strings.t(
              '${_page!.comics.length} results · page $_currentPage/$_totalPages',
              '${_page!.comics.length} 个结果 · 第 $_currentPage/$_totalPages 页',
            ),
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
                    label: Text(strings.t('Previous', '上一页')),
                  ),
                  const SizedBox(width: 12),
                  Text('$_currentPage / $_totalPages'),
                  const SizedBox(width: 12),
                  OutlinedButton.icon(
                    onPressed: _currentPage < _totalPages && !_loading
                        ? () => _search(page: _currentPage + 1)
                        : null,
                    icon: const Icon(Icons.chevron_right),
                    label: Text(strings.t('Next', '下一页')),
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
  const _SortOption(this.value, this.label, this.labelZh);

  final String value;
  final String label;
  final String labelZh;
}
