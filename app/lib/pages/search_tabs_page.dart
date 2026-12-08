import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/home_view.dart';
import 'package:m18c/pages/search_page.dart';
import 'package:m18c/pages/weekly_view.dart';
import 'package:m18c/settings/settings_controller.dart';

class SearchTabsPage extends StatefulWidget {
  const SearchTabsPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<SearchTabsPage> createState() => _SearchTabsPageState();
}

class _SearchTabsPageState extends State<SearchTabsPage> {
  int _index = 0;
  final _searchKey = GlobalKey<SearchPageState>();

  void _openSearch() {
    setState(() => _index = 1);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _searchKey.currentState?.focusSearch();
    });
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 0),
          child: Align(
            alignment: Alignment.centerLeft,
            child: SegmentedButton<int>(
              segments: [
                ButtonSegment(
                  value: 0,
                  label: Text(strings.t('Home', '推荐')),
                  icon: const Icon(Icons.explore_outlined),
                ),
                ButtonSegment(
                  value: 1,
                  label: Text(strings.t('Search', '搜索')),
                  icon: const Icon(Icons.search),
                ),
                ButtonSegment(
                  value: 2,
                  label: Text(strings.t('Weekly', '每周')),
                  icon: const Icon(Icons.calendar_month_outlined),
                ),
              ],
              selected: {_index},
              onSelectionChanged: (selected) =>
                  setState(() => _index = selected.first),
            ),
          ),
        ),
        Expanded(
          child: IndexedStack(
            index: _index,
            children: [
              HomeView(
                controller: widget.controller,
                onSearchTap: _openSearch,
                onWeeklyTap: () => setState(() => _index = 2),
              ),
              SearchPage(key: _searchKey, controller: widget.controller),
              WeeklyView(controller: widget.controller),
            ],
          ),
        ),
      ],
    );
  }
}
