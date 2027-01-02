// Pictures of the pages to look at, made only when asked:
// PICTURES=/tmp/phone flutter test test/pictures_test.dart
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/app.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/screens.dart';
import 'package:mikuda_phone/words.dart';
import 'package:mikuda_phone/work_page.dart';

import 'app_test.dart' show PretendPhone;
import 'core_test.dart' show There, now;

void main() {
  final folder = Platform.environment['PICTURES'];
  for (final (name, light, bangla) in [('dark', false, false), ('light', true, true)]) {
    testWidgets('pictures, $name', skip: folder == null, (tester) async {
      await tester.runAsync(() async {
        Future<ByteData> font(String path) async => ByteData.sublistView(await File(path).readAsBytes());
        final sdk = Platform.environment['FLUTTER_ROOT']!;
        for (final (family, path) in [('Roboto', '$sdk/bin/cache/artifacts/material_fonts/Roboto-Regular.ttf'), ('MaterialIcons', '$sdk/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf'), ('Bangla', '/System/Library/Fonts/Supplemental/Bangla MN.ttc')]) {
          if (await File(path).exists()) {
            await (FontLoader(family)..addFont(font(path))).load();
          }
        }
      });
      tester.view.physicalSize = const Size(390 * 2, 800 * 2);
      tester.view.devicePixelRatio = 2;
      tester.platformDispatcher.platformBrightnessTestValue = light ? Brightness.light : Brightness.dark;
      addTearDown(tester.view.reset);
      addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
      addTearDown(() => banglaOn = false);
      final there = There(), phone = PretendPhone();
      final app = App(phone, clock: () => now, send: (method, url, key, body) async => url.path == '/link/use' ? Said(200, {'id': 'd1', 'key': 'k' * 64}) : there.send(method, url, key, body));
      there.items.clear();
      there.computers = [
        {'id': 'pc', 'name': 'Windows PC', 'kind': 'windows', 'on': true, 'files': true},
        {'id': 'mac', 'name': 'Mac', 'kind': 'mac', 'on': false}
      ];
      await app.open();
      await app.link('mikuda://link?u=https%3A%2F%2Fhome.example&c=${'a' * 32}&k=${'ab' * 32}');
      await app.look();
      app.note = '';
      app.store.settings['bangla'] = banglaOn = bangla;
      final at = now.millisecondsSinceEpoch;
      Map<String, dynamic> job(String id, String what, String result, int ago, {String helper = '', String to = '', String state = 'done'}) => {'id': id, 'kind': 'ask', 'what': what, 'helper': helper, 'for': to, 'state': state, 'result': result, 'why': '', 'at': at - ago * 60000, 'mine': true};
      app.store.items.addAll({
        'helper h0': {'id': 'h0', 'name': 'Orla', 'job': 'Checks new orders', 'face': 3},
        'helper h1': {'id': 'h1', 'name': 'Finn', 'job': 'Writes short posts for the shop', 'face': 4},
        'helper h2': {'id': 'h2', 'name': 'Dot', 'job': 'Looks up prices', 'face': 1},
        'job 1': job('1', 'What is a fair price for goat milk?', 'About 3 dollars a litre at a farm, and 5 in a shop.', 90),
        'job 2': job('2', 'Are there new orders?', '2 new orders came in the night. One has no phone number.', 20, helper: 'h0'),
        'job 3': job('3', 'Open my sales sheet', '', 5, state: 'going'),
        'wait w1': {'id': 'w1', 'state': 'waits', 'to': 'Rafi Khan', 'subject': 'The logo', 'words': 'Hi Rafi, the logo is ready.', 'mark': 'm', 'here': false},
      });
      app.store.here.add({'who': 'mikuda', 'text': t('It is in Downloads, Mikuda.'), 'file': 'invoice May.pdf', 'with': 'pc', 'at': at});
      await tester.pumpWidget(RepaintBoundary(child: Mikuda(app)));
      Future<void> shot(String what) async {
        await tester.runAsync(() async {
          for (final one in ['mikuda', 'face-0', 'face-1', 'face-2', 'face-3', 'face-4']) {
            await precacheImage(AssetImage('assets/$one.png'), tester.element(find.byType(Navigator).first));
          }
        });
        await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
        final box = tester.renderObject<RenderRepaintBoundary>(find.byType(RepaintBoundary).first);
        await tester.runAsync(() async {
          final data = await (await box.toImage(pixelRatio: 1)).toByteData(format: ui.ImageByteFormat.png);
          await File('$folder/$name-$what.png').writeAsBytes(data!.buffer.asUint8List());
        });
      }

      await shot('list');
      for (final (row, what) in [('', 'mikuda'), ('h0', 'helper'), ('pc', 'computer')]) {
        await tester.tap(find.byKey(ValueKey('row $row')));
        await shot(what);
        await tester.pageBack();
        await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
      }
      app.workSet = {'ai': 'CLAUDE', 'limit': 50};
      app.hasKey = light;
      phone.works.addAll({'on': light, 'runs': light, 'status': 'Ready for work.', 'asks': 3});
      await app.seeWork();
      app.store.items.addAll({
        'daily day-1': {'id': 'day-1', 'what': 'Research the price of goat milk, and say what changed', 'kind': 'research', 'minute': 420, 'on': true, 'from': 'x'},
        'daily day-2': {'id': 'day-2', 'what': 'A short post for the shop', 'kind': 'write', 'minute': 1080, 'on': false, 'from': 'x'},
      });
      for (final (open, what) in [(openWork, 'work'), (openDaily, 'daily')]) {
        open(tester.element(find.byType(ListView).first), app);
        await shot(what);
        await tester.pageBack();
        await tester.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
      }
      await tester.pumpWidget(const SizedBox());
      app.didChangeAppLifecycleState(AppLifecycleState.paused);
      app.dispose();
    });
  }
}
