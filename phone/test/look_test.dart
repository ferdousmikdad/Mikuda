import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/app.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/look.dart';
import 'package:mikuda_phone/pad.dart';
import 'package:mikuda_phone/screens.dart';

import 'app_test.dart' show PretendPhone;
import 'core_test.dart' show There, now;

final secretKey = 'ab' * 32;

/// The new word of the computer in each look.
final freshWord = 'f0' * 16;
// A picture of one dot.
final dot = base64Decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==');

/// The computer's side, in memory.
class Pc implements Line {
  Pc(Uri url, {String? key, bool near = false}) : session = url.queryParameters['session']! {
    ours = Lock(key ?? secretKey, session, near ? nearPc : fromPc);
    theirs = Lock(key ?? secretKey, session, near ? nearPhone : fromPhone);
  }
  final String session;
  late Lock ours, theirs;
  final _out = StreamController<Uint8List>();
  final List<Map<String, dynamic>> heard = [];
  bool closed = false;
  @override
  String why = '';
  @override
  Stream<Uint8List> get comes => _out.stream;
  Future<void> _last = Future.value();
  @override
  void send(Uint8List message) => _last = _last.then((_) async => heard.add(jsonDecode(utf8.decode((await theirs.open(message))!)) as Map<String, dynamic>));
  @override
  Future<void> close() async => closed = true;

  Future<void> says(String kind, List<int> body) async => _out.add(await ours.close([kind.codeUnitAt(0), ...body]));
  Future<void> word(Map<String, dynamic> word) async {
    final here = word['here'] == true;
    final key = here ? await freshKey(secretKey, freshWord) : '';
    await says('J', utf8.encode(jsonEncode({...word, if (here) 'fresh': freshWord})));
    if (here) {
      ours = Lock(key, session, ours.from);
      theirs = Lock(key, session, theirs.from);
    }
  }

  void raw(List<int> bytes) => _out.add(Uint8List.fromList(bytes));
}

void main() {
  test('a locked word opens once and only where it belongs', () async {
    final session = '09' * 16;
    final ours = Lock(secretKey, session, fromPc);
    final one = await ours.close(utf8.encode('one'));
    final theirs = Lock(secretKey, session, fromPc);
    expect(utf8.decode((await theirs.open(one))!), 'one');
    expect(await theirs.open(one), null, reason: 'played again');
    final two = await ours.close(utf8.encode('two'));
    for (final other in [Lock(secretKey, session, fromPhone), Lock(secretKey, '01' * 16, fromPc), Lock('cd' * 32, session, fromPc)]) {
      expect(await other.open(two), null);
    }
    expect(await theirs.open(Uint8List.fromList([...two.take(two.length - 1), two.last ^ 1])), null);
    expect(utf8.decode((await theirs.open(two))!), 'two');
    expect(await theirs.open(Uint8List(3)), null);
  });

  test('pictures come one by one, and what is not ours ends it', () async {
    late Pc pc;
    final look = Look('https://home.example', 'k', secretKey, door: (url, key) async => pc = Pc(url));
    await look.begin();
    Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 60));
    await pc.word({'here': true});
    await settle();
    expect(pc.heard, [
      {'hello': true, 'parts': true}
    ]);
    expect(look.live, false);
    await pc.word({'screens': 2, 'at': 1, 'hidden': false, 'works': true});
    await pc.says('P', dot);
    await settle();
    expect(look.board.image!.width, 1);
    expect(look.shown, 2);
    expect(pc.heard.last, {'seen': 2});
    await look.next();
    await look.stop();
    await settle();
    expect(pc.heard.sublist(pc.heard.length - 2), [
      {'screen': 0},
      {'stop': true}
    ]);
    await pc.word({'stopped': true});
    await pc.word({'screens': 2, 'at': 0, 'hidden': true, 'private': true});
    await settle();
    expect(look.stopped, 1);
    expect(look.board.image, null, reason: 'nothing old stays under a private window');
    pc.raw(List.filled(80, 1));
    await settle();
    expect(look.over, true);
    expect(pc.closed, true);
  });

  testWidgets('it needs the switch there, the lock of the phone, and leaves nothing', (tester) async {
    tester.view.physicalSize = const Size(400 * 2, 800 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    final there = There();
    final phone = PretendPhone();
    Pc? pc;
    var shows = false;
    final app = App(phone, clock: () => now, door: (url, key) async => pc = Pc(url), send: (method, url, key, body) async {
      if (url.path == '/link/use') {
        expect(jsonEncode(body).contains(secretKey), false, reason: 'the cloud never gets this key');
        return Said(200, {'id': 'd1', 'key': 'k' * 64});
      }
      if (url.path == '/now') {
        return Said(200, {'pc': true, 'screen': shows, 'asks': 1, 'limit': 100});
      }
      return there.send(method, url, key, body);
    });
    await app.open();
    expect(await app.link('mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}&k=$secretKey'), true);
    app.note = '';
    addTearDown(app.dispose);
    await tester.pumpWidget(Mikuda(app));
    Future<void> settle() async {
      for (var i = 0; i < 12; i++) {
        await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 10)));
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    Future<void> press() async {
      if (find.text('See it').evaluate().isEmpty) {
        await tester.tap(find.byKey(const ValueKey('row pc')));
        await settle();
      }
      await tester.tap(find.text('See it'));
      await settle();
    }

    await press();
    expect(find.textContaining('Switch it on at your computer first'), findsOneWidget);
    shows = true;
    phone.lock = false;
    await press();
    expect(pc, null);
    phone.lock = true;
    await press();
    expect(find.text('Asking your computer'), findsOneWidget);
    await tester.runAsync(() => pc!.word({'here': true}));
    await tester.runAsync(() => pc!.word({'screens': 1, 'at': 0, 'hidden': false, 'works': false}));
    await tester.runAsync(() => pc!.says('P', dot));
    await settle();
    expect(find.text('Live'), findsOneWidget);
    expect(find.byType(Pad), findsOneWidget);
    await tester.tap(find.byTooltip('Stop Mikuda'));
    await settle();
    expect(pc!.heard.last, {'stop': true});
    // What is asked here goes to the computer. The note before is gone.
    await tester.pump(const Duration(seconds: 5));
    await tester.pump(const Duration(seconds: 1));
    await tester.enterText(find.byType(TextField), 'open my notes');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.arrow_upward));
    await settle();
    expect(there.items.values.singleWhere((one) => one['kind'] == 'job')['data']['kind'], 'pc');
    // The app goes to the back: it ends, and the picture is gone.
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
    await settle();
    expect(pc!.closed, true);
    expect(app.looking!.board.image, null);
    expect(find.byType(Pad), findsNothing);
    await tester.pumpWidget(const SizedBox());
    app.didChangeAppLifecycleState(AppLifecycleState.paused);
  });
}
