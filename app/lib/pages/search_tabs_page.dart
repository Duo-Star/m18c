import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/home_view.dart';
import 'package:m18c/pages/ranking_page.dart';
import 'package:m18c/pages/search_page.dart';
import 'package:m18c/pages/serialization_page.dart';
import 'package:m18c/pages/weekly_view.dart';
import 'package:m18c/settings/settings_controller.dart';

enum _SearchTab { home, search, weekly, ranking, serialization }

class SearchTabsPage extends StatefulWidget {
  const SearchTabsPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<SearchTabsPage> createState() => _SearchTabsPageState();
}

class _SearchTabsPageState extends State<SearchTabsPage> {
  _SearchTab _tab = _SearchTab.home;
  final _searchKey = GlobalKey<SearchPageState>();
  final _tabKeys = <_SearchTab, GlobalKey>{
    for (final tab in _SearchTab.values) tab: GlobalKey(),
  };

  void _selectTab(_SearchTab tab) {
    setState(() => _tab = tab);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (tab == _SearchTab.search) {
        _searchKey.currentState?.focusSearch();
      }
      final target = _tabKeys[tab]?.currentContext;
      if (target != null) {
        Scrollable.ensureVisible(
          target,
          alignment: 0.5,
          duration: const Duration(milliseconds: 220),
          curve: Curves.easeOut,
        );
      }
    });
  }

  String _label(AppStrings strings, _SearchTab tab) => switch (tab) {
    _SearchTab.home => strings.t('Home', '推荐'),
    _SearchTab.search => strings.t('Search', '搜索'),
    _SearchTab.weekly => strings.t('Weekly', '每周'),
    _SearchTab.ranking => strings.t('Rankings', '排行榜'),
    _SearchTab.serialization => strings.t('Serialization', '连载更新'),
  };

  IconData _icon(_SearchTab tab) => switch (tab) {
    _SearchTab.home => Icons.explore_outlined,
    _SearchTab.search => Icons.search,
    _SearchTab.weekly => Icons.calendar_month_outlined,
    _SearchTab.ranking => Icons.leaderboard_outlined,
    _SearchTab.serialization => Icons.update,
  };

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 6, 16, 0),
          child: Align(
            alignment: Alignment.centerLeft,
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: SegmentedButton<_SearchTab>(
                showSelectedIcon: false,
                style: ButtonStyle(
                  visualDensity: VisualDensity.compact,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  textStyle: WidgetStatePropertyAll(
                    theme.textTheme.labelMedium?.copyWith(fontSize: 12),
                  ),
                  padding: const WidgetStatePropertyAll(
                    EdgeInsets.symmetric(horizontal: 9),
                  ),
                  minimumSize: const WidgetStatePropertyAll(Size(0, 32)),
                ),
                segments: [
                  for (final tab in _SearchTab.values)
                    ButtonSegment(
                      value: tab,
                      label: KeyedSubtree(
                        key: _tabKeys[tab],
                        child: Text(_label(strings, tab)),
                      ),
                      icon: Icon(_icon(tab), size: 16),
                    ),
                ],
                selected: {_tab},
                onSelectionChanged: (selected) => _selectTab(selected.first),
              ),
            ),
          ),
        ),
        Expanded(
          child: IndexedStack(
            index: _tab.index,
            children: [
              HomeView(
                controller: widget.controller,
                onSearchTap: () => _selectTab(_SearchTab.search),
                onWeeklyTap: () => _selectTab(_SearchTab.weekly),
                onRankingTap: () => _selectTab(_SearchTab.ranking),
                onSerializationTap: () => _selectTab(_SearchTab.serialization),
              ),
              SearchPage(key: _searchKey, controller: widget.controller),
              WeeklyView(controller: widget.controller),
              RankingView(active: _tab == _SearchTab.ranking),
              SerializationView(active: _tab == _SearchTab.serialization),
            ],
          ),
        ),
      ],
    );
  }
}
