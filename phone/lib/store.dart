// What the phone knows, and what still has to go to the cloud. All of it is
// in one file of the app, so it can be read with no internet.
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'when.dart';

typedef Json = Map<String, dynamic>;

String newId() {
  final any = Random.secure();
  return 'ph-${List.generate(12, (_) => any.nextInt(16).toRadixString(16)).join()}';
}

/// A password, a key or a card number: never sent and never kept.
bool secret(String text) =>
    RegExp(bn(r'(password|passcode|pin code|otp|cvv|api key|পাসওয়ার্ড)\s*(is|:|=|হলো|হল)\s*\S'), caseSensitive: false).hasMatch(bn(text)) ||
    RegExp(r'\b(?:\d[ -]?){13,19}\b').hasMatch(text) ||
    RegExp(r'\b(sk|ghp|xox[bp])[-_][A-Za-z0-9_-]{16,}').hasMatch(text);

class Store {
  Store(this.file);
  final File? file;
  int rev = 0;
  final Map<String, Json> items = {};

  /// What was done here and is not there yet, oldest first.
  final List<Json> out = [];

  /// Answered on the phone itself, never sent.
  final List<Json> here = [];
  Json settings = {};

  static Future<Store> open(File? file) async {
    final store = Store(file);
    if (file == null || !await file.exists()) {
      return store;
    }
    try {
      final kept = jsonDecode(await file.readAsString()) as Json;
      store.rev = kept['rev'] as int;
      (kept['items'] as Json).forEach((key, value) => store.items[key] = value as Json);
      store.out.addAll((kept['out'] as List).cast<Json>());
      store.here.addAll((kept['here'] as List).cast<Json>());
      store.settings = kept['settings'] as Json;
    } catch (_) {
      // Broken: kept beside, and begun anew.
      await file.rename('${file.path}.broken');
      return Store(file);
    }
    return store;
  }

  Future<void> _last = Future.value();
  Future<void> save() {
    final file = this.file;
    if (file == null) {
      return Future.value();
    }
    final text = jsonEncode({'rev': rev, 'items': items, 'out': out, 'here': here.length > 200 ? here.sublist(here.length - 200) : here, 'settings': settings});
    // One after the other, and never half a file.
    return _last = _last.then((_) async {
      final fresh = File('${file.path}.new');
      await fresh.writeAsString(text, flush: true);
      await fresh.rename(file.path);
    }).catchError((_) {});
  }

  List<Json> all(String kind) => [
        for (final one in items.entries)
          if (one.key.startsWith('$kind ')) one.value
      ];

  // ---- Tasks ----

  List<Json> openTasks() {
    final open = all('task').where((one) => one['done'] == null).toList();
    int place(Json one) => ((one['day'] as int?) ?? 9999999) * 1440 + ((one['at'] as int?) ?? 1439);
    return open..sort((a, b) => place(a).compareTo(place(b)));
  }

  Json addTask(Wish wish) {
    final day = wish.day;
    final at = day == null ? null : dateOf(day);
    final task = <String, dynamic>{'id': newId(), 'what': wish.what, 'day': day, 'date': at == null ? null : '${at.year}-${two(at.month)}-${two(at.day)}', 'at': wish.minute, 'done': null};
    _changed('task', task['id'] as String, task);
    return task;
  }

  void tick(Json task, bool done, DateTime now) => _changed('task', task['id'] as String, {...task, 'done': done ? dayOf(now) : null});
  void dropTask(Json task) => _changed('task', task['id'] as String, null);

  void _changed(String kind, String id, Json? data) {
    final key = '$kind $id';
    data == null ? items.remove(key) : items[key] = data;
    // Only the newest of one thing needs to go.
    out.removeWhere((one) => one['item'] != null && one['item']['kind'] == kind && one['item']['id'] == id);
    out.add({
      'item': {'kind': kind, 'id': id, if (data == null) 'gone': true else 'data': data}
    });
  }

  // ---- Jobs ----

  /// Shown at once, and sent when there is internet. The id is made here, so
  /// a job that is sent twice is begun once.
  Json ask(String kind, String what, {String helper = '', String ai = '', String to = '', required DateTime now}) {
    final job = <String, dynamic>{'id': newId(), 'kind': kind, 'what': what, 'helper': helper, 'ai': ai, 'for': to, 'state': 'unsent', 'result': '', 'why': '', 'at': now.millisecondsSinceEpoch, 'mine': true};
    items['job ${job['id']}'] = job;
    out.add({
      'job': {'id': job['id'], 'kind': kind, 'what': what, 'helper': helper, 'ai': ai, if (to.isNotEmpty) 'for': to}
    });
    return job;
  }

  void came(Json got) {
    for (final one in (got['items'] as List).cast<Json>()) {
      final key = '${one['kind']} ${one['id']}';
      // A change made here that is not there yet stays.
      if (out.any((mine) => mine['item'] != null && '${mine['item']['kind']} ${mine['item']['id']}' == key)) {
        continue;
      }
      if (one['gone'] == true) {
        items.remove(key);
      } else {
        items[key] = {...(one['data'] as Json), 'kind_': one['kind']};
      }
    }
    rev = got['rev'] as int;
  }

  /// The chat: what was asked and answered, here and on the computer.
  List<Json> chat() {
    final lines = <Json>[];
    for (final job in all('job')) {
      // A helper has a chat of its own.
      if ((job['helper'] ?? '') != '') {
        continue;
      }
      final at = job['at'] as int;
      lines.add({'who': 'you', 'text': job['what'], 'at': at});
      lines.add({'who': 'mikuda', 'job': job, 'at': at + 1});
    }
    for (final one in all('chat')) {
      lines.add({'who': one['who'], 'text': one['text'], 'by': one['by'], 'at': (one['at'] as int) * 1000, 'pc': true});
    }
    lines.addAll(here.where((one) => one['with'] == null));
    return _short(lines);
  }

  /// The chat with a helper or a computer.
  List<Json> chatWith(String id) {
    final lines = <Json>[];
    for (final job in all('job')) {
      if (job['helper'] == id || job['for'] == id) {
        final at = job['at'] as int;
        lines.add({'who': 'you', 'text': job['what'], 'at': at});
        lines.add({'who': 'mikuda', 'job': job, 'at': at + 1});
      }
    }
    lines.addAll(here.where((one) => one['with'] == id));
    return _short(lines);
  }

  List<Json> _short(List<Json> lines) {
    lines.sort((a, b) => (a['at'] as int).compareTo(b['at'] as int));
    return lines.length > 300 ? lines.sublist(lines.length - 300) : lines;
  }

  // ---- What is new ----

  String _newest(String id) {
    final last = (id.isEmpty ? chat() : chatWith(id)).lastOrNull;
    final state = (last?['job'] as Json?)?['state'] ?? 'done';
    return last == null || last['who'] == 'you' || !['done', 'failed'].contains(state) ? '' : '${last['at']}';
  }

  /// Something was said in this chat that the user did not open yet.
  bool isNew(String id) {
    final newest = _newest(id);
    return newest.isNotEmpty && (settings['seen'] as Map?)?[id] != newest;
  }

  void seen(String id) {
    final newest = _newest(id);
    if (newest.isNotEmpty) {
      settings['seen'] = {...?settings['seen'] as Map?, id: newest};
      save();
    }
  }

  /// All that should ring: tasks with a time, and the computer's reminders.
  List<({DateTime at, String what})> alarms(DateTime now) {
    final all = <({DateTime at, String what})>[];
    for (final one in openTasks()) {
      if (one['day'] != null && one['at'] != null) {
        final at = dateOf(one['day'] as int);
        final minute = one['at'] as int;
        all.add((at: DateTime(at.year, at.month, at.day, minute ~/ 60, minute % 60), what: one['what'] as String));
      }
    }
    for (final one in this.all('note')) {
      if (one['due'] is int) {
        all.add((at: DateTime.fromMillisecondsSinceEpoch((one['due'] as int) * 1000), what: one['what'] as String));
      }
    }
    all.removeWhere((one) => !one.at.isAfter(now));
    all.sort((a, b) => a.at.compareTo(b.at));
    return all.take(50).toList();
  }

  /// This phone is unlinked: nothing of it stays here.
  Future<void> forget() async {
    rev = 0;
    items.clear();
    out.clear();
    here.clear();
    await save();
  }
}
