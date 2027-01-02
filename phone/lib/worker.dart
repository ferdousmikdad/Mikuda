// This phone works while the user's computers are off (safety.md 12zl). It
// runs beside the app, in Android's own service with a notice that is always
// shown. It has words and public pages only: nothing here can send, pay,
// delete, or open an app.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

import 'brain.dart';
import 'cloud.dart';
import 'research.dart';
import 'store.dart';
import 'when.dart';
import 'words.dart';

const kinds = ['research', 'write', 'plan', 'marketing', 'ask'];
const usualLimit = 50;

/// Below this it pauses, unless it is charging, and goes on above the second.
const _low = 20, _fine = 25;
const _every = Duration(seconds: 60), _holds = Duration(seconds: 40);

/// What the worker needs of the phone.
abstract class Body {
  Future<({int level, bool charging})> battery();

  /// How the user set it up: `ai`, `limit`, `charging` (only then). The key
  /// comes apart. Read anew each time.
  Future<Json> settings();
  Future<String?> key();

  /// The line of the notice. `rests`: the phone may sleep meanwhile.
  Future<void> say(String status, {int asks = 0, bool rests = false});

  /// A message that a job is done. None while the app is open.
  Future<void> tell(String title, String text);
}

const _charge = 'Waits until the phone is charging.';

class Worker {
  Worker(this.cloud, this.body, {this.think = askAi, this.web = const Web(), DateTime Function()? clock}) : clock = clock ?? DateTime.now;
  final Cloud cloud;
  final Body body;
  final Think think;
  final Web web;
  final DateTime Function() clock;

  /// Waited before something is tried again. The tests make it short.
  Duration hole = const Duration(seconds: 3);
  Store get store => cloud.store;

  bool off = false;
  bool _paused = false;
  Json? _job;

  /// The AI refused the key: nothing more is tried with this one.
  String _badKey = '';
  String _badWhy = '';
  Json _settings = {};
  String _key = '';

  Ai get _ai => brains.where((one) => one.id == _settings['ai']).firstOrNull ?? brains.first;
  int get limit => _settings['limit'] as int? ?? usualLimit;

  int get asksToday {
    final used = store.settings['asks'] as Map?;
    return used?['day'] == dayOf(clock()) ? used!['count'] as int : 0;
  }

  /// Why it does nothing now, or null.
  Future<String?> _rests() async {
    _settings = await body.settings();
    _key = await body.key() ?? '';
    final battery = await body.battery();
    if (battery.charging || battery.level >= _fine) {
      _paused = false;
    } else if (battery.level < _low) {
      _paused = true;
    }
    if (_settings['charging'] == true && !battery.charging) {
      return _charge;
    }
    if (_paused) {
      return 'Paused: the battery is low.';
    }
    if (_key.isEmpty) {
      return 'No AI key is on this phone yet.';
    }
    if (_key == _badKey) {
      return _badWhy;
    }
    return asksToday >= limit ? 'The limit of AI answers for today is reached.' : null;
  }

  /// One round. True when there may be more to do at once.
  Future<bool> round() async {
    final rests = await _rests();
    await cloud.sync();
    await _tellDone();
    if (off) {
      return false;
    }
    final can = rests == null ? kinds : const <String>[];
    await cloud.beat(can, off: rests != null);
    if (rests != null) {
      await body.say(rests, asks: asksToday, rests: _paused || rests == _charge);
      return false;
    }
    final job = await cloud.claim(can);
    if (job == null) {
      await body.say(cloud.now['pc'] == true ? 'Ready. Your computer works first.' : 'Ready for work.', asks: asksToday);
      return false;
    }
    await body.say('Working…', asks: asksToday);
    await _work(job);
    await cloud.sync();
    await _tellDone();
    return true;
  }

  /// All steps of one job. Each is kept in the cloud, so another device can go
  /// on. Stopped, or given to another: nothing is changed any more.
  Future<void> _work(Json job) async {
    _job = job;
    var lost = false;
    final holds = Timer.periodic(_holds, (_) => unawaited(cloud.keepJob(job).catchError((Object no) {
          lost |= no is Refused;
        })));
    Future<String> ask(String words) async {
      if (lost) {
        throw _Lost();
      }
      if (asksToday >= limit) {
        throw _Rest();
      }
      // Counted before it is asked.
      store.settings['asks'] = {'day': dayOf(clock()), 'count': asksToday + 1};
      await store.save();
      return think(_ai, _key, words);
    }

    Future<void> save(Json change) async {
      try {
        // A short hole in the internet does not lose what is done.
        for (var tries = 0;; tries++) {
          try {
            await cloud.keepJob(job, change);
            break;
          } catch (no) {
            if (tries == 4 || no is Refused || no is Unlinked) {
              rethrow;
            }
            await Future<void>.delayed(hole * (tries + 1));
          }
        }
      } on Refused catch (no) {
        if (no.status == 413) {
          await cloud.keepJob(job, {'state': 'failed', 'why': no.why});
        } else {
          throw _Lost();
        }
      }
    }

    try {
      for (var tries = 0; !lost;) {
        if (off || await _rests() != null) {
          throw _Rest();
        }
        Json change;
        try {
          change = job['kind'] == 'research' ? await research(job, web, ask) : await _words(job, ask);
        } on Plain catch (no) {
          if (no.key) {
            _badKey = _key;
            _badWhy = no.why;
            throw _Rest();
          }
          change = {'state': 'failed', 'why': no.why};
        } on _Lost {
          rethrow;
        } on _Rest {
          rethrow;
        } catch (_) {
          if (++tries < 3 && !lost) {
            await Future<void>.delayed(hole * tries);
            continue;
          }
          change = {'state': 'failed', 'why': 'Something went wrong. Try again.'};
        }
        if (lost) {
          return;
        }
        await save(change);
        if (change['state'] != null) {
          return;
        }
        job = {...job, ...change};
      }
    } on _Lost {
      return;
    } on _Rest {
      // Another device goes on from here.
      await save({'state': 'open', 'why': ''}).catchError((_) {});
    } finally {
      _job = null;
      holds.cancel();
    }
  }

  Future<Json> _words(Json job, Future<String> Function(String) ask) async {
    const roles = {'write': 'Write the whole text, ready to use.', 'plan': 'Make a short plan with steps and days.', 'marketing': 'You help to sell. Write plainly and honestly.', 'ask': 'Answer in a few short sentences.'};
    final text = await ask("${_knows(job)}${roles[job['kind']]} Answer in the person's language, with only the work itself. Give no price, date, name or fact that is not here: write [ ] where the person must fill it in. You cannot send, post, pay or open anything: say so if it is asked.\n\nThe person asks: ${jsonEncode(job['what'])}");
    return {'step': 1, 'state': 'done', 'result': text};
  }

  /// The same as in the cloud: the helper that is asked, the open tasks, and
  /// the last words with this device.
  String _knows(Json job) {
    final helper = store.items['helper ${job['helper']}'];
    final said = [helper == null ? "You are Mikuda, the person's friendly assistant. You only have words here: no computer, no files." : 'You are ${jsonEncode(helper['name'])}, a helper of the person. ${helper['words'] ?? ''}'];
    if (job['kind'] == 'ask') {
      final tasks = store.openTasks().take(60).toList();
      if (tasks.isNotEmpty) {
        said.add('It is ${clock().toUtc().toIso8601String().substring(0, 16)} UTC. Their open tasks: ${jsonEncode([for (final one in tasks) [one['what'], one['date'] ?? 'no day']])}');
      }
      final before = store.all('job').where((one) => one['kind'] == 'ask' && one['state'] == 'done' && one['from'] == job['from'] && (one['helper'] ?? '') == (job['helper'] ?? '')).toList()..sort((a, b) => (a['at'] as int).compareTo(b['at'] as int));
      if (before.isNotEmpty) {
        said.add('Said before: ${jsonEncode([for (final one in before.skip(before.length > 4 ? before.length - 4 : 0)) [one['what'], String.fromCharCodes((one['result'] as String).runes.take(800))]])}');
      }
    }
    return '${said.join('\n')}\n\n';
  }

  /// Once for each job of this phone that ended since the worker began, also
  /// when another device did it.
  Future<void> _tellDone() async {
    final me = cloud.now['me'];
    if (me == null) {
      return;
    }
    final since = store.settings['told'] as int?;
    final ended = store.all('job').where((one) => one['from'] == me && one['ended'] is int && ['done', 'failed'].contains(one['state'])).toList()..sort((a, b) => (a['ended'] as int).compareTo(b['ended'] as int));
    final last = ended.lastOrNull?['ended'] as int? ?? 0;
    if (since != null) {
      for (final one in ended.where((one) => (one['ended'] as int) > since)) {
        final text = String.fromCharCodes((one['what'] as String).runes.take(80));
        await body.tell(one['state'] == 'done' ? 'Done' : 'It did not work', text);
      }
    }
    if (since == null || last > since) {
      store.settings['told'] = last;
      await store.save();
    }
  }

  /// Switched off: what it did is given to the others.
  Future<void> end() async {
    off = true;
    final job = _job;
    try {
      if (job != null) {
        // What it was just asking is thrown away.
        await cloud.keepJob(job, {'state': 'open', 'why': ''});
      }
    } catch (_) {
      // It was stopped, or is free again after two minutes.
    }
    try {
      await cloud.beat(const [], off: true);
    } catch (_) {
      // They see it themselves after two and a half minutes.
    }
  }
}

class _Lost implements Exception {}

class _Rest implements Exception {}

// ---- Inside Android's service ----

const workChannel = MethodChannel('mikuda/service');
// One that cannot be read now is never thrown away from here.
const _safe = FlutterSecureStorage(aOptions: AndroidOptions(resetOnError: false));

class _RealBody implements Body {
  @override
  Future<({int level, bool charging})> battery() async {
    final got = await workChannel.invokeMapMethod<String, Object?>('battery');
    return (level: got!['level'] as int, charging: got['charging'] as bool);
  }

  @override
  Future<Json> settings() async => jsonDecode(await _safe.read(key: 'work') ?? '{}') as Json;
  @override
  Future<String?> key() => _safe.read(key: 'work-key');
  String _said = '';
  @override
  Future<void> say(String status, {int asks = 0, bool rests = false}) async {
    final all = '$status $asks $rests $banglaOn';
    if (all != _said) {
      _said = all;
      await workChannel.invokeMethod<void>('say', {'status': status, 'asks': asks, 'rests': rests, 'shown': t(status), 'off': t('Turn off')});
    }
  }

  @override
  Future<void> tell(String title, String text) => workChannel.invokeMethod<void>('tell', {'title': t(title), 'text': text});
}

/// Begun by Android's service, apart from the app's pages. It has a file of
/// its own, so the two never write in one.
Future<void> runWorker() async {
  WidgetsFlutterBinding.ensureInitialized();
  final body = _RealBody();
  var woken = Completer<void>();
  Worker? worker;
  workChannel.setMethodCallHandler((call) async {
    if (call.method == 'look' && !woken.isCompleted) {
      woken.complete();
    } else if (call.method == 'end') {
      await worker?.end();
    }
  });
  final settings = await body.settings();
  banglaOn = settings['bangla'] == true;
  final address = settings['cloud'], key = await _safe.read(key: 'key');
  if (address is! String || key == null) {
    await workChannel.invokeMethod<void>('over');
    return;
  }
  final folder = await workChannel.invokeMethod<String>('folder');
  final store = await Store.open(File('$folder/work.json'));
  final work = worker = Worker(Cloud(store, address, key), body);
  while (!work.off) {
    var more = false;
    try {
      banglaOn = (await body.settings())['bangla'] == true;
      more = await work.round();
    } on Unlinked {
      await store.forget();
      await workChannel.invokeMethod<void>('over');
      return;
    } on Refused catch (no) {
      await body.say(no.why, asks: work.asksToday);
    } catch (_) {
      await body.say('No internet', asks: work.asksToday);
    }
    await Future.any([woken.future, Future<void>.delayed(more ? const Duration(seconds: 3) : _every)]);
    woken = Completer<void>();
  }
}
