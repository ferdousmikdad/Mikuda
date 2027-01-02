import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/mind.dart';
import 'package:mikuda_phone/store.dart';
import 'package:mikuda_phone/when.dart';

// A Sunday, 10:30.
final now = DateTime(2026, 12, 27, 10, 30);
final today = dayOf(now);

/// A small cloud in memory.
class There {
  List<Json> computers = [];
  int rev = 0;
  bool off = false;
  bool lostAnswer = false;
  bool unlinked = false;
  final Map<String, Json> items = {};
  final Map<String, Json> dailies = {};
  final List<String> asked = [];
  int jobs = 0;

  void put(String kind, String id, Object? data) {
    rev++;
    items['$kind $id'] = {'kind': kind, 'id': id, 'rev': rev, 'gone': data == null, 'data': data};
  }

  Future<Said> send(String method, Uri url, String key, Object? body) async {
    if (off) {
      throw const SocketException('no internet');
    }
    if (unlinked) {
      return Said(401, {'why': 'This device is not linked.'});
    }
    final sent = body == null ? null : jsonDecode(jsonEncode(body)) as Json;
    final what = url.path.substring(1);
    asked.add('$method $what');
    var answer = <String, dynamic>{};
    if (what == 'sync' && sent == null) {
      final since = int.parse(url.queryParameters['since']!);
      answer = {'items': items.values.where((one) => (one['rev'] as int) > since).toList(), 'rev': rev, 'top': rev, 'first': 0, 'more': false};
    } else if (what == 'sync') {
      for (final one in sent!['items'] as List) {
        put(one['kind'] as String, one['id'] as String, one['gone'] == true ? null : one['data']);
      }
    } else if (what == 'jobs') {
      final id = sent!['id'] as String;
      if (items['job $id'] == null) {
        jobs++;
        put('job', id, {...sent, 'state': 'open', 'result': '', 'why': '', 'at': 5});
      }
      answer = {'job': items['job $id']!['data']};
    } else if (what == 'now') {
      answer = {'me': 'me', 'pc': true, 'asks': 1, 'limit': 100, 'computers': computers};
    } else if (what == 'daily') {
      final id = sent!['id'] as String;
      sent['gone'] == true ? dailies.remove(id) : dailies[id] = {...sent, 'from': 'me'};
      answer = {'daily': dailies[id]};
    } else if (what == 'decide') {
      final wait = items['wait ${sent!['id']}']!['data'] as Json;
      if (wait['mark'] != sent['mark']) {
        return Said(409, {'why': 'It changed. Look at it again.'});
      }
      wait['state'] = sent['yes'] == true ? 'yes' : 'no';
      answer = {'wait': wait};
    }
    if (lostAnswer) {
      lostAnswer = false;
      throw const SocketException('broke off');
    }
    return Said(200, jsonDecode(jsonEncode(answer)) as Json);
  }
}

void main() {
  test('dates in English and Bangla', () {
    void check(String said, String what, int? day, int? minute) {
      final wish = understand(said, now);
      expect(wish?.what, what, reason: said);
      expect(wish?.day, day, reason: said);
      expect(wish?.minute, minute, reason: said);
    }

    check('Remind me to call Rafi tomorrow at 5 pm', 'call Rafi', today + 1, 17 * 60);
    check('remind me at 9 am to feed the goats', 'feed the goats', today + 1, 9 * 60);
    check('remind me at 11:15 to feed the goats', 'feed the goats', today, 11 * 60 + 15);
    check('Add a task: finish the banner by Friday', 'finish the banner', today + 5, null);
    check('remind me on Sunday to rest', 'rest', today + 7, null);
    check('remind me in 20 minutes to drink water', 'drink water', today, 10 * 60 + 50);
    check('remind me in half an hour to drink water', 'drink water', today, 11 * 60);
    check('add task buy 12 eggs', 'buy 12 eggs', null, null);
    check('আমাকে কাল সকাল ৯টায় মনে করিয়ে দিও রাফিকে ফোন করতে', 'রাফিকে ফোন করতে', today + 1, 9 * 60);
    check('রাত ৮টায় মনে করিয়ে দাও ওষুধ খেতে', 'ওষুধ খেতে', today, 20 * 60);
    expect(understand('what is a goat', now), null);
    expect(understand('remind me', now), null);
    expect(dateOf(today), DateTime(2026, 12, 27));
  });

  test('answered with no internet', () {
    final store = Store(null);
    expect(answerHere(store, 'What time is it?', now), 'It is 10:30 AM.');
    expect(answerHere(store, "what's on today", now), 'Nothing for today.');
    expect(answerHere(store, 'remind me to call Rafi at 5 pm', now), 'Today, 5:00 PM: call Rafi');
    expect(answerHere(store, "What's on today?", now), 'Today:\n• call Rafi, 5:00 PM');
    expect(answerHere(store, 'remind me my password is blue42', now), contains('do not keep'));
    expect(store.openTasks().length, 1);
    expect(answerHere(store, 'write a post', now), null);
    expect(store.alarms(now).single.at, DateTime(2026, 12, 27, 17));
    store.tick(store.openTasks().single, true, now);
    expect(store.alarms(now), isEmpty);
  });

  test('the kind is guessed', () {
    expect([for (final one in ['Research goat milk prices', 'make a banner for the shop', 'write a post', 'plan my week', 'how are you', 'গবেষণা করো ছাগল', 'an advert for milk']) kindOf(one)], ['research', 'pc', 'write', 'plan', 'ask', 'research', 'marketing']);
  });

  test('a computer that is named is found, and no guess when several fit', () {
    final two = <Json>[
      {'id': 'a', 'name': 'Mac', 'kind': 'mac'},
      {'id': 'b', 'name': 'Shop', 'kind': 'windows'},
    ];
    expect([for (final said in ['Open my mail on my PC.', 'on shop, open my mail', 'on my mac open it', 'পিসিতে মেইল খোলো', 'open the shop page']) computerIn(said, two)], ['b', 'b', 'a', 'b', '']);
    expect(computerIn('open it on my pc', [...two, {'id': 'c', 'name': 'Home', 'kind': 'linux'}]), '');
  });

  test('offline work goes later, and a lost answer begins nothing twice', () async {
    final there = There()..off = true;
    final dir = Directory.systemTemp.createTempSync();
    final file = File('${dir.path}/phone.json');
    var store = await Store.open(file);
    store.addTask(Wish('Feed the goats', today, 600));
    store.ask('research', 'goat milk', now: now);
    await store.save();
    var cloud = Cloud(store, 'https://home.example', 'k', send: there.send);
    await expectLater(cloud.sync(), throwsA(isA<SocketException>()));
    // The app is closed and opened again.
    store = await Store.open(file);
    expect(store.out.length, 2);
    cloud = Cloud(store, 'https://home.example', 'k', send: there.send);
    there.off = false;
    await Future.wait([cloud.sync(), cloud.sync()]);
    expect(there.items.length, 2);
    store.ask('ask', 'hello', now: now);
    there.lostAnswer = true;
    await expectLater(cloud.sync(), throwsA(isA<SocketException>()));
    await cloud.sync();
    expect(there.jobs, 2);
    expect(store.out, isEmpty);
    expect(store.all('job').map((one) => one['state']), everyElement('open'));
    dir.deleteSync(recursive: true);
  });

  test('a change here is not lost by what comes', () async {
    final there = There();
    there.put('task', 't1', {'id': 't1', 'what': 'Old', 'day': null, 'at': null, 'done': null});
    final store = Store(null);
    final cloud = Cloud(store, 'https://home.example', 'k', send: there.send);
    await cloud.sync();
    store.tick(store.openTasks().single, true, now);
    store.came({'items': [there.items['task t1']], 'rev': there.rev});
    expect(store.openTasks(), isEmpty);
    await cloud.sync();
    expect(there.items['task t1']!['data']['done'], today);
    // Deleted on the computer.
    there.put('task', 't1', null);
    await cloud.sync();
    expect(store.all('task'), isEmpty);
    // A new cloud: all of it again.
    there.items.clear();
    there.rev = 0;
    there.put('task', 't9', {'id': 't9', 'what': 'New', 'day': null, 'at': null, 'done': null});
    await cloud.sync();
    expect(store.openTasks().single['what'], 'New');
  });

  test('a yes is only for what was shown', () async {
    final there = There();
    there.put('wait', 'w1', {'id': 'w1', 'state': 'waits', 'words': 'Hello', 'mark': 'm1'});
    final store = Store(null);
    final cloud = Cloud(store, 'https://home.example', 'k', send: there.send);
    await cloud.sync();
    final shown = store.all('wait').single;
    there.put('wait', 'w1', {'id': 'w1', 'state': 'waits', 'words': 'Other', 'mark': 'm2'});
    await expectLater(cloud.decide(shown, true), throwsA(isA<Refused>()));
    await cloud.sync();
    await cloud.decide(store.all('wait').single, true);
    expect(store.all('wait').single['state'], 'yes');
    there.unlinked = true;
    await expectLater(cloud.sync(), throwsA(isA<Unlinked>()));
  });

  test('only a link of ours is a link', () {
    final code = 'a' * 32;
    expect(readLink('mikuda://link?u=https%3A%2F%2Fmikuda-home.me.workers.dev&c=$code')!.url, 'https://mikuda-home.me.workers.dev');
    for (final other in ['https://example.com', 'mikuda://link?u=http%3A%2F%2Fx.example&c=$code', 'mikuda://link?u=https%3A%2F%2Fx.example&c=12', 'mikuda://link?u=https%3A%2F%2Fa%40x.example&c=$code', '']) {
      expect(readLink(other), null, reason: other);
    }
  });

  // Started by cloud/phone.mjs with the real cloud program.
  final near = Platform.environment['MIKUDA_NEAR'];
  test('with the real cloud program', skip: near == null, () async {
    final owner = Platform.environment['MIKUDA_OWNER']!;
    final code = (await internet('POST', Uri.parse('$near/link/new'), owner, {})).body['code'] as String;
    final key = await Cloud.link(near!, code, 'Test phone');
    await expectLater(Cloud.link(near, code, 'Twice'), throwsA(isA<Refused>()));
    final store = Store(null);
    final cloud = Cloud(store, near, key);
    store.addTask(Wish('Feed the goats', today, 600));
    final job = store.ask('write', 'A post', now: DateTime.now());
    for (var i = 0; i < 60 && store.items['job ${job['id']}']!['state'] != 'done'; i++) {
      await cloud.sync();
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    expect(store.items['job ${job['id']}']!['result'], 'From the cloud');
    expect(cloud.now['pc'], false);
    final second = Store(null);
    await Cloud(second, near, key).sync();
    expect(second.openTasks().single['what'], 'Feed the goats');
    await cloud.unlink();
    await expectLater(cloud.sync(), throwsA(isA<Unlinked>()));
  });
}
