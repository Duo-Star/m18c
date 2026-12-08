import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

enum RankingPeriod { day, week, month }

class RankingView extends StatefulWidget {
  const RankingView({super.key, this.active = false});

  final bool active;

  @override
  State<RankingView> createState() => _RankingViewState();
}

class _RankingViewState extends State<RankingView> {
  bool _loaded = false;
  List<SearchComicDto> _comics = const [];
  bool _loading = false;
  bool _loadingMore = false;
  bool _hasMore = false;
  int _page = 0;
  int _request = 0;
  RankingPeriod _period = RankingPeriod.day;
  String? _error;

  @override
  void initState() {
    super.initState();
    if (widget.active) _ensureLoaded();
  }

  @override
  void didUpdateWidget(covariant RankingView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.active) _ensureLoaded();
  }

  void _ensureLoaded() {
    if (_loaded) return;
    _loaded = true;
    _load(1);
  }

  String get _periodValue => switch (_period) {
    RankingPeriod.day => 'day',
    RankingPeriod.week => 'week',
    RankingPeriod.month => 'month',
  };

  Future<void> _load(int page) async {
    if (page > 1 && (_loading || _loadingMore || !_hasMore)) return;
    final request = page == 1 ? ++_request : _request;
    setState(() {
      if (page == 1) {
        _loading = true;
      } else {
        _loadingMore = true;
      }
    });
    try {
      final result = await rankingComics(period: _periodValue, page: page);
      if (!mounted || request != _request) return;
      final comics = page == 1 ? result.comics : [..._comics, ...result.comics];
      setState(() {
        _comics = comics;
        _page = page;
        _error = null;
        _hasMore = result.comics.isNotEmpty && comics.length < result.total;
      });
    } catch (error) {
      if (!mounted || request != _request) return;
      if (page == 1) {
        setState(() => _error = error.toString());
      } else {
        setState(() => _hasMore = false);
      }
    } finally {
      if (mounted && request == _request) {
        setState(() {
          _loading = false;
          _loadingMore = false;
        });
      }
    }
  }

  void _selectPeriod(RankingPeriod period) {
    if (period == _period) return;
    setState(() {
      _period = period;
      _comics = const [];
      _page = 0;
      _hasMore = false;
      _error = null;
    });
    _load(1);
  }

  bool _onScroll(ScrollNotification notification) {
    if (notification.metrics.extentAfter < 500) {
      unawaited(_load(_page + 1));
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final controller = SettingsScope.of(context);
    final theme = Theme.of(context);
    final columns = columnsFor(controller, ComicSurface.home, context);
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 8, 0),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  strings.t('Rankings', '排行榜'),
                  style: theme.textTheme.headlineSmall,
                ),
              ),
              ColumnPickerButton(
                value: layoutValue(
                  controller.settings.layout,
                  ComicSurface.home,
                ),
                onChanged: (value) =>
                    setColumns(controller, ComicSurface.home, value),
              ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
          child: SegmentedButton<RankingPeriod>(
            segments: [
              ButtonSegment(
                value: RankingPeriod.day,
                label: Text(strings.t('Day', '日榜')),
              ),
              ButtonSegment(
                value: RankingPeriod.week,
                label: Text(strings.t('Week', '周榜')),
              ),
              ButtonSegment(
                value: RankingPeriod.month,
                label: Text(strings.t('Month', '月榜')),
              ),
            ],
            selected: {_period},
            onSelectionChanged: (selected) => _selectPeriod(selected.first),
          ),
        ),
        Expanded(
          child: NotificationListener<ScrollNotification>(
            onNotification: _onScroll,
            child: RefreshIndicator(
              onRefresh: () => _load(1),
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (_error != null)
                    Card(
                      color: Theme.of(context).colorScheme.errorContainer,
                      child: ListTile(
                        leading: const Icon(Icons.error_outline),
                        title: Text(strings.t('Failed to load', '加载失败')),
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
                      padding: EdgeInsets.symmetric(vertical: 64),
                      child: Center(child: CircularProgressIndicator()),
                    )
                  else if (!_loading && _comics.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 64),
                      child: Center(
                        child: Text(
                          strings.t('No comics found', '没有找到漫画'),
                          style: Theme.of(context).textTheme.bodyMedium
                              ?.copyWith(
                                color: Theme.of(context)
                                    .colorScheme
                                    .onSurfaceVariant,
                              ),
                        ),
                      ),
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
                    )
                  else if (_hasMore)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: Center(
                        child: OutlinedButton.icon(
                          onPressed: () => _load(_page + 1),
                          icon: const Icon(Icons.expand_more),
                          label: Text(strings.t('Load more', '加载更多')),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
