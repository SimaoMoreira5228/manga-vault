import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'browser_verification.dart';
import 'remote_error.dart';
import 'remote_mapper.dart';
import 'vault_service.dart';

class PluginMirror {
  const PluginMirror({required this.repoUrls, required this.installed});

  final List<String> repoUrls;
  final List<({String id, String repoId})> installed;
}

const _syncTimeout = Duration(minutes: 2);

class RemoteService implements VaultService {
  RemoteService({required this.baseUrl, required this.token});

  final String baseUrl;
  String token;

  @override
  String imageUrl(String url, {String? referer}) {
    final query = {'url': url};
    if (referer != null && referer.isNotEmpty) query['referer'] = referer;
    return '$baseUrl/api/proxy?${Uri(queryParameters: query).query}';
  }

  @override
  Map<String, String> get imageHeaders => _auth;

  Map<String, String> get _auth => {'Authorization': 'Bearer $token'};

  static Future<RemoteService> login({
    required String baseUrl,
    required String username,
    required String password,
  }) async {
    final response = await _requestJson(
      method: 'POST',
      url: '$baseUrl/api/auth/login',
      body: jsonEncode({
        'username': username,
        'password': password,
        'device_label': 'Flutter',
      }),
    );
    return RemoteService(baseUrl: baseUrl, token: response['token'] as String);
  }

  static Future<String> registrationMode(String baseUrl) async {
    final response = await _requestJson(
      method: 'GET',
      url: '$baseUrl/api/registration',
    );
    return response['mode'] as String;
  }

  static Future<RemoteService> register({
    required String baseUrl,
    required String username,
    required String password,
    String inviteCode = '',
  }) async {
    final response = await _requestJson(
      method: 'POST',
      url: '$baseUrl/api/auth/register',
      body: jsonEncode({
        'username': username,
        'password': password,
        'device_label': 'Flutter',
        if (inviteCode.trim().isNotEmpty) 'invite_code': inviteCode.trim(),
      }),
    );
    return RemoteService(baseUrl: baseUrl, token: response['token'] as String);
  }

  Future<void> logout() => _send('POST', '/api/auth/logout');

  Future<VaultPage<SessionInfo>> sessions({
    int offset = 0,
    int limit = pageSize,
  }) => _page(
    '/api/me/sessions',
    offset,
    limit,
    'items',
    (raw) => SessionInfo(
      token: raw['token'] as String,
      deviceLabel: raw['device_label'] as String?,
      lastSeenAt: DateTime.parse(raw['last_seen_at'] as String),
    ),
  );

  Future<void> revokeSession(String token) =>
      _send('DELETE', '/api/me/sessions/$token');

  Future<int> logoutEverywhere() async =>
      (await _send('DELETE', '/api/me/sessions'))['revoked_sessions'] as int;

  Future<int> changePassword({
    required String currentPassword,
    required String newPassword,
  }) async =>
      (await _send(
            'POST',
            '/api/me/password',
            body: jsonEncode({
              'current_password': currentPassword,
              'new_password': newPassword,
            }),
          ))['revoked_sessions']
          as int;

  Future<dynamic> _send(
    String method,
    String path, {
    String? body,
    List<int>? bytes,
    Duration? timeout,
    bool raw = false,
  }) => _requestJson(
    method: method,
    url: '$baseUrl$path',
    body: body,
    bytes: bytes,
    headers: _auth,
    timeout: timeout,
    raw: raw,
  );

  Future<List<T>> _list<T>(String path, T Function(dynamic) from) async {
    final raw = await _send('GET', path);
    return [for (final item in raw as List) from(item)];
  }

  Future<VaultPage<T>> _page<T>(
    String path,
    int offset,
    int limit,
    String key,
    T Function(dynamic) from, [
    String extra = '',
  ]) async {
    final url = '$path?offset=$offset&limit=$limit$extra';
    final payload = await _send('GET', url);
    return VaultPage(
      items: [for (final item in payload[key] as List) from(item)],
      total: payload['total'] as int,
      offset: payload['offset'] as int,
      limit: payload['limit'] as int,
    );
  }

  static Future<dynamic> _requestJson({
    required String method,
    required String url,
    String? body,
    List<int>? bytes,
    Map<String, String> headers = const {},
    Duration? timeout,
    bool raw = false,
  }) async {
    final client = HttpClient();
    try {
      final request = await client.openUrl(method, Uri.parse(url));
      request.headers.set(HttpHeaders.contentTypeHeader, 'application/json');
      headers.forEach(request.headers.set);
      if (bytes != null) {
        request.headers.set(
          HttpHeaders.contentTypeHeader,
          'application/octet-stream',
        );
        request.add(bytes);
      } else if (body != null) {
        request.write(body);
      }
      final response = await request.close().timeout(
        timeout ?? const Duration(seconds: 30),
      );
      final text = await utf8.decodeStream(response);
      if (response.statusCode >= 400)
        throw decodeRemoteApiException(
          statusCode: response.statusCode,
          body: text,
          fallbackMessage:
              '$method $url failed (${response.statusCode}): $text',
          retryAfterHeader: response.headers.value('retry-after'),
        );
      if (raw) return text;
      if (text.isEmpty) return null;
      try {
        return jsonDecode(text);
      } on FormatException {
        throw RemoteApiException(response.statusCode, notAServerMessage);
      }
    } on TimeoutException {
      throw HttpException('$method $url timed out');
    } finally {
      client.close();
    }
  }

  @override
  Future<List<SourceSummary>> listSources() => _list(
    '/api/sources',
    (raw) => SourceSummary(
      id: raw['id'],
      name: raw['name'],
      version: raw['version'],
      kind: raw['kind'],
    ),
  );

  @override
  Future<List<WorkSummary>> searchSource({
    required String sourceId,
    required String query,
    required int page,
  }) => _list(
    '/api/sources/$sourceId/search?q=${Uri.encodeQueryComponent(query)}&page=$page',
    (raw) => WorkSummaryMapper.from(sourceId, raw),
  );

  @override
  Future<List<WorkSummary>> latestSource({
    required String sourceId,
    required int page,
  }) => _list(
    '/api/sources/$sourceId/latest?page=$page',
    (raw) => WorkSummaryMapper.from(sourceId, raw),
  );

  @override
  Future<List<WorkSummary>> trendingSource({
    required String sourceId,
    required int page,
  }) => _list(
    '/api/sources/$sourceId/trending?page=$page',
    (raw) => WorkSummaryMapper.from(sourceId, raw),
  );

  @override
  Future<WorkDetails> importWork({
    required String sourceId,
    required String remoteUrl,
  }) => runVerified(() async {
    final work = await _send(
      'POST',
      '/api/works',
      body: jsonEncode({'source_id': sourceId, 'remote_url': remoteUrl}),
      timeout: const Duration(seconds: 180),
    );
    return WorkDetailsMapper.fromWork(work);
  });

  @override
  Future<WorkDetails> getWork({required String workId}) async =>
      WorkDetailsMapper.fromPayload(await _send('GET', '/api/works/$workId'));

  @override
  Future<ChapterBody> chapterContent({required String chapterId}) async {
    final cached = cachedChapterContent(chapterId);
    if (cached != null) return cached;
    final content = await runVerified(
      () => _send('GET', '/api/chapters/$chapterId'),
    );
    final ChapterBody body;
    if (content case {'Html': final html}) {
      body = ChapterBody_Html(html as String);
    } else if (content case {'Images': final pages}) {
      body = ChapterBody_Images([
        for (final page in pages as List) page as String,
      ]);
    } else {
      throw const FormatException('unknown chapter content shape');
    }
    stashChapterContent(chapterId, body);
    return body;
  }

  @override
  Future<void> addToLibrary({required String workId}) =>
      _send('PUT', '/api/library', body: jsonEncode({'work_id': workId}));

  @override
  Future<void> removeFromLibrary({required String workId}) =>
      _send('DELETE', '/api/library/$workId');

  @override
  Future<LibraryCursorPage<LibraryItem>> listLibrary({
    String? after,
    int limit = pageSize,
    LibraryFilter filter = const LibraryFilter(),
  }) async {
    final query = StringBuffer('limit=$limit');
    if (after != null && after.isNotEmpty) {
      query.write('&after=${Uri.encodeQueryComponent(after)}');
    }
    query.write(libraryQuerySuffix(filter));
    final payload = await _send('GET', '/api/library?$query');
    return LibraryCursorPage(
      items: [
        for (final raw in payload['entries'] as List)
          LibraryItem(
            entryId: raw[0]['id'] as String,
            work: WorkDetailsMapper.fromWork(raw[1], inLibrary: true),
          ),
      ],
      total: payload['total'] as int,
      limit: payload['limit'] as int,
      nextCursor: payload['next_cursor'] as String?,
    );
  }

  @override
  Future<Map<String, ChapterProgressStats>> libraryOverview() async {
    final payload = await _send('GET', '/api/me/library-overview');
    return {
      for (final row
          in (payload['overview'] as List).cast<Map<String, dynamic>>())
        row['work_id'] as String: ChapterProgressStats(
          read: row['chapters_read'] as int,
          total: row['chapters_total'] as int,
        ),
    };
  }

  @override
  Future<VaultPage<HistoryEntry>> history({
    int offset = 0,
    int limit = pageSize,
  }) => _page(
    '/api/me/history',
    offset,
    limit,
    'history',
    (row) => HistoryEntry(
      readAt: DateTime.parse(row['read_at'] as String),
      chapterId: row['chapter_id'] as String,
      chapterTitle: row['chapter_title'] as String,
      workId: row['work_id'] as String,
      workTitle: row['work_title'] as String,
    ),
  );

  @override
  Future<UpdatesFeed> updates({int offset = 0, int limit = pageSize}) async {
    final payload = await _send(
      'GET',
      '/api/me/updates?offset=$offset&limit=$limit',
    );
    return UpdatesFeed(
      items: [
        for (final row in payload['items'] as List)
          UpdateEntry(
            chapterId: row['chapter']['id'] as String,
            chapterTitle: row['chapter']['title'] as String,
            foundAt: row['chapter']['created_at'] as String,
            workId: row['work']['id'] as String,
            workTitle: row['work']['title'] as String,
            coverUrl: row['work']['cover_url'] as String?,
            remoteUrl: row['work']['remote_url'] as String,
            read: row['read'] as bool,
          ),
      ],
      hasMore: payload['has_more'] as bool,
    );
  }

  @override
  Future<ReadingStatsSummary> readingStats() async {
    final payload = await _send('GET', '/api/me/stats');
    return ReadingStatsSummary(
      totalRead: payload['total_read'] as int,
      streak: payload['streak'] as int,
      worksStarted: payload['works_started'] as int,
      daily: {
        for (final row in (payload['daily_counts'] as List).cast<List>())
          row[0] as String: row[1] as int,
      },
    );
  }

  @override
  Future<int> refreshAllLibrary() async {
    final payload = await _send(
      'POST',
      '/api/me/library/refresh-all',
      body: 'null',
    );
    return payload['queued'] as int? ?? 0;
  }

  @override
  Future<List<CategoryInfo>> listCategories() async {
    final payload = await _send('GET', '/api/library');
    return [
      for (final row
          in (payload['categories'] as List).cast<Map<String, dynamic>>())
        CategoryInfo(id: row['id'] as String, name: row['name'] as String),
    ];
  }

  @override
  Future<void> createCategory({required String name}) =>
      _send('POST', '/api/categories', body: jsonEncode({'name': name}));

  @override
  Future<void> deleteCategory({required String categoryId}) =>
      _send('DELETE', '/api/categories/$categoryId');

  @override
  Future<void> setEntryCategory({
    required String entryId,
    String? categoryId,
  }) => _send(
    'PUT',
    '/api/library-entries/$entryId/category',
    body: jsonEncode({'category_id': categoryId}),
  );

  @override
  Future<List<MigrationCandidateInfo>> migrationCandidates({
    required String workId,
    required String toSource,
  }) async {
    final payload = await _send(
      'POST',
      '/api/me/migration/candidates',
      body: jsonEncode({'work_id': workId, 'to_source': toSource}),
    );
    return [
      for (final row
          in (payload['candidates'] as List).cast<Map<String, dynamic>>())
        MigrationCandidateInfo(
          title: row['title'] as String,
          remoteUrl: row['remote_url'] as String,
        ),
    ];
  }

  @override
  Future<TachiyomiImportSummary> importTachiyomiBackup({
    required List<int> bytes,
    required String sourceId,
  }) async {
    final raw = await _send(
      'POST',
      '/api/me/import/tachiyomi?source_id=${Uri.encodeQueryComponent(sourceId)}',
      bytes: bytes,
      timeout: const Duration(minutes: 30),
    );

    return TachiyomiImportSummary(
      total: raw['total'] as int,
      imported: raw['imported'] as int,
      chaptersMarkedRead: raw['chapters_marked_read'] as int,
      skipped: [
        for (final item in raw['skipped'] as List)
          SkippedImport(
            title: item['title'] as String,
            reason: item['reason'] as String,
          ),
      ],
    );
  }

  @override
  Future<String> exportBackup() async =>
      jsonEncode(await _send('GET', '/api/me/backup'));

  @override
  Future<void> importBackup(String json) async {
    await _send('POST', '/api/me/backup/import', body: json);
  }

  @override
  Future<List<MigrationPairResult>> migrationApply({
    required String toSource,
    required List<(String, String)> pairs,
  }) async {
    final payload = await _send(
      'POST',
      '/api/me/migration/apply',
      body: jsonEncode({
        'to_source': toSource,
        'pairs': [
          for (final (workId, url) in pairs) {'work_id': workId, 'url': url},
        ],
      }),
    );
    return [
      for (final row
          in (payload['results'] as List).cast<Map<String, dynamic>>())
        MigrationPairResult(
          fromWorkId: row['from'] as String,
          toWorkId: row['to'] as String?,
        ),
    ];
  }

  @override
  Future<void> markRead({required String chapterId}) =>
      _send('PUT', '/api/chapters/$chapterId/read');

  @override
  Future<void> markUnread({required String chapterId}) =>
      _send('DELETE', '/api/chapters/$chapterId/read');

  @override
  Future<int> markChapters({
    required String workId,
    required List<String> chapterIds,
    required bool read,
  }) async {
    final payload = await _send(
      'POST',
      '/api/works/$workId/chapters/read',
      body: jsonEncode({'chapter_ids': chapterIds, 'read': read}),
    );
    return payload['chapters_read'] as int? ?? 0;
  }

  @override
  Future<List<String>> readChapters({required String workId}) async {
    final payload = await _send('GET', '/api/works/$workId/progress');
    return [for (final id in payload['read_chapter_ids'] as List) id as String];
  }

  @override
  Future<void> savePosition({required String chapterId, required int page}) =>
      _send(
        'PUT',
        '/api/chapters/$chapterId/position',
        body: jsonEncode({'page': page}),
      );

  @override
  Future<List<ReadingPosition>> positionsForWork({
    required String workId,
  }) async {
    final payload = await _send('GET', '/api/works/$workId/positions');
    return [
      for (final row
          in (payload['positions'] as List).cast<Map<String, dynamic>>())
        ReadingPosition(
          chapterId: row['chapter_id'] as String,
          page: row['page'] as int,
        ),
    ];
  }

  @override
  Future<bool> clearPosition({required String chapterId}) async {
    final payload = await _send('DELETE', '/api/chapters/$chapterId/position');
    return payload['cleared'] as bool;
  }

  @override
  Future<String> translationMode() async {
    final caps = await _send('GET', '/api/me/capabilities');
    return caps['translation']['mode'] as String;
  }

  @override
  Future<void> setTranslationProvider({
    String? providerBaseUrl,
    String? apiKey,
    String? model,
  }) async {
    final payload = {
      'api_key': ?apiKey,
      'base_url': ?providerBaseUrl,
      'model': ?model,
    };
    await _send(
      'PUT',
      '/api/me/translation-settings',
      body: jsonEncode(payload),
    );
  }

  @override
  Future<void> clearTranslationProvider() =>
      _send('DELETE', '/api/me/translation-settings');

  @override
  Future<Map<String, dynamic>> translateChapter({
    required String chapterId,
    required String to,
    String? from,
  }) async => await _send(
    'POST',
    '/api/chapters/$chapterId/translate',
    body: jsonEncode({'to': to, if (from != null) 'from': from}),
  ) as Map<String, dynamic>;

  @override
  Future<List<Map<String, dynamic>>> glossaryForLanguage({
    required String language,
  }) async {
    final payload = await _send('GET', '/api/glossary?lang=$language');
    return [for (final entry in payload as List) entry as Map<String, dynamic>];
  }

  @override
  Future<void> createGlossaryEntry({
    required String term,
    required String language,
    required String meaning,
    String? romanization,
  }) => _send(
    'POST',
    '/api/glossary',
    body: jsonEncode({
      'term': term,
      'language': language,
      'meaning': meaning,
      if (romanization != null) 'romanization': romanization,
    }),
  );

  @override
  Future<void> addGlossaryMeaning({
    required String entryId,
    required String meaning,
  }) => _send(
    'POST',
    '/api/glossary/$entryId/meanings',
    body: jsonEncode({'meaning': meaning}),
  );

  @override
  Future<bool> toggleGlossaryVote({required String meaningId}) async {
    final response = await _send(
      'PUT',
      '/api/glossary/meanings/$meaningId/vote',
      body: 'null',
    );
    return response['voted'] as bool;
  }

  @override
  Future<String> exportSyncState() async =>
      await _send('GET', '/api/sync/state', raw: true, timeout: _syncTimeout)
          as String;

  @override
  Future<void> applySyncState(String stateJson) =>
      _send('POST', '/api/sync/apply', body: stateJson, timeout: _syncTimeout);

  @override
  bool get supportsBrowserVerification =>
      Platform.isAndroid ||
      Platform.isIOS ||
      Platform.isMacOS ||
      Platform.isWindows;

  @override
  Future<void> storeSiteSession({
    required String host,
    required String cookies,
    required String userAgent,
  }) => _send(
    'POST',
    '/api/site-sessions',
    body: jsonEncode({
      'url': 'https://$host/',
      'cookies': cookies,
      'user_agent': userAgent,
    }),
  );

  @override
  bool get supportsDownloads => false;

  @override
  bool get supportsTrackers => true;

  @override
  Future<List<Map<String, dynamic>>> trackersRegistry() async {
    final payload = await _send('GET', '/api/trackers');
    return [
      for (final entry in payload['trackers'] as List)
        entry as Map<String, dynamic>,
    ];
  }

  @override
  Future<List<Map<String, dynamic>>> myTrackerAccounts() async {
    final payload = await _send('GET', '/api/me/trackers');
    return [
      for (final entry in payload['accounts'] as List)
        entry as Map<String, dynamic>,
    ];
  }

  @override
  Future<void> linkTracker({
    required String trackerId,
    String? token,
    String? username,
    String? password,
  }) => _send(
    'PUT',
    '/api/me/trackers/$trackerId',
    body: jsonEncode({
      if (token != null) 'token': token,
      if (username != null) 'username': username,
      if (password != null) 'password': password,
    }),
  );

  @override
  Future<String> startTrackerOauth({
    required String trackerId,
    required String redirectUri,
  }) async {
    final payload = await _send(
      'POST',
      '/api/me/trackers/$trackerId/oauth/start',
      body: jsonEncode({'redirect_uri': redirectUri}),
    );
    return payload['authorize_url'] as String;
  }

  @override
  Future<void> unlinkTracker({required String trackerId}) =>
      _send('DELETE', '/api/me/trackers/$trackerId');

  @override
  Future<List<Map<String, dynamic>>> workTracks({
    required String workId,
  }) async {
    final links = await _send('GET', '/api/works/$workId/track');
    return [for (final link in links as List) link as Map<String, dynamic>];
  }

  @override
  Future<Map<String, dynamic>> bindWorkTrack({
    required String workId,
    required String trackerId,
    required String remoteId,
  }) async => await _send(
    'POST',
    '/api/works/$workId/track',
    body: jsonEncode({'tracker_id': trackerId, 'remote_id': remoteId}),
  ) as Map<String, dynamic>;

  @override
  Future<void> deleteWorkTrack({
    required String workId,
    required String linkId,
  }) => _send('DELETE', '/api/works/$workId/track/$linkId');

  @override
  Future<Map<String, dynamic>> refreshWorkTrackLink({
    required String workId,
    required String linkId,
  }) async =>
      await _send('PUT', '/api/works/$workId/track/$linkId', body: 'null')
          as Map<String, dynamic>;

  @override
  Future<List<ContinueItem>> continueReading() async {
    final payload = await _send('GET', '/api/me/continue-reading');
    return [
      for (final item in payload as List)
        ContinueItem(
          workId: item['work']['id'] as String,
          title: item['work']['title'] as String,
          coverUrl: item['work']['cover_url'] as String?,
          remoteUrl: item['work']['remote_url'] as String? ?? '',
          chapterId: item['page'] != null
              ? item['last_read']['id'] as String
              : (item['next_chapter'] ?? item['last_read'])['id'] as String,
          page: item['page'] as int?,
        ),
    ];
  }

  @override
  Future<void> refreshWork({required String workId}) =>
      _send('POST', '/api/works/$workId/refresh');

  @override
  Future<void> downloadChapter({required String chapterId}) async =>
      throw UnsupportedError('downloads are device-local');

  @override
  Future<void> removeDownload({required String chapterId}) async =>
      throw UnsupportedError('downloads are device-local');

  @override
  Future<List<String>> downloadedChapters({required String workId}) async =>
      const [];

  @override
  Future<List<PluginRepo>> pluginRepos() => _list(
    '/api/plugin-repos',
    (raw) => PluginRepo(id: raw['id'], name: raw['name'], url: raw['url']),
  );

  @override
  Future<PluginRepo> addPluginRepo({required String url}) async {
    final repo = await _send(
      'POST',
      '/api/plugin-repos',
      body: jsonEncode({'url': url}),
    );
    return PluginRepo(id: repo['id'], name: repo['name'], url: repo['url']);
  }

  Future<PluginMirror> pluginMirror() async {
    final raw = await _send('GET', '/api/me/plugins');
    return PluginMirror(
      repoUrls: [
        for (final repo in raw['repos'] as List) repo['url'] as String,
      ],
      installed: [
        for (final plugin in raw['installed'] as List)
          (id: plugin['id'] as String, repoId: plugin['repo_id'] as String),
      ],
    );
  }

  @override
  Future<void> removePluginRepo({required String repoId}) =>
      _send('DELETE', '/api/plugin-repos/$repoId');

  @override
  Future<List<CatalogItem>> pluginCatalog() => _list(
    '/api/plugins/catalog',
    (raw) => CatalogItem(
      id: raw['id'],
      backend: raw['backend'],
      repoId: raw['repo_id'],
      repoName: raw['repo_name'],
      availableVersion: raw['available_version'],
      installedVersion: raw['installed_version'],
      updateAvailable: raw['update_available'] as bool,
    ),
  );

  @override
  Future<void> installPlugin({required String pluginId, String? repoId}) =>
      _send(
        'PUT',
        '/api/plugins/$pluginId/install',
        body: repoId == null ? 'null' : jsonEncode({'repo_id': repoId}),
      );

  @override
  Future<bool> uninstallPlugin({required String pluginId}) async {
    await _send('DELETE', '/api/plugins/$pluginId');
    return true;
  }
}
