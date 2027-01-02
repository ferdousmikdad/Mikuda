import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/brain.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/research.dart';
import 'package:mikuda_phone/store.dart';
import 'package:mikuda_phone/worker.dart';

import 'core_test.dart' show now;

class PretendBody implements Body {
  int level = 80;
  bool charging = false;
  Json set = {'ai': 'CLAUDE', 'limit': 5};
  String? secret = 'a-good-key-for-tests';
  final List<String> said = [], told = [];
  bool rested = false;
  @override
  Future<({int level, bool charging})> battery() async => (level: level, charging: charging);
  @override
  Future<Json> settings() async => set;
  @override
  Future<String?> key() async => secret;
  @override
  Future<void> say(String status, {int asks = 0, bool rests = false}) async {
    said.add(status);
    rested = rests;
  }

  @override
  Future<void> tell(String title, String text) async => told.add('$title: $text');
}

class PretendWeb implements Web {
  final List<String> read_ = [];
  @override
  Future<List<String>> find(String what) async => ['https://en.wikipedia.org/wiki/Goat'];
  @override
  Future<Json?> read(String url) async {
    read_.add(url);
    return url.contains('goats.example') ? {'url': url, 'title': 'Goats', 'words': 'A dairy goat gives about three litres of milk a day.'} : null;
  }
}

/// The jobs of a cloud, as far as a worker sees them.
class Jobs {
  final List<Json> open = [];
  final Map<String, Json> all = {};
  final List<Json> beats = [], saves = [];
  List<Json> changed = [];
  bool gone = false, unlinked = false;
  int holes = 0, rev = 0;

  Json add(String id, String kind, String what, {Json data = const {}, int step = 0}) {
    final job = all[id] = <String, dynamic>{'id': id, 'kind': kind, 'what': what, 'helper': '', 'from': 'me', 'state': 'open', 'step': step, 'data': data, 'result': '', 'why': '', 'at': 5};
    open.add(job);
    return job;
  }

  Future<Said> send(String method, Uri url, String key, Object? body) async {
    if (unlinked) {
      return Said(401, {});
    }
    final what = url.path.substring(1), sent = body as Json? ?? {};
    switch (what) {
      case 'sync':
        final items = [for (final one in changed) {'kind': 'job', 'id': one['id'], 'data': {...one}}];
        changed = [];
        return Said(200, {'items': items, 'rev': rev += items.length, 'top': rev, 'first': 0, 'more': false});
      case 'beat':
        beats.add(sent);
        return Said(200, {'me': 'me', 'pc': false});
      case 'jobs/claim':
        final job = open.where((one) => (sent['can'] as List).contains(one['kind'])).firstOrNull;
        open.remove(job);
        return Said(200, {'job': job == null ? null : {...job..addAll({'state': 'going', 'lease': 'L'})}});
      case 'jobs/save':
        if (holes > 0) {
          holes--;
          throw const SocketException('a hole');
        }
        if (gone) {
          return Said(409, {'why': 'That job is no longer yours.'});
        }
        saves.add({...sent});
        final job = all[sent['id']]!;
        job.addAll({...sent}..remove('lease'));
        if (['done', 'failed'].contains(sent['state'])) {
          changed.add(job..['ended'] = 100 + saves.length);
        }
        return Said(200, {'job': job});
      default:
        return Said(200, {'me': 'me', 'pc': false});
    }
  }
}

void main() {
  late Jobs jobs;
  late PretendBody body;
  late List<String> asked;
  late PretendWeb web;
  Future<String> answer(Ai ai, String key, String words) async {
    expect((ai.id, key), ('CLAUDE', body.secret));
    asked.add(words);
    if (words.startsWith('Name at most')) {
      return '- https://goats.example/milk\nhttps://192.168.0.1/admin\nhttps://gone.example/x';
    }
    return words.startsWith('These pages') ? 'ANSWER: About three litres.\n- Three litres a day | 1 | about three litres of milk a day\n- It is the best | 1 | the best milk of all' : 'A short answer';
  }

  Worker begin({Think? think}) => Worker(Cloud(Store(null), 'https://home.example', 'k', send: jobs.send), body, think: think ?? answer, web: web, clock: () => now)..hole = const Duration(milliseconds: 5);
  setUp(() {
    jobs = Jobs();
    body = PretendBody();
    asked = [];
    web = PretendWeb();
  });

  test('it does the jobs it may, keeps each step, and tells when one is done', () async {
    final worker = begin();
    expect(await worker.round(), false);
    expect(body.said.last, 'Ready for work.');
    expect((jobs.beats.last['can'] as List).toSet(), {'research', 'write', 'plan', 'marketing', 'ask'});
    jobs.add('p1', 'pc', 'Open my sales sheet');
    jobs.add('r1', 'research', 'How much milk does a goat give?');
    expect(await worker.round(), true);
    expect([for (final one in jobs.saves) one['step']], [1, 2, 3]);
    expect(jobs.saves.first['data'], {'urls': ['https://goats.example/milk', 'https://gone.example/x', 'https://en.wikipedia.org/wiki/Goat']});
    final done = jobs.saves.last;
    expect(done['state'], 'done');
    expect(done['result'], contains('✓ Three litres a day [1]'));
    expect(done['result'], contains('? It is the best'));
    expect(done['sources'], [{'url': 'https://goats.example/milk', 'title': 'Goats'}]);
    expect(body.told, ['Done: How much milk does a goat give?']);
    expect(jobs.all['p1']!['state'], 'open', reason: 'what needs a computer is not for a phone');
    expect(await worker.round(), false);
    expect(body.told.length, 1, reason: 'told once');
    expect(worker.asksToday, 2);
  });

  test('it goes on where another device stopped', () async {
    jobs.add('r1', 'research', 'Milk?', step: 2, data: {'pages': [{'url': 'https://goats.example/milk', 'title': 'Goats', 'words': 'about three litres of milk a day'}]});
    await begin().round();
    expect(asked.length, 1);
    expect(web.read_, isEmpty);
    expect(jobs.saves.single['state'], 'done');
  });

  test('the battery is low: it pauses, and goes on only well above that', () async {
    final worker = begin();
    jobs.add('a1', 'ask', 'Hello?');
    Future<void> at(int level, String says, {bool charging = false}) async {
      body
        ..level = level
        ..charging = charging;
      await worker.round();
      expect(body.said.last, says, reason: '$level');
    }

    await at(19, 'Paused: the battery is low.');
    expect(body.rested, true);
    expect(jobs.beats.last, {'can': <String>[], 'off': true});
    await at(22, 'Paused: the battery is low.');
    expect(asked, isEmpty);
    await at(10, 'Working…', charging: true);
    expect(asked.length, 1);
    await at(22, 'Ready for work.');
    body.set = {...body.set, 'charging': true};
    await at(90, 'Waits until the phone is charging.');
    expect(body.rested, true);
  });

  test('the limit of a day holds, and the job goes to another', () async {
    final worker = begin();
    body.set = {'ai': 'CLAUDE', 'limit': 1};
    jobs.add('r1', 'research', 'Milk?');
    await worker.round();
    expect(asked.length, 1);
    expect(jobs.saves.last, {'id': 'r1', 'lease': 'L', 'state': 'open', 'why': ''});
    await worker.round();
    expect(body.said.last, 'The limit of AI answers for today is reached.');
    expect(body.rested, false);
    expect(jobs.beats.last['off'], true);
  });

  test('a key that is refused is not tried again, and a new one is', () async {
    var good = false;
    final worker = begin(think: (ai, key, words) async {
      asked.add(words);
      return good ? 'Fine' : throw Plain('The AI does not accept its key.', key: true);
    });
    jobs.add('a1', 'ask', 'Hello?');
    await worker.round();
    expect(jobs.saves.single['state'], 'open');
    jobs.add('a2', 'ask', 'Hello?');
    await worker.round();
    expect(body.said.last, 'The AI does not accept its key.');
    expect(asked.length, 1);
    good = true;
    body.secret = 'another-key-for-tests';
    await worker.round();
    expect(jobs.saves.last['result'], 'Fine');
    body.secret = null;
    await worker.round();
    expect(body.said.last, 'No AI key is on this phone yet.');
  });

  test('stopped from elsewhere: nothing more is asked or kept', () async {
    jobs.add('r1', 'research', 'Milk?');
    jobs.gone = true;
    await begin().round();
    expect(asked.length, 1);
    expect(jobs.saves, isEmpty);
    expect(body.told, isEmpty);
  });

  test('switched off in the middle: the job is free for the others', () async {
    late final Worker worker;
    worker = begin(think: (_, _, _) async {
      await worker.end();
      jobs.gone = true; // It is not its own from then on.
      return 'late';
    });
    jobs.add('a1', 'ask', 'Hello?');
    await worker.round();
    expect(jobs.saves.single['state'], 'open');
    expect(jobs.beats.last['off'], true);
  });

  test('a hole in the internet loses nothing, and a job that fails says why', () async {
    jobs
      ..holes = 2
      ..add('a1', 'ask', 'Hello?');
    await begin().round();
    expect(jobs.saves.single['result'], 'A short answer');
    expect(asked.length, 1);
    jobs.add('a2', 'ask', 'Hello?');
    var tries = 0;
    await begin(think: (_, _, _) async {
      tries++;
      throw const SocketException('no');
    }).round();
    expect(tries, 3);
    expect(jobs.saves.last['state'], 'failed');
    jobs.unlinked = true;
    await expectLater(begin().round(), throwsA(isA<Unlinked>()));
  });

  test('strangers never lead into the home network', () {
    for (final inside in ['10.0.0.5', '127.0.0.1', '192.168.1.1', '172.16.0.1', '172.31.9.9', '169.254.169.254', '100.64.0.1', '0.0.0.0', '224.0.0.1', '::1', 'fe80::1', 'fc00::1', 'fd12::1', '::ffff:192.168.1.1', '64:ff9b::c0a8:101', '2002:c0a8:101::1']) {
      expect(isPublic(InternetAddress(inside)), false, reason: inside);
    }
    for (final outside in ['8.8.8.8', '172.32.0.1', '100.128.0.1', '2606:4700::1111']) {
      expect(isPublic(InternetAddress(outside)), true, reason: outside);
    }
    expect(picks(['https://a.example/x', 'https://www.a.example/y', 'http://b.example', 'https://localhost/', 'https://shop.example/buy', 'https://router.lan/', 'https://[::1]/', 'https://c.example:8080/', 'https://me:pw@d.example/']), ['https://a.example/x']);
  });

  test('the same small parts as in the cloud', () {
    expect(robotsAllow('User-agent: *\nDisallow: /private\nAllow: /private/open', '/private/open/1'), true);
    expect(robotsAllow('User-agent: other\nDisallow: /\n\nUser-agent: *\nDisallow: /x*.pdf\$', '/xa.pdf'), false);
    expect(robotsAllow('User-agent: MikudaResearch\nDisallow: /', '/'), false);
    expect(wordsOf('<html><head><title>x</title></head><nav>Menu</nav><main><p>Goats &amp; milk</p><script>bad()</script></main></html>'), 'Goats & milk');
    expect(claims('ANSWER: Yes.\n- a | 7 | b c d', const []).result, contains('only a guess'));
    expect(readAnswer(brains.first, {'choices': [{'message': {'content': ' Hi '}}]}), 'Hi');
    expect(readAnswer(brains[2], {'content': [{'type': 'text', 'text': 'Hi'}]}), 'Hi');
    expect(readAnswer(brains.first, {}), '');
  });

  // Started by cloud/phone.mjs.
  final near = Platform.environment['MIKUDA_NEAR'];
  test('a phone works with the real cloud program', skip: near == null, () async {
    final owner = Platform.environment['MIKUDA_OWNER']!;
    final code = (await internet('POST', Uri.parse('$near/link/new'), owner, {})).body['code'] as String;
    final key = await Cloud.link(near!, code, 'Worker');
    final worker = Worker(Cloud(Store(null), near, key), body, think: answer, web: web, clock: DateTime.now);
    await worker.round();
    expect((worker.cloud.now['phones'] as List).where((one) => one['name'] == 'Worker').single['works'], true);
    final me = Store(null)..ask('research', 'How much milk does a goat give?', now: DateTime.now());
    final app = Cloud(me, near, key);
    await app.sync();
    await worker.round();
    await app.sync();
    final done = me.all('job').singleWhere((one) => one['what'] == 'How much milk does a goat give?');
    expect((done['state'], done['why']), ('done', ''));
    expect(done['result'], contains('✓ Three litres a day [1]'));
    expect(body.told, ['Done: How much milk does a goat give?']);
    // A daily job of this phone, kept and taken away again.
    await app.daily({'id': 'day-aaaaaa', 'what': 'News', 'kind': 'ask', 'minute': 420, 'offset': 360, 'on': true});
    expect(me.all('daily').single['from'], app.now['me']);
    await app.daily({'id': 'day-aaaaaa', 'gone': true});
    expect(me.all('daily'), isEmpty);
    await worker.end();
    expect((worker.cloud.now['phones'] as List).where((one) => one['name'] == 'Worker').single['works'], false);
  });
}
