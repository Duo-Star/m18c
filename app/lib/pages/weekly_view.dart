import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class WeeklyView extends StatefulWidget {
  const WeeklyView({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<WeeklyView> createState() => _WeeklyViewState();
}

class _WeeklyViewState extends State<WeeklyView> {
  WeeklyInfoDto? _info;
  WeeklyListDto? _list;
  String? _categoryId;
  String _type = 'manga';
  String? _error;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _loadInfo();
  }

  Future<void> _loadInfo() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final info = await weeklyInfo();
      if (!mounted) return;
      final category =
          _categoryId ??
          (info.categories.isEmpty ? null : info.categories.first.id);
      final type = info.types.any((item) => item.id == _type)
          ? _type
          : (info.types.isEmpty ? 'manga' : info.types.first.id);
      setState(() {
        _info = info;
        _categoryId = category;
        _type = type;
      });
      if (category != null) await _loadList();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _loadList() async {
    final category = _categoryId;
    if (category == null) return;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final list = await weeklyList(categoryId: category, kind: _type);
      if (!mounted) return;
      setState(() => _list = list);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final info = _info;

    return RefreshIndicator(
      onRefresh: _loadInfo,
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  strings.t('Weekly picks', '每周必看'),
                  style: theme.textTheme.headlineSmall,
                ),
              ),
              ColumnPickerButton(
                value: layoutValue(
                  widget.controller.settings.layout,
                  ComicSurface.weekly,
                ),
                onChanged: (value) =>
                    setColumns(widget.controller, ComicSurface.weekly, value),
              ),
              IconButton(
                tooltip: strings.t('Refresh', '刷新'),
                onPressed: _loadInfo,
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
          const SizedBox(height: 12),
          if (info != null && info.categories.isNotEmpty)
            DropdownButton<int>(
              value: int.tryParse(_categoryId ?? ''),
              isExpanded: true,
              items: [
                for (final category in info.categories)
                  DropdownMenuItem(
                    value: int.tryParse(category.id),
                    child: Text(
                      (category.time.isEmpty ? category.title : category.time),
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
              ],
              onChanged: (value) {
                if (value == null) return;
                setState(() => _categoryId = value.toString());
                _loadList();
              },
            ),
          if (info != null && info.types.isNotEmpty) ...[
            const SizedBox(height: 12),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final type in info.types)
                  ChoiceChip(
                    label: Text(
                      type.title.isEmpty ? strings.t('All', '全部') : type.title,
                    ),
                    selected: _type == type.id,
                    onSelected: (_) {
                      setState(() => _type = type.id);
                      _loadList();
                    },
                  ),
              ],
            ),
          ],
          const SizedBox(height: 16),
          if (_error != null)
            Card(
              color: scheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: SelectableText(_error!),
              ),
            ),
          if (_loading && _list == null)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 64),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (_list != null)
            ComicList(
              comics: _list!.comics,
              columns: columnsFor(
                widget.controller,
                ComicSurface.weekly,
                context,
              ),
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
          const SizedBox(height: 24),
        ],
      ),
    );
  }
}
