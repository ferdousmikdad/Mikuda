import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/cloud.dart';
import 'package:mikuda_phone/files.dart';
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
    await until(() => look.board.image != null || look.over, 'a picture');
    expect(look.why, '');
    expect(look.state['hidden'], false);
    // The computer lives in this same network: the phone goes straight.
    await until(() => look.near, 'the straight line');
    final first = look.pictures;
    await until(() => look.pictures > first + 1, 'the next pictures');
    // The finger moves the mouse there.
    expect(look.may, true);
    await look.control(true);
    await until(() => look.controls, 'control');
    look.tap(const Offset(0.25, 0.5));
    await until(() => look.pointer?.dx == 0.25, 'the pointer went there');
    // It types, and somebody at the computer takes it back.
    look.type('হ্যালো Mikuda');
    await until(() => !look.controls, 'a real hand');
    expect(look.told, startsWith('Somebody uses'));
    look.tap(const Offset(0.75, 0.5));
    await look.stop();
    await until(() => look.stopped == 1, 'stopped there');
    look.end('');
    // Another look, and one with a key that is not its own.
    final again = Look(near, key, link.screen!, door: openLine);
    await Future<void>.delayed(const Duration(milliseconds: 500));
    await again.begin();
    await until(() => again.board.image != null || again.over, 'again');
    expect(again.why, '');
    again.end('');
    // Its files: looked at, brought here, and one sent there.
    final name = Platform.environment['MIKUDA_ROOM']!;
    final files = Files(near, key, link.screen!, {'id': 'owner', 'name': 'PC'});
    await files.start();
    expect(files.why, '');
    final work = files.roots.single['path'] as String;
    await files.go(work);
    expect(files.all.map((one) => one['name']), ['Deep', 'film.mp4']);
    await files.find('film');
    final kept = File('$name/brought');
    final room = await Directory('$name/room').create();
    expect(await files.bring(files.all.single, room, (file, name) async => (await file.copy(kept.path)).path), kept.path);
    expect(files.going.first.why, '');
    final film = await File('$work/film.mp4').readAsBytes();
    expect(listEquals(await kept.readAsBytes(), film), true);
    expect(room.listSync(), isEmpty);
    final photo = await File('$name/photo').writeAsBytes(film.sublist(0, 700000));
    expect(await files.send(photo, 'photo.jpg'), 'photo.jpg');
    await files.go('$work/../other');
    expect(files.why, 'That is not shared there.');
    await files.change({'op': 'bin', 'path': '$work/film.mp4'});
    expect(files.why, 'Full control is off there.');
    files.end();
  });
}
