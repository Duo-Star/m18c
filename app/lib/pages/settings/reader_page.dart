import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class ReaderSettingsPage extends StatelessWidget {
  const ReaderSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  void _update(ReaderSettingsDto reader, {bool immediate = true}) {
    controller.update(
      controller.draft.copyWith(reader: reader),
      immediate: immediate,
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Reader', '阅读器'),
      controller: controller,
      builder: (context) {
        final reader = controller.draft.reader;
        return [
          SettingsSection(
            title: strings.t('Layout', '布局'),
            icon: Icons.auto_stories_outlined,
            children: [
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'auto',
                    label: Text(strings.t('Auto', '自动')),
                  ),
                  ButtonSegment(
                    value: 'paged',
                    label: Text(strings.t('Paged', '翻页')),
                  ),
                  ButtonSegment(
                    value: 'vertical',
                    label: Text(strings.t('Scroll', '纵向')),
                  ),
                ],
                selected: {reader.mode},
                onSelectionChanged: (selected) =>
                    _update(reader.copyWith(mode: selected.first)),
              ),
              const SizedBox(height: 18),
              SettingsLabel(strings.t('Background', '背景')),
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'black',
                    label: Text(strings.t('Black', '黑色')),
                  ),
                  ButtonSegment(
                    value: 'dark',
                    label: Text(strings.t('Dark', '深灰')),
                  ),
                  ButtonSegment(
                    value: 'white',
                    label: Text(strings.t('White', '白色')),
                  ),
                ],
                selected: {reader.background},
                onSelectionChanged: (selected) =>
                    _update(reader.copyWith(background: selected.first)),
              ),
              const SizedBox(height: 18),
              SettingsLabel(strings.t('Reading direction', '阅读方向')),
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'ltr',
                    label: Text(strings.t('Left to right', '从左到右')),
                  ),
                  ButtonSegment(
                    value: 'rtl',
                    label: Text(strings.t('Right to left', '从右到左')),
                  ),
                ],
                selected: {reader.direction},
                onSelectionChanged: (selected) =>
                    _update(reader.copyWith(direction: selected.first)),
              ),
            ],
          ),
          SettingsSection(
            title: strings.t('Controls', '操作'),
            icon: Icons.touch_app_outlined,
            children: [
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Tap zones', '点击区域')),
                subtitle: Text(
                  strings.t(
                    'Tap the left or right edge to change pages.',
                    '点击左右边缘翻页，中间切换工具栏。',
                  ),
                ),
                value: reader.tapZones,
                onChanged: (value) => _update(reader.copyWith(tapZones: value)),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Double-tap zoom', '双击缩放')),
                subtitle: Text(
                  strings.t('Zoom in on the tapped point.', '在双击位置放大。'),
                ),
                value: reader.doubleTapZoom,
                onChanged: (value) =>
                    _update(reader.copyWith(doubleTapZoom: value)),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Page gap', '页面间隙')),
                subtitle: Text(
                  strings.t(
                    'Leave a small gap between pages in vertical mode.',
                    '纵向阅读时在页与页之间保留一点空隙。',
                  ),
                ),
                value: reader.pageGap,
                onChanged: (value) => _update(reader.copyWith(pageGap: value)),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(strings.t('Keep screen on', '屏幕常亮')),
                subtitle: Text(
                  strings.t(
                    'Prevent the screen from sleeping while reading.',
                    '阅读时保持屏幕常亮。',
                  ),
                ),
                value: reader.keepScreenOn,
                onChanged: (value) =>
                    _update(reader.copyWith(keepScreenOn: value)),
              ),
            ],
          ),
        ];
      },
    );
  }
}
