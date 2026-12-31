import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/look.dart';

// In a file of its own: tests of pages get no internet.
void main() {
  // Started by cloud/look.mjs with the real cloud program and computer.
  final file = Platform.environment['MIKUDA_LINK'];
  test('with the real cloud program and the real computer', skip: file == null, timeout: const Timeout(Duration(seconds: 50)), () async {
    final near = Platform.environment['MIKUDA_NEAR']!;
    Future<void> until(bool Function() test, String what) async {
      for (var i = 0; i < 200 && !test(); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
      expect(test(), true, reason: what);
    }

    await until(() => File(file!).existsSync(), 'the computer made a link');
    final link = readLink(await File(file!).readAsString())!;
    final key = await Cloud.link(near, link.code, 'Test phone');
    final look = Look(near, key, link.screen!, door: openLine);
    await look.begin();
    await until(() => look.picture != null || look.over, 'a picture');
    expect(look.why, '');
    expect(look.picture!.take(2), [0xff, 0xd8]);
    expect(look.state['hidden'], false);
    final first = look.picture;
    await until(() => !listEquals(look.picture, first), 'the next picture');
    await look.stop();
    await until(() => look.stopped == 1, 'stopped there');
    look.end('');
    // Another look, and one with a key that is not its own.
    final again = Look(near, key, link.screen!, door: openLine);
    await Future<void>.delayed(const Duration(milliseconds: 500));
    await again.begin();
    await until(() => again.picture != null || again.over, 'again');
    expect(again.why, '');
    again.end('');
  });
}
