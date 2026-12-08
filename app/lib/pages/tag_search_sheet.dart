import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

Future<void> showTagSearchSheet({
  required BuildContext context,
  required String tag,
}) {
  return showKeywordSearchSheet(
    context: context,
    keyword: tag,
    heading: '#$tag',
  );
}

Future<void> showAuthorSearchSheet({
  required BuildContext context,
  required String author,
}) {
  return showKeywordSearchSheet(
    context: context,
    keyword: author,
    heading: author,
  );
}

Future<void> showKeywordSearchSheet({
  required BuildContext context,
  required String keyword,
  required String heading,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    showDragHandle: true,
    builder: (_) => _TagSearchSheet(keyword: keyword, heading: heading),
  );
}

class _TagSearchSheet extends StatefulWidget {
  const _TagSearchSheet({required this.keyword, required this.heading});

  final String keyword;
  final String heading;

  @override
  State<_TagSearchSheet> createState() => _TagSearchSheetState();
}

class _TagSearchSheetState extends State<_TagSearchSheet> {
  List<SearchComicDto> _comics = const [];
  bool _loading = true;
  bool _loadingMore = false;
  bool _hasMore = false;
  int _page = 0;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load(1);
  }

  Future<void> _load(int page) async {
    if (page > 1 && (_loadingMore || !_hasMore)) return;
    setState(() {
      if (page == 1) {
        _loading = true;
      } else {
        _loadingMore = true;
      }
    });
    try {
      final result = await searchComics(
        keyword: widget.keyword,
        page: page,
        sort: 'latest',
      );
      if (!mounted) return;
      setState(() {
        _comics = page == 1 ? result.comics : [..._comics, ...result.comics];
        _page = page;
        _error = null;
        _hasMore = result.total.toInt() > page * 80;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) {
        setState(() {
          _loading = false;
          _loadingMore = false;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final controller = SettingsScope.of(context);
    final columns = columnsFor(controller, ComicSurface.search, context);
    return DraggableScrollableSheet(
      expand: false,
      initialChildSize: 0.85,
      minChildSize: 0.45,
      maxChildSize: 0.95,
      builder: (context, scrollController) =>
          NotificationListener<ScrollNotification>(
            onNotification: (notification) {
              if (notification.metrics.extentAfter < 320) {
                _load(_page + 1);
              }
              return false;
            },
            child: ListView(
              controller: scrollController,
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        widget.heading,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                    ),
                    ColumnPickerButton(
                      value: layoutValue(
                        controller.settings.layout,
                        ComicSurface.search,
                      ),
                      onChanged: (value) =>
                          setColumns(controller, ComicSurface.search, value),
                    ),
                    IconButton(
                      tooltip: strings.t('Close', '关闭'),
                      onPressed: () => Navigator.of(context).pop(),
                      icon: const Icon(Icons.close),
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                Text(
                  strings.t(
                    'Search results for “${widget.keyword}”',
                    '关键词为“${widget.keyword}”的搜索结果',
                  ),
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: Theme.of(context).colorScheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: 12),
                if (_error != null)
                  Card(
                    color: Theme.of(context).colorScheme.errorContainer,
                    child: ListTile(
                      leading: const Icon(Icons.error_outline),
                      title: Text(strings.t('Search failed', '搜索失败')),
                      subtitle: SelectableText(_error!),
                      trailing: IconButton(
                        tooltip: strings.t('Retry', '重试'),
                        onPressed: () => _load(1),
                        icon: const Icon(Icons.refresh),
                      ),
                    ),
                  ),
                if (_loading && _comics.isEmpty)
                  const Padding(
                    padding: EdgeInsets.symmetric(vertical: 56),
                    child: Center(child: CircularProgressIndicator()),
                  )
                else if (_comics.isEmpty && _error == null)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 56),
                    child: Center(child: Text(strings.t('No results', '没有结果'))),
                  )
                else
                  ComicList(
                    comics: _comics,
                    columns: columns,
                    onTap: (comic) {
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
                if (_loadingMore)
                  const Padding(
                    padding: EdgeInsets.symmetric(vertical: 16),
                    child: Center(
                      child: SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      ),
                    ),
                  ),
              ],
            ),
          ),
    );
  }
}
