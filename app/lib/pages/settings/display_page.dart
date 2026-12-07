import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class DisplaySettingsPage extends StatelessWidget {
  const DisplaySettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  void _set(LayoutSettingsDto layout) {
    controller.update(
      controller.draft.copyWith(layout: layout),
      immediate: true,
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Display', '显示'),
      controller: controller,
      builder: (context) {
        final layout = controller.draft.layout;
        final max = maxLayoutColumns(context);
        return [
          SettingsSection(
            title: strings.t('Comic lists', '漫画列表'),
            icon: Icons.grid_view_outlined,
            children: [
              Text(
                strings.t(
                  'Each page remembers its own column count. This screen supports up to $max columns.',
                  '每个页面独立记忆列数。当前屏幕最多 $max 列。',
                ),
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  color: Theme.of(context).colorScheme.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: 14),
              _LayoutRow(
                label: strings.t('Home', '首页'),
                value: layout.home,
                max: max,
                onChanged: (value) => _set(layout.copyWith(home: value)),
              ),
              _LayoutRow(
                label: strings.t('Search', '搜索'),
                value: layout.search,
                max: max,
                onChanged: (value) => _set(layout.copyWith(search: value)),
              ),
              _LayoutRow(
                label: strings.t('Favorites', '收藏'),
                value: layout.favorites,
                max: max,
                onChanged: (value) => _set(layout.copyWith(favorites: value)),
              ),
              _LayoutRow(
                label: strings.t('Weekly', '每周'),
                value: layout.weekly,
                max: max,
                onChanged: (value) => _set(layout.copyWith(weekly: value)),
              ),
              _LayoutRow(
                label: strings.t('Library', '库存'),
                value: layout.library_,
                max: max,
                onChanged: (value) => _set(layout.copyWith(library: value)),
              ),
              _LayoutRow(
                label: strings.t('Related', '相关推荐'),
                value: layout.related,
                max: max,
                onChanged: (value) => _set(layout.copyWith(related: value)),
              ),
            ],
          ),
        ];
      },
    );
  }
}

class _LayoutRow extends StatelessWidget {
  const _LayoutRow({
    required this.label,
    required this.value,
    required this.max,
    required this.onChanged,
  });

  final String label;
  final int value;
  final int max;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        children: [
          Expanded(child: Text(label)),
          DropdownButton<int>(
            value: value,
            underline: const SizedBox.shrink(),
            items: [
              DropdownMenuItem(value: 0, child: Text(strings.t('Auto', '自动'))),
              for (var columns = 1; columns <= 6; columns++)
                DropdownMenuItem(
                  value: columns,
                  enabled: columns <= max,
                  child: Text(
                    '$columns',
                    style: TextStyle(
                      color: columns > max
                          ? Theme.of(context).disabledColor
                          : null,
                    ),
                  ),
                ),
            ],
            onChanged: (value) {
              if (value != null) onChanged(value);
            },
          ),
        ],
      ),
    );
  }
}
