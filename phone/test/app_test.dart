import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/app.dart';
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

  Future<void> begin(WidgetTester tester, {bool linked = true}) async {
    there = There();
    phone = PretendPhone();
    app = App(phone, send: there.send, clock: () => now);
    await app.open();
    if (linked) {
      final link = 'mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}';
      there.items.clear();
      app = App(phone, clock: () => now, send: (method, url, key, body) async => url.path == '/link/use' ? Said(200, {'id': 'd1', 'key': 'k' * 64}) : there.send(method, url, key, body));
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

  // The look comes back every some seconds: ended before a test ends.
  Future<void> end(WidgetTester tester) async {
    await tester.pumpWidget(const SizedBox());
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
  }

  testWidgets('with no cloud it keeps tasks and rings', (tester) async {
    await begin(tester, linked: false);
    expect(find.text('Not linked'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'remind me to call Rafi at 5 pm');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.arrow_upward));
    await settle(tester);
    expect(find.text('Today, 5:00 PM: call Rafi'), findsOneWidget);
    expect(phone.alarms.single.what, 'call Rafi');
    await tester.tap(find.text('My day'));
    await settle(tester);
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
    await tester.tap(find.byIcon(Icons.mic_none));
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
    await tester.tap(find.text('My day'));
    await settle(tester);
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
    await tester.tap(find.text('Helpers'));
    await settle(tester);
    await tester.tap(find.text('Nova'));
    await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
    await tester.enterText(find.byType(TextField), 'any orders?');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.arrow_upward));
    await settle(tester);
    expect(there.items.values.singleWhere((one) => one['kind'] == 'job')['data']['helper'], 'h1');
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

    await ask('open my mail', 'Shop');
    expect(job('open my mail')['for'], 'b2');
    await ask('open the door on my mac');
    expect(job('open the door on my mac')['for'], 'owner');
    await ask('open a page');
    expect(job('open a page')['for'], null, reason: 'the choice was for one job');
    await tester.tap(find.text('Settings'));
    await settle(tester);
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
    for (final page in ['আমার দিন', 'সহকারী', 'সেটিংস', 'চ্যাট']) {
      await tester.tap(find.descendant(of: find.byType(NavigationBar), matching: find.text(page)));
      await settle(tester);
      expect(tester.takeException(), null, reason: page);
    }
    await app.ask('my password is blue42');
    await tester.pump();
    expect(app.store.chat(), isEmpty);
    await end(tester);
  });
}
