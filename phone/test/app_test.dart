import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/app.dart';
import 'package:mikuda_phone/brain.dart';
import 'package:mikuda_phone/store.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/files_page.dart';
import 'package:mikuda_phone/phone.dart';
import 'package:mikuda_phone/screens.dart';
import 'package:mikuda_phone/words.dart';

import 'core_test.dart' show There, now, today;

class PretendPhone implements Phone {
  final Map<String, String> keys = {};
  bool? lock = true;
  int locks = 0;
  bool mayRing = true;
  String words = '';
  final List<String> spoken = [];
  List<({DateTime at, String what})> alarms = [];

  @override
  Future<File?> file() async => null;
  final List<String> saved = [];
  ({File file, String name})? picks;
  @override
  Future<Directory> room() async => Directory.systemTemp;
  @override
  Future<String> save(File file, String name) async {
    saved.add(name);
    return name;
  }

  @override
  Future<({File file, String name})?> pick() async => picks;
  @override
  Future<String?> secret(String name) async => keys[name];
  @override
  Future<void> keep(String name, String? value) async => value == null ? keys.remove(name) : keys[name] = value;
  @override
  Future<bool?> unlock(String why) async {
    locks++;
    return lock;
  }

  @override
  Future<bool> hear(bool bangla, void Function(String words, bool last) said) async {
    said(words, true);
    return true;
  }

  /// This phone working by itself, and what was asked of it.
  final Map<String, Object?> works = {'can': true, 'on': false, 'runs': false, 'free': false, 'maker': 'xiaomi'};
  final List<String> worked = [];
  bool notices = true;
  @override
  Future<Map<String, Object?>> workState() async => {...works};
  @override
  Future<bool> work(String what) async {
    worked.add(what);
    if (what == 'start' && notices || what == 'stop') {
      works['on'] = works['runs'] = what == 'start';
    }
    return what != 'start' || notices;
  }

  @override
  Future<void> stopHearing() async {}
  @override
  Future<void> speak(String text, bool bangla) async => spoken.add(text);
  @override
  Future<void> quiet() async {}
  @override
  Future<bool> ring(List<({DateTime at, String what})> alarms, {bool ask = false}) async {
    this.alarms = alarms;
    mayRing |= ask;
    return mayRing;
  }
}

void main() {
  late There there;
  late PretendPhone phone;
  late App app;

  Future<void> begin(WidgetTester tester, {bool linked = true, Think think = askAi}) async {
    there = There();
    phone = PretendPhone();
    app = App(phone, send: there.send, clock: () => now);
    await app.open();
    if (linked) {
      final link = 'mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}';
      there.items.clear();
      app = App(phone, think: think, clock: () => now, send: (method, url, key, body) async => url.path == '/link/use' ? Said(200, {'id': 'd1', 'key': 'k' * 64}) : there.send(method, url, key, body));
      await app.open();
      expect(await app.link(link), true);
      app.note = '';
    }
    addTearDown(app.dispose);
    await tester.pumpWidget(Mikuda(app));
    await tester.pump();
  }

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 6; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
  }

  Future<void> go(WidgetTester tester, String row) async {
    final there = find.byKey(ValueKey('row $row'));
    await tester.ensureVisible(there);
    await tester.tap(there);
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
  }

  Future<void> back(WidgetTester tester) async {
    await tester.pageBack();
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
  }

  // The look comes back every some seconds: ended before a test ends.
  Future<void> end(WidgetTester tester) async {
    await tester.pumpWidget(const SizedBox());
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
  }

  testWidgets('with no cloud it keeps tasks and rings', (tester) async {
    await begin(tester, linked: false);
    expect(find.text('Not linked'), findsOneWidget);
    await go(tester, '');
    await tester.enterText(find.byType(TextField), 'remind me to call Rafi at 5 pm');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.arrow_upward));
    await settle(tester);
    expect(find.text('Today, 5:00 PM: call Rafi'), findsOneWidget);
    expect(phone.alarms.single.what, 'call Rafi');
    await back(tester);
    await go(tester, 'day');
    expect(find.text('call Rafi'), findsOneWidget);
    await tester.tap(find.byType(Checkbox));
    await settle(tester);
    expect(phone.alarms, isEmpty);
    expect(there.asked, isEmpty, reason: 'nothing leaves the phone');
    await end(tester);
  });

  testWidgets('a question goes to the cloud and is answered, aloud when it was said', (tester) async {
    await begin(tester);
    phone.words = 'research goat milk prices';
    await go(tester, '');
    // The microphone only writes: nothing goes before the user sends it.
    await tester.tap(find.byIcon(Icons.mic_none));
    await settle(tester);
    expect(there.items.values.where((one) => one['kind'] == 'job'), isEmpty);
    expect(find.text('research goat milk prices'), findsOneWidget);
    await tester.enterText(find.byType(TextField), '');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.graphic_eq));
    await settle(tester);
    final job = there.items.values.singleWhere((one) => one['kind'] == 'job');
    expect(job['data']['kind'], 'research');
    there.put('job', job['id'] as String, {...job['data'] as Map<String, dynamic>, 'state': 'done', 'result': 'Three dollars.', 'sources': [{'title': 'Goats', 'url': 'https://goats.example/'}]});
    await app.look();
    await settle(tester);
    expect(find.text('Three dollars.'), findsOneWidget);
    expect(find.textContaining('https://goats.example/'), findsOneWidget);
    expect(phone.spoken, ['Three dollars.']);
    await end(tester);
  });

  testWidgets('a yes needs the lock of the phone, and shows every word before', (tester) async {
    await begin(tester);
    final wait = {'id': 'w1', 'state': 'waits', 'to': 'Rafi', 'subject': 'Prices', 'words': 'Hello Rafi, 5 dollars.', 'mark': 'm1', 'here': false};
    there.put('wait', 'w1', wait);
    there.put('wait', 'w2', {...wait, 'id': 'w2', 'here': true, 'to': 'Tuli', 'words': 'Hi'});
    await app.look();
    await tester.pump();
    // In the chat and in the day, with every word.
    await go(tester, '');
    expect(find.text('Hello Rafi, 5 dollars.'), findsOneWidget);
    expect(find.text('Yes, send it'), findsOneWidget);
    await back(tester);
    await go(tester, 'day');
    expect(find.text('Hello Rafi, 5 dollars.'), findsOneWidget);
    expect(find.text('Yes, send it'), findsOneWidget, reason: 'not for the one that needs the computer');
    phone.lock = false;
    await tester.tap(find.text('Yes, send it'));
    await settle(tester);
    expect(there.items['wait w1']!['data']['state'], 'waits');
    phone.lock = null;
    await tester.tap(find.text('Yes, send it'));
    await settle(tester);
    expect(there.items['wait w1']!['data']['state'], 'waits');
    expect(find.textContaining('Set a screen lock'), findsOneWidget);
    phone.lock = true;
    await tester.tap(find.text('Yes, send it'));
    await settle(tester);
    expect(there.items['wait w1']!['data']['state'], 'yes');
    expect(phone.locks, 3);
    await end(tester);
  });

  testWidgets('helpers, the computer, and being unlinked', (tester) async {
    await begin(tester);
    there.put('helper', 'h1', {'id': 'h1', 'name': 'Nova', 'job': 'Looks at orders', 'words': 'x'});
    there.put('task', 't1', {'id': 't1', 'what': 'Late one', 'day': today - 3, 'at': null, 'done': null});
    await app.look();
    await tester.pump();
    expect(find.text('Computer on'), findsOneWidget);
    await go(tester, 'h1');
    await tester.enterText(find.byType(TextField), 'any orders?');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.arrow_upward));
    await settle(tester);
    expect(there.items.values.singleWhere((one) => one['kind'] == 'job')['data']['helper'], 'h1');
    expect(app.store.chat(), isEmpty, reason: 'a helper has a chat of its own');
    // An answer that was not looked at has a point, until the chat is opened.
    final job = there.items.values.singleWhere((one) => one['kind'] == 'job');
    await back(tester);
    expect(app.store.isNew('h1'), false);
    there.put('job', job['id'] as String, {...job['data'] as Map<String, dynamic>, 'state': 'done', 'result': 'Two orders.'});
    await app.look();
    await settle(tester);
    expect(find.text('Two orders.'), findsOneWidget, reason: 'the last words in the list');
    expect(app.store.isNew('h1'), true);
    await go(tester, 'h1');
    expect(app.store.isNew('h1'), false);
    expect(app.most(['', 'day', 'b2', 'x', 'h1']).first, 'h1');
    there.unlinked = true;
    await app.look();
    await settle(tester);
    expect(app.linked, false);
    expect(phone.keys, isEmpty);
    expect(app.store.items, isEmpty);
    await end(tester);
  });

  testWidgets('the files of a computer need the switch there and the lock here', (tester) async {
    await begin(tester);
    await phone.keep('screen', 'ab' * 32);
    final pc = {'id': 'b2', 'name': 'Shop', 'kind': 'windows', 'on': true};
    there.computers = [pc];
    expect(await app.filesOf(pc), null);
    expect(phone.locks, 0);
    expect(app.note, contains('Files for my other devices'));
    there.computers = [
      {...pc, 'files': true}
    ];
    phone.lock = false;
    expect(await app.filesOf(pc), null);
    expect(phone.locks, 1);
    phone.lock = true;
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    app = App(phone, clock: () => now, send: app.send, door: (_, _) async => throw const SocketException('off'));
    await app.open();
    await app.link('mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}&k=${'ab' * 32}');
    final files = (await app.filesOf(pc))!;
    await tester.pumpWidget(MaterialApp(home: FilesPage(app, files)));
    await settle(tester);
    expect(find.text('Your computer did not answer.'), findsOneWidget);
    // Away and back: the page needs the lock again.
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    await settle(tester);
    expect(find.text('Your computer did not answer.'), findsNothing);
    phone.lock = false;
    await tester.tap(find.text('Show the files again'));
    await settle(tester);
    expect(files.locked, true);
    phone.lock = true;
    await tester.tap(find.text('Show the files again'));
    await settle(tester);
    expect(files.locked, false);
    await end(tester);
    app.dispose();
  });

  testWidgets('with two computers the phone sees both, and chooses one', (tester) async {
    await begin(tester);
    there.computers = [
      {'id': 'owner', 'name': 'Mac', 'kind': 'mac', 'on': true},
      {'id': 'b2', 'name': 'Shop', 'kind': 'windows', 'on': false},
    ];
    await app.look();
    await tester.pump();
    Json job(String what) => there.items.values.singleWhere((one) => one['kind'] == 'job' && one['data']['what'] == what)['data'] as Json;
    Future<void> ask(String what, [String? chip]) async {
      await tester.enterText(find.byType(TextField), what);
      await tester.pump();
      if (chip != null) {
        await tester.ensureVisible(find.text(chip));
        await tester.pump();
        await tester.tap(find.text(chip));
        await tester.pump();
      }
      await tester.tap(find.byIcon(Icons.arrow_upward));
      await settle(tester);
    }

    await go(tester, '');
    await ask('open my mail', 'Shop');
    expect(job('open my mail')['for'], 'b2');
    await ask('open the door on my mac');
    expect(job('open the door on my mac')['for'], 'owner');
    await ask('open a page');
    expect(job('open a page')['for'], null, reason: 'the choice was for one job');
    // The page of a computer: its own work, and no picture of one that is off.
    await back(tester);
    await go(tester, 'b2');
    expect(find.text('Off'), findsOneWidget);
    expect(find.text('open my mail'), findsOneWidget);
    expect(find.text('open a page'), findsNothing);
    expect(find.text('See it'), findsNothing);
    await ask('close it again');
    expect(job('close it again')['for'], 'b2');
    await back(tester);
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    expect(find.text('Shop'), findsOneWidget);
    expect(find.text('Off'), findsOneWidget);
    await end(tester);
  });

  testWidgets('settings in Bangla, on a small phone', (tester) async {
    tester.view.physicalSize = const Size(360 * 2, 640 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await begin(tester);
    await app.set('bangla', true);
    await tester.pump();
    addTearDown(() => banglaOn = false);
    there.put('helper', 'h1', {'id': 'h1', 'name': 'Nova', 'job': 'Looks at orders and says what needs me today', 'words': 'x', 'face': 1});
    there.computers = [
      {'id': 'owner', 'name': 'A computer with quite a long name', 'kind': 'mac', 'on': true, 'files': true}
    ];
    await app.look();
    await settle(tester);
    for (final row in ['', 'day', 'h1', 'owner']) {
      await go(tester, row);
      expect(tester.takeException(), null, reason: row);
      await back(tester);
    }
    await tester.tap(find.byIcon(Icons.add));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    expect(find.text('কাজ বা রিমাইন্ডার'), findsOneWidget);
    expect(tester.takeException(), null);
    await app.ask('my password is blue42');
    await tester.pump();
    expect(app.store.chat(), isEmpty);
    await end(tester);
  });

  testWidgets('this phone works only after a good key and the switch, and unlinking ends it', (tester) async {
    tester.view.physicalSize = const Size(400, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final tried = <String>[];
    await begin(tester, think: (ai, key, words) async {
      tried.add('${ai.id} $key');
      return key.startsWith('bad') ? throw Plain('The AI does not accept its key.', key: true) : 'OK';
    });
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.tap(find.text('This phone works when my computers are off'));
    await settle(tester);
    await settle(tester);
    Switch first() => tester.widget<Switch>(find.byType(Switch).first);
    expect(first().onChanged, null, reason: 'no key yet');
    expect(find.textContaining('Autostart'), findsOneWidget, reason: 'the help of this maker');
    await tester.tap(find.text('Claude'));
    await settle(tester);
    for (final (key, kept) in [('too short', false), ('bad-key-of-sixteen', false), ('good-key-of-sixteen', true)]) {
      await tester.enterText(find.byType(TextField), key);
      await tester.pump();
      await tester.tap(find.text('Try it and keep it'));
      await settle(tester);
      expect(phone.keys.containsKey('work-key'), kept, reason: key);
      app.say('');
    }
    expect(tried, ['CLAUDE bad-key-of-sixteen', 'CLAUDE good-key-of-sixteen']);
    expect(app.store.settings.toString().contains('good-key'), false);
    // No notice, no work.
    phone.notices = false;
    await app.workOn(true);
    expect(phone.works['on'], false);
    expect(app.note, startsWith('Allow notices'));
    phone.notices = true;
    await tester.tap(find.byType(Switch).first);
    await settle(tester);
    expect(phone.works['on'], true);
    expect(phone.keys['work'], allOf(contains('"ai":"CLAUDE"'), contains('home.example'), isNot(contains('good-key'))));
    await app.unlink();
    expect(phone.works['on'], false);
    expect(phone.worked.last, 'forget');
    expect(phone.keys.keys.where((one) => one.startsWith('work')), isEmpty);
    await end(tester);
    await tester.pump(const Duration(seconds: 6));
  });

  testWidgets('a daily job is kept in the cloud, moves with the clock, and goes', (tester) async {
    await begin(tester);
    await tester.tap(find.byIcon(Icons.add).first);
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.tap(find.text('A daily job'));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.tap(find.byType(FloatingActionButton));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.enterText(find.byType(TextField), 'my password is blue42');
    await tester.pump();
    await tester.tap(find.text('Save'));
    await settle(tester);
    expect(there.dailies, isEmpty);
    await tester.enterText(find.byType(TextField), 'research goat milk prices');
    await tester.pump();
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    final kept = there.dailies.values.single;
    expect((kept['what'], kept['kind'], kept['minute'], kept['on'], kept['offset']), ('research goat milk prices', 'research', 420, true, now.timeZoneOffset.inMinutes));
    expect(find.text('research goat milk prices'), findsOneWidget);
    // It was made in another place.
    kept['offset'] = 5;
    app.store.items['daily ${kept['id']}'] = {...kept};
    await app.look();
    expect(there.dailies.values.single['offset'], now.timeZoneOffset.inMinutes);
    await tester.tap(find.byType(Switch));
    await settle(tester);
    expect(there.dailies.values.single['on'], false);
    await tester.tap(find.text('research goat milk prices'));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.tap(find.text('Delete'));
    await settle(tester);
    expect(there.dailies, isEmpty);
    await end(tester);
  });
}
