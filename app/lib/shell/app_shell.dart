import 'package:material_ui/material_ui.dart';
import 'package:m18c/pages/bridge_page.dart';
import 'package:m18c/pages/search_page.dart';
import 'package:m18c/pages/placeholder_page.dart';

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    required this.isDark,
    required this.onToggleTheme,
  });

  final bool isDark;
  final VoidCallback onToggleTheme;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  int _index = 0;

  static const _destinations = <_Destination>[
    _Destination(
      label: 'Search',
      icon: Icons.search_outlined,
      selectedIcon: Icons.search,
      description: 'Search comics, open a chapter and read instantly.',
    ),
    _Destination(
      label: 'Library',
      icon: Icons.collections_bookmark_outlined,
      selectedIcon: Icons.collections_bookmark,
      description: 'Browse downloaded comics and export CBZ/PDF.',
    ),
    _Destination(
      label: 'Downloads',
      icon: Icons.download_outlined,
      selectedIcon: Icons.download,
      description: 'Queue, progress, pause/resume and retry.',
    ),
    _Destination(
      label: 'Bridge',
      icon: Icons.hub_outlined,
      selectedIcon: Icons.hub,
      description: 'Flutter ↔ Rust integration spike (Phase 0).',
    ),
    _Destination(
      label: 'Settings',
      icon: Icons.settings_outlined,
      selectedIcon: Icons.settings,
      description: 'Network, mirrors, proxy, reader and storage.',
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final wide = MediaQuery.sizeOf(context).width >= 900;
    final pages = <Widget>[
      const SearchPage(),
      PlaceholderPage(
        title: _destinations[1].label,
        icon: _destinations[1].selectedIcon,
        description: _destinations[1].description,
      ),
      PlaceholderPage(
        title: _destinations[2].label,
        icon: _destinations[2].selectedIcon,
        description: _destinations[2].description,
      ),
      const BridgePage(),
      PlaceholderPage(
        title: _destinations[4].label,
        icon: _destinations[4].selectedIcon,
        description: _destinations[4].description,
      ),
    ];
    final page = IndexedStack(index: _index, children: pages);

    return Scaffold(
      appBar: AppBar(
        title: const Text('m18c'),
        actions: [
          IconButton(
            tooltip: widget.isDark ? 'Switch to light' : 'Switch to dark',
            onPressed: widget.onToggleTheme,
            icon: Icon(
              widget.isDark ? Icons.light_mode_outlined : Icons.dark_mode_outlined,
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
                  onDestinationSelected: (value) =>
                      setState(() => _index = value),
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
                        label: Text(item.label),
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
              onDestinationSelected: (value) => setState(() => _index = value),
              destinations: [
                for (final item in _destinations)
                  NavigationDestination(
                    icon: Icon(item.icon),
                    selectedIcon: Icon(item.selectedIcon),
                    label: item.label,
                  ),
              ],
            ),
    );
  }

}

class _Destination {
  const _Destination({
    required this.label,
    required this.icon,
    required this.selectedIcon,
    required this.description,
  });

  final String label;
  final IconData icon;
  final IconData selectedIcon;
  final String description;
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
