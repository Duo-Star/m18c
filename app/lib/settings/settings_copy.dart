import 'package:m18c/src/rust/api.dart';

extension UiSettingsCopy on UiSettingsDto {
  UiSettingsDto copyWith({
    String? themeMode,
    String? colorMode,
    String? seedColor,
    String? language,
  }) => UiSettingsDto(
    themeMode: themeMode ?? this.themeMode,
    colorMode: colorMode ?? this.colorMode,
    seedColor: seedColor ?? this.seedColor,
    language: language ?? this.language,
  );
}

extension NetworkSettingsCopy on NetworkSettingsDto {
  NetworkSettingsDto copyWith({
    String? proxyMode,
    String? proxyUrl,
    String? mirrorMode,
    List<String>? mirrors,
    int? timeoutSecs,
  }) => NetworkSettingsDto(
    proxyMode: proxyMode ?? this.proxyMode,
    proxyUrl: proxyUrl ?? this.proxyUrl,
    mirrorMode: mirrorMode ?? this.mirrorMode,
    mirrors: mirrors ?? this.mirrors,
    timeoutSecs: timeoutSecs ?? this.timeoutSecs,
  );
}

extension DownloadSettingsCopy on DownloadSettingsDto {
  DownloadSettingsDto copyWith({
    String? root,
    int? activeChapters,
    int? pageWorkers,
    bool? autoResume,
    int? retryAttempts,
    int? retryBaseMs,
    int? pageIntervalMs,
  }) => DownloadSettingsDto(
    root: root ?? this.root,
    activeChapters: activeChapters ?? this.activeChapters,
    pageWorkers: pageWorkers ?? this.pageWorkers,
    autoResume: autoResume ?? this.autoResume,
    retryAttempts: retryAttempts ?? this.retryAttempts,
    retryBaseMs: retryBaseMs ?? this.retryBaseMs,
    pageIntervalMs: pageIntervalMs ?? this.pageIntervalMs,
  );
}

extension ExportSettingsCopy on ExportSettingsDto {
  ExportSettingsDto copyWith({String? skipMode}) =>
      ExportSettingsDto(skipMode: skipMode ?? this.skipMode);
}

extension CacheSettingsCopy on CacheSettingsDto {
  CacheSettingsDto copyWith({int? pageCacheMaxMb}) => CacheSettingsDto(
    pageCacheMaxMb: pageCacheMaxMb ?? this.pageCacheMaxMb,
  );
}

extension SettingsCopy on SettingsDto {
  SettingsDto copyWith({
    UiSettingsDto? ui,
    NetworkSettingsDto? network,
    DownloadSettingsDto? download,
    CacheSettingsDto? cache,
    ExportSettingsDto? exportSettings,
  }) => SettingsDto(
    ui: ui ?? this.ui,
    network: network ?? this.network,
    download: download ?? this.download,
    cache: cache ?? this.cache,
    export_: exportSettings ?? export_,
  );
}
