import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/app.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/look.dart';
import 'package:mikuda_phone/look_page.dart';
import 'package:mikuda_phone/pad.dart';

import 'app_test.dart' show PretendPhone;
import 'core_test.dart' show There, now;
import 'look_test.dart' show Pc, dot, freshWord, secretKey;

List<int> part(int x, int y) => [0, x, 0, y, 0, 1, 0, 1, ...(ByteData(4)..setUint32(0, dot.length)).buffer.asUint8List(), ...dot];

void main() {
  test('the picture, its zoom and its places belong together', () {
    final place = Place()
      ..box = const Size(400, 800)
      ..picture = const Size(1600, 1000);
    expect(place.area, const Rect.fromLTWH(0, 275, 400, 250));
    expect(place.part(const Offset(100, 400)), const Offset(0.25, 0.5));
    expect(place.part(const Offset(100, 100)), null, reason: 'beside the picture');
    place.zoomTo(4, const Offset(100, 400));
    expect(place.area.width, 1600);
    expect((place.part(const Offset(100, 400))! - const Offset(0.25, 0.5)).distance < 0.001, true, reason: 'what is under the fingers stays');
    // It never leaves the box, and the pointer never leaves what is seen.
    place.by(const Offset(9000, 9000));
    expect(place.area.left, 0);
    place.follow(const Offset(1, 0.5));
    expect(place.at(const Offset(1, 0.5)).dx <= 400, true);
    place.zoomTo(0.1, Offset.zero);
    expect(place.zoom, 1);
    expect(place.shift, Offset.zero);
  });

  test('only an address of the home network is gone to', () {
    expect(readNear('192.168.0.7:5000'), ('192.168.0.7', 5000));
    expect(readNear('10.1.2.3:80'), ('10.1.2.3', 80));
    for (final bad in ['8.8.8.8:80', '172.32.0.1:80', 'home.example:80', '192.168.0.7', '192.168.0.7:0', '192.168.0.7:99999', '', '::1:80']) {
      expect(readNear(bad), null, reason: bad);
    }
  });

  test('it goes straight in the same Wi-Fi, and back over the cloud', () async {
    late Pc pc, near;
    var doors = 0;
    final look = Look('https://home.example', 'k', secretKey, door: (url, key) async => pc = Pc(url), nearDoor: (host, port) async {
      doors++;
      return near = Pc(Uri.parse('x:?session=${pc.session}'), key: await freshKey(secretKey, freshWord), near: true);
    });
    await look.begin();
    Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 60));
    await pc.word({'here': true});
    await pc.word({'near': '8.8.8.8:80'});
    await settle();
    expect(doors, 0);
    await pc.word({'near': '192.168.0.7:5000'});
    await settle();
    expect(near.heard, [
      {'hello': true, 'parts': true}
    ]);
    expect(look.near, false, reason: 'the other side has shown nothing yet');
    await near.word({'screens': 1, 'at': 0, 'hidden': false, 'may': true, 'control': true, 'cmd': 'cmd'});
    await near.says('P', dot);
    await settle();
    expect(look.near, true);
    // What is late over the cloud changes nothing now.
    await pc.word({'screens': 1, 'at': 0, 'hidden': true});
    await settle();
    expect(look.board.image, isNotNull);
    final before = pc.heard.length;
    look.press('esc');
    await near.says('R', part(0, 0));
    await settle();
    expect(near.heard[near.heard.length - 2], {'press': 'esc', 'on': 2});
    expect(look.shown, 3);
    expect(pc.heard.length, before);
    // Long words go in pieces, and no letter is cut in two.
    look.type('ক' * 250);
    await settle();
    expect([for (final one in near.heard) if (one['text'] != null) (one['text'] as String).length], [200, 50]);
    // The straight line breaks: the cloud's was there all the time.
    near.raw(List.filled(80, 1));
    await settle();
    expect(look.near, false);
    expect(look.over, false);
    await look.stop();
    await settle();
    expect(pc.heard.last, {'stop': true});
    look.end('');
    // Broken parts end it.
    expect(look.board.image, null);
  });

  testWidgets('fingers click, drag, scroll and type, only while it controls', (tester) async {
    tester.view.physicalSize = const Size(400 * 2, 800 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    final phone = PretendPhone();
    late Pc pc;
    var time = now;
    final app = App(phone, clock: () => time, door: (url, key) async => pc = Pc(url), send: (method, url, key, body) async => switch (url.path) {
          '/link/use' => Said(200, {'id': 'd1', 'key': 'k' * 64}),
          '/now' => Said(200, {'pc': true, 'screen': true, 'asks': 1, 'limit': 100}),
          _ => await There().send(method, url, key, body),
        });
    await app.open();
    await app.link('mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}&k=$secretKey');
    app.note = '';
    addTearDown(app.dispose);
    Future<void> settle() async {
      for (var i = 0; i < 6; i++) {
        await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 10)));
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    Future<void> says(Map<String, dynamic> word) async {
      await tester.runAsync(() => pc.word(word));
      await settle();
    }

    final state = {'screens': 1, 'at': 0, 'hidden': false, 'works': false, 'may': false, 'control': false, 'cmd': 'cmd', 'pointer': [0.5, 0.5]};
    await tester.runAsync(app.see);
    await tester.pumpWidget(MaterialApp(home: LookPage(app)));
    await says({'here': true});
    await says(state);
    await tester.runAsync(() => pc.says('P', dot));
    await settle();
    List<Map<String, dynamic>> did() => pc.heard.where((one) => one['seen'] == null && one['hello'] == null).toList();
    var middle = tester.getCenter(find.byType(Pad));
    // It only looks: no finger does anything.
    await tester.tapAt(middle);
    await tester.longPressAt(middle);
    await settle();
    expect(did(), isEmpty);
    // Not switched on there.
    await tester.tap(find.byTooltip('Control your computer'));
    await settle();
    expect(did(), isEmpty);
    expect(app.note, contains('Switch it on at your computer first'));
    // The lock of a moment ago is enough, later it is asked again.
    await says({...state, 'may': true});
    time = time.add(const Duration(minutes: 2));
    phone.lock = false;
    await tester.tap(find.byTooltip('Control your computer'));
    await settle();
    expect(did(), isEmpty);
    phone.lock = true;
    await tester.tap(find.byTooltip('Control your computer'));
    await settle();
    expect(did(), [
      {'control': true}
    ]);
    final steers = {...state, 'may': true, 'control': true};
    await says(steers);
    expect(find.text('You control it'), findsOneWidget);
    // The keys take other room than the line before.
    middle = tester.getCenter(find.byType(Pad));
    pc.heard.clear();
    await tester.tapAt(middle);
    await settle();
    expect(did(), [
      {'tap': [0.5, 0.5], 'on': look(app).shown}
    ]);
    pc.heard.clear();
    await tester.longPressAt(middle);
    await settle();
    expect(did().single['button'], 'right');
    pc.heard.clear();
    // Hold, then move.
    final drag = await tester.startGesture(middle);
    await tester.pump(const Duration(milliseconds: 500));
    await drag.moveBy(const Offset(40, 0));
    await tester.pump(const Duration(milliseconds: 60));
    await drag.moveBy(const Offset(40, 0));
    await tester.pump(const Duration(milliseconds: 60));
    await drag.up();
    await settle();
    expect(did().first['down'], [0.5, 0.5]);
    expect(did().last['up'][0] > 0.6, true);
    expect(did().any((one) => one['move'] != null), true);
    pc.heard.clear();
    // Two fingers down the glass: the page goes down, so the wheel goes up.
    final one = await tester.startGesture(middle - const Offset(30, 0), pointer: 11);
    final two = await tester.startGesture(middle + const Offset(30, 0), pointer: 12);
    for (var i = 0; i < 6; i++) {
      await one.moveBy(const Offset(0, 10));
      await two.moveBy(const Offset(0, 10));
    }
    await one.up();
    await two.up();
    await settle();
    expect(did(), isNotEmpty);
    expect(did().every((one) => (one['scroll'] as int) > 0), true, reason: '${did()}');
    pc.heard.clear();
    // Keys, and Bangla words.
    await tester.tap(find.text('Esc'));
    await tester.enterText(find.byType(TextField), 'আমার সোনার বাংলা');
    await tester.pump();
    await tester.tap(find.byTooltip('Type it there'));
    await settle();
    expect([for (final one in did()) one['press'] ?? one['text']], ['esc', 'আমার সোনার বাংলা']);
    expect(find.text('আমার সোনার বাংলা'), findsNothing);
    pc.heard.clear();
    // As a trackpad the finger moves the pointer, and a tap is where it is.
    await tester.tap(find.byTooltip('Use it as a trackpad'));
    await tester.pump();
    final slide = await tester.startGesture(middle + const Offset(0, 100));
    await slide.moveBy(const Offset(20, 0));
    await slide.moveBy(const Offset(20, 0));
    await tester.pump(const Duration(milliseconds: 100));
    await slide.up();
    await tester.tapAt(middle + const Offset(0, 120));
    await settle();
    final [x, y] = did().last['tap'] as List;
    expect(x > 0.5 && y == 0.5, true, reason: '${did()}');
    expect(did().first['move'], isNotNull);
    // Somebody sits down there.
    pc.heard.clear();
    await says({'lost': 'Somebody uses your computer, so your phone lets go.'});
    expect(find.text('Somebody uses your computer, so your phone lets go.'), findsOneWidget);
    expect(find.text('You control it'), findsNothing);
    await tester.tapAt(middle);
    await settle();
    expect(did(), isEmpty);
    // To have it again the user shows who they are again.
    phone.lock = false;
    await tester.tap(find.byTooltip('Control your computer'));
    await settle();
    expect(did(), isEmpty);
    // A private window in front, while it controls.
    await says({...steers, 'hidden': true, 'private': true});
    await tester.tap(find.text('Put that window away'));
    await settle();
    expect(did().single['away'], true);
    app.looking!.end('');
    await tester.pumpWidget(const SizedBox());
    await tester.pump(const Duration(seconds: 5));
  });
}

Look look(App app) => app.looking!;
