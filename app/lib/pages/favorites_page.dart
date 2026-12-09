import 'package:material_ui/material_ui.dart';
import 'package:m18c/download/download_service.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/pages/comic_detail_page.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/state/refresh_flags.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/comic_list.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class FavoritesPage extends StatefulWidget {
  const FavoritesPage({super.key, required this.controller});

  final SettingsController controller;

  @override
  State<FavoritesPage> createState() => FavoritesPageState();
}

class FavoritesPageState extends State<FavoritesPage> {
  static const _pageSize = 20;

  final _username = TextEditingController();
  final _password = TextEditingController();
  UserProfileDto? _user;
  FavoritePageDto? _page;
  String? _error;
  bool _loading = true;
  bool _busy = false;
  int _pageIndex = 1;
  String _sort = 'mr';
  int _folderId = 0;
  Set<int> _localComicIds = const {};

  @override
  void initState() {
    super.initState();
    _loadUser();
  }

  @override
  void dispose() {
    _username.dispose();
    _password.dispose();
    super.dispose();
  }

  Future<void> refresh() async {
    if (_user == null) {
      await _loadUser();
    } else {
      await _loadFavorites();
    }
  }

  Future<void> _loadUser() async {
    try {
      final user = await getCurrentUser();
      if (!mounted) return;
      setState(() {
        _user = user;
        _loading = false;
      });
      if (user != null) await _loadFavorites();
    } catch (error) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _error = error.toString();
      });
    }
  }

  Future<void> _login() async {
    final username = _username.text.trim();
    final password = _password.text;
    if (username.isEmpty || password.isEmpty) {
      setState(
        () =>
            _error = AppStrings.of(context)
                .t('Enter username and password.', '请输入用户名和密码。'),
      );
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final user = await login(username: username, password: password);
      _password.clear();
      if (!mounted) return;
      setState(() => _user = user);
      await _loadFavorites();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _logout() async {
    await logout();
    if (!mounted) return;
    setState(() {
      _user = null;
      _page = null;
      _error = null;
      _folderId = 0;
    });
  }

  Future<void> _loadFavorites({int? page}) async {
    final target = page ?? _pageIndex;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final result = await favoritePage(
        page: target,
        sort: _sort,
        folderId: _folderId,
      );
      Set<int> localComicIds = _localComicIds;
      try {
        final library = await scanLibrary();
        localComicIds = {
          for (final comic in library)
            if (comic.chapters.any((chapter) => chapter.completed))
              comic.comicId.toInt(),
        };
      } catch (_) {
        // The favorites page still works without the local badge.
      }
      RefreshFlags.instance.clearFavorites();
      if (!mounted) return;
      setState(() {
        _page = result;
        _pageIndex = target;
        _localComicIds = localComicIds;
      });
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _removeFavorite(SearchComicDto comic) async {
    try {
      await toggleFavorite(comicId: comic.id);
      await _loadFavorites();
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    }
  }

  Future<void> _confirmRemoveFavorite(SearchComicDto comic) async {
    final strings = AppStrings.of(context);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(strings.t('Remove favorite?', '取消收藏？')),
        content: Text(comic.name),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(strings.t('Cancel', '取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(strings.t('Remove', '取消收藏')),
          ),
        ],
      ),
    );
    if (confirmed == true) await _removeFavorite(comic);
  }

  Future<void> _downloadAll() async {
    final strings = AppStrings.of(context);
    setState(() => _busy = true);
    try {
      final plan = await planFavoritesDownload(folderId: _folderId);
      if (!mounted) return;
      if (plan.newChapters == 0) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              strings.t(
                'All chapters are already in the local library.',
                '所有章节都已经在本地库存中。',
              ),
            ),
          ),
        );
        return;
      }
      final confirmed = await showDialog<bool>(
        context: context,
        builder: (dialogContext) => AlertDialog(
          title: Text(strings.t('Download all favorites?', '下载全部收藏？')),
          content: SizedBox(
            width: double.maxFinite,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  strings.t(
                    '${plan.totalComics} comic(s), ${plan.totalChapters} chapter(s).\n'
                        'Already in library: ${plan.existingChapters} chapter(s).\n'
                        'Will download: ${plan.newChapters} chapter(s).',
                    '共 ${plan.totalComics} 部漫画、${plan.totalChapters} 个章节。\n'
                        '库中已有：${plan.existingChapters} 个章节。\n'
                        '将下载：${plan.newChapters} 个章节。',
                  ),
                ),
                const SizedBox(height: 10),
                ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 280),
                  child: ListView(
                    shrinkWrap: true,
                    children: [
                      for (final comic in plan.comics)
                        ListTile(
                          dense: true,
                          contentPadding: EdgeInsets.zero,
                          title: Text(
                            comic.name,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                          subtitle: Text(
                            strings.t(
                              '${comic.existingChapters}/${comic.totalChapters} in library',
                              '库中已有 ${comic.existingChapters}/${comic.totalChapters} 章',
                            ),
                          ),
                          trailing: Text(
                            comic.newChapters == 0
                                ? strings.t('Skip', '跳过')
                                : strings.t(
                                    'Download ${comic.newChapters}',
                                    '下载 ${comic.newChapters} 章',
                                  ),
                            style: TextStyle(
                              color: comic.newChapters == 0
                                  ? Theme.of(context)
                                        .colorScheme
                                        .onSurfaceVariant
                                  : Theme.of(context).colorScheme.primary,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: Text(strings.t('Cancel', '取消')),
            ),
            FilledButton(
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: Text(strings.t('Download', '下载')),
            ),
          ],
        ),
      );
      if (confirmed != true || !mounted) return;
      await DownloadService.ensureNotificationPermission();
      if (!mounted) return;
      final result = await queueFavoritesDownload(token: plan.token);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            strings.t(
              'Queued ${result.queued} chapter(s), skipped ${result.skipped}.',
              '已加入 ${result.queued} 个章节，跳过 ${result.skipped} 个已有章节。',
            ),
          ),
        ),
      );
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text('$error')));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _openComic(SearchComicDto comic) {
    Navigator.of(context)
        .push(
          MaterialPageRoute<void>(
            builder: (_) => ComicDetailPage(
              comicId: comic.id.toInt(),
              initialName: comic.name,
              initialCoverUrl: comic.coverUrl,
            ),
          ),
        )
        .then((_) => _loadFavorites());
  }

  @override
  Widget build(BuildContext context) {
    if (_loading && _user == null) {
      return const Center(child: CircularProgressIndicator());
    }
    return _user == null ? _buildLogin(context) : _buildFavorites(context);
  }

  Widget _buildLogin(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return ListView(
      padding: const EdgeInsets.all(24),
      children: [
        const SizedBox(height: 32),
        Icon(Icons.person_outline, size: 56, color: scheme.primary),
        const SizedBox(height: 16),
        Text(
          strings.t('Sign in', '登录'),
          textAlign: TextAlign.center,
          style: theme.textTheme.headlineSmall,
        ),
        const SizedBox(height: 8),
        Text(
          strings.t(
            'Sign in to view and manage your account favorites.',
            '登录后可以查看和管理账号收藏夹。',
          ),
          textAlign: TextAlign.center,
          style: theme.textTheme.bodyMedium?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
        const SizedBox(height: 24),
        TextField(
          controller: _username,
          autocorrect: false,
          decoration: InputDecoration(
            labelText: strings.t('Username', '用户名'),
            border: const OutlineInputBorder(),
          ),
        ),
        const SizedBox(height: 12),
        TextField(
          controller: _password,
          obscureText: true,
          onSubmitted: (_) => _login(),
          decoration: InputDecoration(
            labelText: strings.t('Password', '密码'),
            border: const OutlineInputBorder(),
          ),
        ),
        if (_error != null) ...[
          const SizedBox(height: 12),
          Text(_error!, style: TextStyle(color: scheme.error)),
        ],
        const SizedBox(height: 20),
        FilledButton.icon(
          onPressed: _busy ? null : _login,
          icon: _busy
              ? const SizedBox(
                  width: 18,
                  height: 18,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const Icon(Icons.login),
          label: Text(strings.t('Sign in', '登录')),
        ),
        const SizedBox(height: 12),
        Text(
          strings.t(
            'The password is not saved; only the session cookie is kept.',
            '不会保存密码，只保留登录会话 Cookie。',
          ),
          textAlign: TextAlign.center,
          style: theme.textTheme.bodySmall?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
      ],
    );
  }

  Widget _buildFavorites(BuildContext context) {
    final strings = AppStrings.of(context);
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final comics = _page?.comics ?? const <SearchComicDto>[];
    final total = _page?.total.toInt() ?? 0;
    final pages = total <= 0 ? 1 : (total + _pageSize - 1) ~/ _pageSize;

    return RefreshIndicator(
      onRefresh: () => _loadFavorites(),
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Row(
            children: [
              CircleAvatar(
                radius: 22,
                backgroundImage: _user!.photoUrl.isEmpty
                    ? null
                    : NetworkImage(_user!.photoUrl),
                child: _user!.photoUrl.isEmpty
                    ? const Icon(Icons.person)
                    : null,
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(_user!.username, style: theme.textTheme.titleMedium),
                    Text(
                      strings.t('Account favorites', '账号收藏'),
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              ColumnPickerButton(
                value: layoutValue(
                  widget.controller.settings.layout,
                  ComicSurface.favorites,
                ),
                onChanged: (value) => setColumns(
                  widget.controller,
                  ComicSurface.favorites,
                  value,
                ),
              ),
              IconButton(
                tooltip: strings.t('Download all', '下载全部'),
                onPressed: _busy ? null : _downloadAll,
                icon: _busy
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : const Icon(Icons.download_for_offline_outlined),
              ),
              IconButton(
                tooltip: strings.t('Sign out', '退出登录'),
                onPressed: _logout,
                icon: const Icon(Icons.logout),
              ),
            ],
          ),
          const SizedBox(height: 14),
          Row(
            children: [
              Expanded(
                child: DropdownButton<int>(
                  value: _folderId,
                  isExpanded: true,
                  items: [
                    DropdownMenuItem(
                      value: 0,
                      child: Text(strings.t('All folders', '全部文件夹')),
                    ),
                    for (final folder
                        in _page?.folders ?? const <FavoriteFolderDto>[])
                      DropdownMenuItem(
                        value: folder.id.toInt(),
                        child: Text(
                          '${folder.name} (${folder.count})',
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                  ],
                  onChanged: (value) {
                    if (value == null) return;
                    setState(() => _folderId = value);
                    _loadFavorites(page: 1);
                  },
                ),
              ),
              const SizedBox(width: 12),
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'mr',
                    label: Text(strings.t('Favorite', '收藏')),
                  ),
                  ButtonSegment(
                    value: 'mp',
                    label: Text(strings.t('Updated', '更新')),
                  ),
                ],
                selected: {_sort},
                onSelectionChanged: (selected) {
                  setState(() => _sort = selected.first);
                  _loadFavorites(page: 1);
                },
              ),
            ],
          ),
          const SizedBox(height: 12),
          if (_error != null)
            Card(
              color: scheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SelectableText(_error!),
                    const SizedBox(height: 8),
                    TextButton.icon(
                      onPressed: _logout,
                      icon: const Icon(Icons.login),
                      label: Text(strings.t('Sign in again', '重新登录')),
                    ),
                  ],
                ),
              ),
            ),
          if (_loading && comics.isEmpty)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 64),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (comics.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 64),
              child: Center(
                child: Text(
                  strings.t('No favorites yet', '还没有收藏'),
                  style: theme.textTheme.titleMedium,
                ),
              ),
            )
          else
            ComicList(
              comics: comics,
              columns: columnsFor(
                widget.controller,
                ComicSurface.favorites,
                context,
              ),
              localComicIds: _localComicIds,
              onTap: _openComic,
              onLongPress: _confirmRemoveFavorite,
            ),
          if (pages > 1)
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                OutlinedButton.icon(
                  onPressed: _pageIndex > 1
                      ? () => _loadFavorites(page: _pageIndex - 1)
                      : null,
                  icon: const Icon(Icons.chevron_left),
                  label: Text(strings.t('Previous', '上一页')),
                ),
                const SizedBox(width: 12),
                Text('$_pageIndex / $pages'),
                const SizedBox(width: 12),
                OutlinedButton.icon(
                  onPressed: _pageIndex < pages
                      ? () => _loadFavorites(page: _pageIndex + 1)
                      : null,
                  icon: const Icon(Icons.chevron_right),
                  label: Text(strings.t('Next', '下一页')),
                ),
              ],
            ),
          const SizedBox(height: 24),
        ],
      ),
    );
  }
}
