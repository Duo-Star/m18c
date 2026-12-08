import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/download/download_monitor.dart';
import 'package:m18c/download/download_service.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/favorites_page.dart';
import 'package:m18c/pages/downloads_page.dart';
import 'package:m18c/pages/library_page.dart';
import 'package:m18c/pages/search_tabs_page.dart';
import 'package:m18c/pages/settings_page.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/state/refresh_flags.dart';

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    required this.settingsController,
    required this.isDark,
    required this.onToggleTheme,
  });

  final SettingsController settingsController;
  final bool isDark;
  final VoidCallback onToggleTheme;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  int _index = 0;
  final _libraryKey = GlobalKey<LibraryPageState>();
  final _favoritesKey = GlobalKey<FavoritesPageState>();
  final _knownCompleted = <int>{};
  bool _completedReady = false;

  @override
  void initState() {
    super.initState();
    widget.settingsController.addListener(_syncDownloadService);
    DownloadMonitor.instance.addListener(_onDownloadMonitor);
    DownloadMonitor.instance.start();
    _syncDownloadService();
  }

  @override
  void dispose() {
    widget.settingsController.removeListener(_syncDownloadService);
    DownloadMonitor.instance.removeListener(_onDownloadMonitor);
    super.dispose();
  }

  void _onDownloadMonitor() {
    _syncDownloadService();
    final completed = DownloadMonitor.instance.jobs
        .where((job) => job.status == 'completed')
        .map((job) => job.id)
        .toSet();
    if (!_completedReady) {
      _knownCompleted
        ..clear()
        ..addAll(completed);
      _completedReady = true;
      return;
    }
    final fresh = completed.difference(_knownCompleted);
    _knownCompleted
      ..clear()
      ..addAll(completed);
    if (fresh.isEmpty) return;
    RefreshFlags.instance.markLibraryDirty();
    if (_index == 2) {
      RefreshFlags.instance.clearLibrary();
      unawaited(_libraryKey.currentState?.refresh() ?? Future<void>.value());
    }
  }

  void _openDownloads() {
    Navigator.of(context)
        .push(MaterialPageRoute<void>(builder: (_) => const DownloadsPage()));
  }

  String _downloadTooltip(AppStrings strings, DownloadMonitor monitor) {
    final parts = <String>[];
    if (monitor.runningCount > 0) {
      parts.add(
        strings.t(
          '${monitor.runningCount} downloading',
          '${monitor.runningCount} 个下载中',
        ),
      );
    }
    if (monitor.queuedCount > 0) {
      parts.add(
        strings.t(
          '${monitor.queuedCount} queued',
          '${monitor.queuedCount} 个排队',
        ),
      );
    }
    if (monitor.pausedCount > 0) {
      parts.add(
        strings.t(
          '${monitor.pausedCount} paused',
          '${monitor.pausedCount} 个暂停',
        ),
      );
    }
    if (monitor.failedCount > 0) {
      parts.add(
        strings.t(
          '${monitor.failedCount} failed',
          '${monitor.failedCount} 个失败',
        ),
      );
    }
    final title = strings.t('Downloads', '下载');
    return parts.isEmpty ? title : '$title · ${parts.join(' · ')}';
  }

  void _selectDestination(int value) {
    setState(() => _index = value);
    if (value == 2 && RefreshFlags.instance.libraryDirty) {
      RefreshFlags.instance.clearLibrary();
      unawaited(_libraryKey.currentState?.refresh() ?? Future<void>.value());
    }
    if (value == 1 && RefreshFlags.instance.favoritesDirty) {
      RefreshFlags.instance.clearFavorites();
      unawaited(_favoritesKey.currentState?.refresh() ?? Future<void>.value());
    }
  }

  void _syncDownloadService() {
    unawaited(
      DownloadService.configure(
        enabled: widget.settingsController.settings.download.backgroundService,
      ),
    );
    unawaited(DownloadService.sync(DownloadMonitor.instance.jobs));
  }

  static const _destinations = <_Destination>[
    _Destination(
      label: 'Search',
      labelZh: '搜索',
      icon: Icons.search_outlined,
      selectedIcon: Icons.search,
    ),
    _Destination(
      label: 'Favorites',
      labelZh: '收藏',
      icon: Icons.favorite_outline,
      selectedIcon: Icons.favorite,
    ),
    _Destination(
      label: 'Library',
      labelZh: '库存',
      icon: Icons.collections_bookmark_outlined,
      selectedIcon: Icons.collections_bookmark,
    ),
    _Destination(
      label: 'Settings',
      labelZh: '设置',
      icon: Icons.settings_outlined,
      selectedIcon: Icons.settings,
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final wide = MediaQuery.sizeOf(context).width >= 900;
    final pages = <Widget>[
      SearchTabsPage(controller: widget.settingsController),
      FavoritesPage(key: _favoritesKey, controller: widget.settingsController),
      LibraryPage(key: _libraryKey, controller: widget.settingsController),
      SettingsPage(controller: widget.settingsController),
    ];
    final page = IndexedStack(index: _index, children: pages);

    return Scaffold(
      appBar: AppBar(
        title: const Text('m18c'),
        actions: [
          ListenableBuilder(
            listenable: DownloadMonitor.instance,
            builder: (context, _) {
              final monitor = DownloadMonitor.instance;
              final count = monitor.unfinishedCount;
              final scheme = Theme.of(context).colorScheme;
              final color = monitor.failedCount > 0
                  ? scheme.error
                  : monitor.activeCount > 0
                  ? scheme.primary
                  : scheme.tertiary;
              return Badge(
                isLabelVisible: count > 0,
                backgroundColor: color,
                label: Text(count > 99 ? '99+' : '$count'),
                child: IconButton(
                  tooltip: _downloadTooltip(strings, monitor),
                  onPressed: _openDownloads,
                  icon: const Icon(Icons.download_outlined),
                ),
              );
            },
          ),
          IconButton(
            tooltip: widget.isDark
                ? strings.t('Switch to light', '切换到日间')
                : strings.t('Switch to dark', '切换到夜间'),
            onPressed: widget.onToggleTheme,
            icon: Icon(
              widget.isDark
                  ? Icons.light_mode_outlined
                  : Icons.dark_mode_outlined,
            ),
          ),
          const SizedBox(width: 4),
        ],
      ),
      body: wide
          ? Row(
              children: [
                NavigationRail(
                  selectedIndex: _index,
                  onDestinationSelected: _selectDestination,
                  labelType: NavigationRailLabelType.all,
                  leading: const Padding(
                    padding: EdgeInsets.symmetric(vertical: 8),
                    child: _BrandMark(),
                  ),
                  destinations: [
                    for (final item in _destinations)
                      NavigationRailDestination(
                        icon: Icon(item.icon),
                        selectedIcon: Icon(item.selectedIcon),
                        label: Text(strings.t(item.label, item.labelZh)),
                      ),
                  ],
                ),
                const VerticalDivider(width: 1),
                Expanded(child: page),
              ],
            )
          : page,
      bottomNavigationBar: wide
          ? null
          : NavigationBar(
              selectedIndex: _index,
              onDestinationSelected: _selectDestination,
              destinations: [
                for (final item in _destinations)
                  NavigationDestination(
                    icon: Icon(item.icon),
                    selectedIcon: Icon(item.selectedIcon),
                    label: strings.t(item.label, item.labelZh),
                  ),
              ],
            ),
    );
  }
}

class _Destination {
  const _Destination({
    required this.label,
    required this.labelZh,
    required this.icon,
    required this.selectedIcon,
  });

  final String label;
  final String labelZh;
  final IconData icon;
  final IconData selectedIcon;
}

class _BrandMark extends StatelessWidget {
  const _BrandMark();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      width: 40,
      height: 40,
      decoration: BoxDecoration(
        color: scheme.primaryContainer,
        borderRadius: BorderRadius.circular(12),
      ),
      alignment: Alignment.center,
      child: Text(
        'm',
        style: TextStyle(
          color: scheme.onPrimaryContainer,
          fontWeight: FontWeight.w700,
          fontSize: 20,
        ),
      ),
    );
  }
}
