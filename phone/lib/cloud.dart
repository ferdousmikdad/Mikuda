// The way to the user's own cloud. Only https, and only to the address that
// came with the link.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'store.dart';

class Said {
  Said(this.status, this.body);
  final int status;
  final Json body;
  bool get ok => status >= 200 && status < 300;
}

typedef Send = Future<Said> Function(String method, Uri url, String key, Object? body);

class Unlinked implements Exception {}

class Refused implements Exception {
  Refused(this.why, [this.status = 0]);
  final String why;
  final int status;
}

Future<Said> internet(String method, Uri url, String key, Object? body) async {
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 10);
  try {
    final ask = await client.openUrl(method, url);
    ask.followRedirects = false;
    if (key.isNotEmpty) {
      ask.headers.set('authorization', 'Bearer $key');
    }
    if (body != null) {
      final bytes = utf8.encode(jsonEncode(body));
      ask.headers.contentType = ContentType.json;
      ask.contentLength = bytes.length;
      ask.add(bytes);
    }
    final answer = await ask.close().timeout(const Duration(seconds: 25));
    final text = await answer.transform(utf8.decoder).join().timeout(const Duration(seconds: 25));
    Object? got;
    try {
      got = jsonDecode(text);
    } catch (_) {}
    return Said(answer.statusCode, got is Json ? got : {});
  } finally {
    client.close(force: true);
  }
}

/// The parts of "mikuda://link?u=…&c=…&k=…". Null when it is something else.
/// `screen` is the key of the live screen: it goes to nobody. A link of an
/// older Mikuda has none.
({String url, String code, String? screen})? readLink(String text) {
  final link = Uri.tryParse(text.trim());
  if (link == null || link.scheme != 'mikuda' || link.host != 'link') {
    return null;
  }
  final url = Uri.tryParse(link.queryParameters['u'] ?? '');
  final code = link.queryParameters['c'] ?? '';
  if (url == null || url.scheme != 'https' || !url.host.contains('.') || url.userInfo.isNotEmpty || !RegExp(r'^[0-9a-f]{32}$').hasMatch(code)) {
    return null;
  }
  final screen = link.queryParameters['k'] ?? '';
  return (url: url.origin, code: code, screen: RegExp(r'^[0-9a-f]{64}$').hasMatch(screen) ? screen : null);
}

class Cloud {
  Cloud(this.store, this.address, this.key, {this.send = internet});
  final Store store;
  final String address;
  final String key;
  final Send send;

  /// How it is there: whether the computer is on, and the limit.
  Json now = {};

  static Future<String> link(String url, String code, String name, {Send send = internet}) async {
    final said = await send('POST', Uri.parse('$url/link/use'), '', {'code': code, 'name': name});
    if (!said.ok || said.body['key'] is! String) {
      throw Refused(said.body['why'] as String? ?? 'Your cloud did not answer well.');
    }
    return said.body['key'] as String;
  }

  Future<Json> _call(String what, [Object? body]) async {
    final said = await send(body == null ? 'GET' : 'POST', Uri.parse('$address/$what'), key, body);
    if (said.status == 401) {
      throw Unlinked();
    }
    if (said.status >= 500) {
      throw const SocketException('not well');
    }
    if (!said.ok) {
      throw Refused(said.body['why'] as String? ?? 'Your cloud said no.', said.status);
    }
    return said.body;
  }

  Future<void>? _running;

  /// Send what waits, then fetch what is new. Two at once are one.
  Future<void> sync() => _running ??= _sync().whenComplete(() => _running = null);

  Future<void> _sync() async {
    while (store.out.isNotEmpty) {
      final first = store.out.first;
      try {
        if (first['job'] != null) {
          final job = (await _call('jobs', first['job']))['job'] as Json;
          store.items['job ${job['id']}'] = job;
        } else {
          await _call('sync', {
            'items': [first['item']]
          });
        }
      } on Refused catch (no) {
        // It will not be taken later either.
        final id = first['job']?['id'];
        if (id != null) {
          store.items['job $id'] = {...?store.items['job $id'], 'state': 'failed', 'why': no.why};
        }
      }
      // It may have been changed again while it was on its way.
      store.out.remove(first);
      await store.save();
    }
    for (;;) {
      final got = await _call('sync?since=${store.rev}');
      final since = store.rev;
      if ((got['top'] as int) < since || (since > 0 && (got['first'] as int) > since)) {
        store.rev = 0;
        store.items.removeWhere((_, one) => one['state'] != 'unsent');
        continue;
      }
      store.came(got);
      if ((got['items'] as List).isNotEmpty) {
        await store.save();
      }
      if (got['more'] != true) {
        break;
      }
    }
    now = await _call('now');
  }

  /// The user's yes or no, for exactly what was shown.
  Future<void> decide(Json wait, bool yes) async {
    final got = await _call('decide', {'id': wait['id'], 'yes': yes, 'mark': wait['mark']});
    store.items['wait ${wait['id']}'] = got['wait'] as Json;
    await store.save();
  }

  Future<void> stop([String? id]) async {
    await _call('stop', {'id': ?id});
    await sync();
  }

  // ---- When this phone works (worker.dart) ----

  /// What this phone can do now. `off`: it stops working.
  Future<void> beat(List<String> can, {bool off = false}) async => now = await _call('beat', {'can': can, if (off) 'off': true});
  Future<Json?> claim(List<String> can) async => (await _call('jobs/claim', {'can': can}))['job'] as Json?;
  Future<void> keepJob(Json job, [Json change = const {}]) => _call('jobs/save', {'id': job['id'], 'lease': job['lease'], ...change});

  /// A job for each day, or with `gone` no longer.
  Future<void> daily(Json one) async {
    final got = await _call('daily', one);
    final id = 'daily ${one['id']}';
    got['daily'] == null ? store.items.remove(id) : store.items[id] = got['daily'] as Json;
    await store.save();
  }

  Future<void> unlink() => _call('devices/drop', {});
}
