import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class RelatedPage extends StatelessWidget {
  const RelatedPage({super.key, required this.comics, this.comicName});

  final List<SearchComicDto> comics;
  final String? comicName;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final controller = SettingsScope.of(context);
    final columns = columnsFor(controller, ComicSurface.related, context);
    return Scaffold(
      appBar: AppBar(
        title: Text(
          comicName == null
              ? strings.t('Related', '相关推荐')
              : strings.t('Related to $comicName', '$comicName · 相关推荐'),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        actions: [
          ColumnPickerButton(
            value: layoutValue(
              controller.settings.layout,
              ComicSurface.related,
            ),
            onChanged: (value) =>
                setColumns(controller, ComicSurface.related, value),
          ),
        ],
      ),
      body: comics.isEmpty
          ? Center(child: Text(strings.t('No related comics', '暂无相关推荐')))
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                ComicList(
                  comics: comics,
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
              ],
            ),
    );
  }
}
