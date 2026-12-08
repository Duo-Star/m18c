import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class PromoteListPage extends StatefulWidget {
  const PromoteListPage({
    super.key,
    required this.sectionId,
    required this.title,
  });

  final String sectionId;
  final String title;

  @override
  State<PromoteListPage> createState() => _PromoteListPageState();
}

class _PromoteListPageState extends State<PromoteListPage> {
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
      final result = await promoteList(sectionId: widget.sectionId, page: page);
      if (!mounted) return;
      setState(() {
        _comics = page == 1 ? result.comics : [..._comics, ...result.comics];
        _page = page;
        _error = null;
        _hasMore = result.comics.length >= 20;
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
    final columns = columnsFor(controller, ComicSurface.home, context);
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.title, maxLines: 1, overflow: TextOverflow.ellipsis),
        actions: [
          ColumnPickerButton(
            value: layoutValue(controller.settings.layout, ComicSurface.home),
            onChanged: (value) =>
                setColumns(controller, ComicSurface.home, value),
          ),
        ],
      ),
      body: ListView(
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
              padding: const EdgeInsets.symmetric(vertical: 12),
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
    );
  }
}
