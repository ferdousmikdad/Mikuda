// The live screen of the computer. Each picture was locked there with the key
// that came with the link, so the cloud between cannot read it. Nothing of it
// is kept on the phone. When the user allowed it there, the finger is the
// computer's mouse and keyboard too: the computer checks each touch and may
// take it all away at any moment. In the same Wi-Fi the phone goes straight to
// the computer, with everything locked just the same.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data' show BytesBuilder;
import 'dart:ui' as ui;
import 'dart:ui' show Offset;

import 'package:cryptography/cryptography.dart';
import 'package:flutter/foundation.dart';

import 'store.dart';

/// An open line, for bytes only.
abstract class Line {
  Stream<Uint8List> get comes;
  void send(Uint8List message);

  /// Why the other side closed it, when it said so.
  String get why;
  Future<void> close();
}

typedef Door = Future<Line> Function(Uri url, String key);

class _Socket implements Line {
  _Socket(this.socket);
  final WebSocket socket;
  String _said = '';

  /// Locked words are bytes. Plain ones are the cloud's: why it is over.
  @override
  Stream<Uint8List> get comes => socket.takeWhile((one) {
        if (one is String) {
          _said = one;
        }
        return one is! String;
      }).map((one) => Uint8List.fromList(one as List<int>));
  @override
  void send(Uint8List message) => socket.add(message);
  @override
  String get why => _said.isNotEmpty ? _said : socket.closeReason ?? '';
  @override
  Future<void> close() async => socket.close();
}

/// Only a safe line, except to this computer in the tests.
Future<Line> openLine(Uri url, String key) async {
  final near = url.scheme == 'http' && url.host == '127.0.0.1';
  if (url.scheme != 'https' && !near) {
    throw const SocketException('not safe');
  }
  return _Socket(await WebSocket.connect(url.replace(scheme: near ? 'ws' : 'wss').toString(), headers: {'authorization': 'Bearer $key'}, compression: CompressionOptions.compressionOff).timeout(const Duration(seconds: 15)));
}

typedef NearDoor = Future<Line> Function(String host, int port);

/// Straight to the computer: four bytes say how long a message is.
class _Near implements Line {
  _Near(this.socket);
  final Socket socket;
  @override
  Stream<Uint8List> get comes async* {
    var got = BytesBuilder();
    await for (final some in socket) {
      got.add(some);
      var all = got.takeBytes();
      while (all.length >= 4) {
        final long = ByteData.sublistView(all, 0, 4).getUint32(0);
        if (long > 1000000) {
          return;
        }
        if (all.length < 4 + long) {
          break;
        }
        yield Uint8List.fromList(Uint8List.sublistView(all, 4, 4 + long));
        all = Uint8List.sublistView(all, 4 + long);
      }
      got = BytesBuilder()..add(all);
    }
  }

  @override
  void send(Uint8List message) => socket.add([...(ByteData(4)..setUint32(0, message.length)).buffer.asUint8List(), ...message]);
  @override
  String get why => '';
  @override
  Future<void> close() async => socket.destroy();
}

Future<Line> openNear(String host, int port) async {
  final socket = await Socket.connect(host, port, timeout: const Duration(seconds: 2));
  socket.setOption(SocketOption.tcpNoDelay, true);
  unawaited(socket.done.catchError((_) {}));
  return _Near(socket);
}

/// The address of a computer in the same home network, and nothing else.
(String, int)? readNear(String address) {
  final parts = address.split(':');
  final own = parts.length == 2 ? InternetAddress.tryParse(parts[0]) : null;
  final port = int.tryParse(parts.last) ?? 0;
  if (own == null || own.type != InternetAddressType.IPv4 || port < 1 || port > 65535) {
    return null;
  }
  final [a, b, _, _] = own.rawAddress;
  final home = a == 10 || a == 127 || (a == 192 && b == 168) || (a == 172 && b >= 16 && b < 32);
  return home ? (own.address, port) : null;
}

Uint8List _bytes(String hex) => Uint8List.fromList([for (var at = 0; at < hex.length; at += 2) int.parse(hex.substring(at, at + 2), radix: 16)]);

/// One direction of one look, the same as `Lock` in src/cloud/screen.rs. A
/// message counts only in its own look, its own direction, and once.
class Lock {
  Lock(String key, String session, this.from)
      : _key = SecretKey(_bytes(key)),
        _session = _bytes(session);
  static final _cipher = Xchacha20.poly1305Aead();
  static final _any = Random.secure();
  final SecretKey _key;
  final Uint8List _session;
  final int from;
  int last = 0;

  Uint8List _number(int number) => (ByteData(8)..setUint64(0, number)).buffer.asUint8List();
  List<int> _about(int number) => [...ascii.encode('mikuda screen 1'), from, ..._session, ..._number(number)];

  Future<Uint8List> close(List<int> plain) async {
    final number = ++last;
    final once = List.generate(24, (_) => _any.nextInt(256));
    final box = await _cipher.encrypt(plain, secretKey: _key, nonce: once, aad: _about(number));
    return Uint8List.fromList([..._number(number), ...once, ...box.cipherText, ...box.mac.bytes]);
  }

  /// Null when it is not ours, changed on the way, or came before.
  Future<Uint8List?> open(Uint8List message) async {
    if (message.length < 8 + 24 + 16) {
      return null;
    }
    final number = ByteData.sublistView(message, 0, 8).getUint64(0);
    if (number <= last) {
      return null;
    }
    final end = message.length - 16;
    try {
      final plain = await _cipher.decrypt(SecretBox(Uint8List.sublistView(message, 32, end), nonce: Uint8List.sublistView(message, 8, 32), mac: Mac(Uint8List.sublistView(message, end))), secretKey: _key, aad: _about(number));
      last = number;
      return plain is Uint8List ? plain : Uint8List.fromList(plain);
    } on SecretBoxAuthenticationError {
      return null;
    }
  }
}

const fromPc = 0x63, fromPhone = 0x70;

/// The same two, straight. Each way counts its own messages.
const nearPc = 0x43, nearPhone = 0x50;

/// The key of one look: the computer puts a new word into it each time, so an
/// old look played again opens nothing. The same as in src/cloud/screen.rs.
Future<String> freshKey(String key, String fresh) async {
  final about = [...ascii.encode('mikuda screen fresh 1 '), ..._bytes(key), ...ascii.encode(fresh)];
  return (await Sha256().hash(about)).bytes.map((one) => one.toRadixString(16).padLeft(2, '0')).join();
}

/// The picture, put together from what came.
class Board {
  ui.Image? image;

  Future<ui.Image> _open(Uint8List file) async {
    final codec = await ui.instantiateImageCodec(file);
    try {
      return (await codec.getNextFrame()).image;
    } finally {
      codec.dispose();
    }
  }

  void _put(ui.Image? fresh) {
    final old = image;
    image = fresh;
    old?.dispose();
  }

  Future<void> whole(Uint8List file) async => _put(await _open(file));

  /// For each part its place and size, how long its file is, and the file.
  Future<void> parts(Uint8List body) async {
    final under = image;
    if (under == null) {
      return;
    }
    final recorder = ui.PictureRecorder();
    final canvas = ui.Canvas(recorder)..drawImage(under, Offset.zero, ui.Paint());
    final data = ByteData.sublistView(body);
    for (var at = 0; at + 12 <= body.length;) {
      final end = at + 12 + data.getUint32(at + 8);
      if (end > body.length) {
        throw const FormatException();
      }
      final part = await _open(Uint8List.sublistView(body, at + 12, end));
      canvas.drawImage(part, Offset(data.getUint16(at).toDouble(), data.getUint16(at + 2).toDouble()), ui.Paint());
      part.dispose();
      at = end;
    }
    final drawn = recorder.endRecording();
    final fresh = drawn.toImageSync(under.width, under.height);
    drawn.dispose();
    _put(fresh);
  }

  void clear() => _put(null);
}

class _Way {
  _Way(this.line, String key, String session, this.from, this.to)
      : ours = Lock(key, session, to),
        theirs = Lock(key, session, from);
  final Line line;
  final int from, to;
  Lock ours, theirs;
  StreamSubscription<void>? hears;

  void close() {
    unawaited(hears?.cancel());
    unawaited(line.close().catchError((_) {}));
  }
}

/// One look, from asking to its end.
class Look extends ChangeNotifier {
  Look(this.address, this.key, this.screenKey, {required this.door, this.nearDoor = openNear}) : session = List.generate(32, (_) => Random.secure().nextInt(16).toRadixString(16)).join();
  final String address;
  final String key;
  final String screenKey;
  final String session;
  final Door door;
  final NearDoor nearDoor;

  _Way? _far, _near;

  /// From the first word of the computer on.
  String? _fresh;
  Timer? _quiet, _again;

  final board = Board();

  /// The number of the last picture, which each touch is about, and how many
  /// came.
  int shown = 0;
  int pictures = 0;
  Json state = {};
  bool live = false;
  bool over = false;

  /// Why it ended, in words for the user.
  String why = '';

  /// The computer said that it stopped, so many times.
  int stopped = 0;

  /// Why something was not done, or why control ended, and how many of these
  /// came.
  String told = '';
  int tells = 0;

  /// It had control once in this look.
  bool had = false;

  bool get near => _near != null;
  bool get may => state['may'] == true;
  bool get controls => live && state['control'] == true;

  /// The key for copy, paste and the like there.
  String get cmd => state['cmd'] as String? ?? 'ctrl';

  /// Where the pointer is there, from 0 to 1.
  Offset? get pointer => switch (state['pointer']) {
        [final num x, final num y] => Offset(x.toDouble(), y.toDouble()),
        _ => null,
      };

  /// The computer comes within some seconds. Later it says something every 5.
  void _wait(int seconds, String then) {
    _quiet?.cancel();
    _quiet = Timer(Duration(seconds: seconds), () => end(then));
  }

  Future<void> begin() async {
    _wait(30, 'Your computer did not answer.');
    try {
      final name = (await Sha256().hash(ascii.encode(screenKey))).bytes.take(8).map((one) => one.toRadixString(16).padLeft(2, '0')).join();
      final line = await door(Uri.parse('$address/screen?session=$session&key=$name'), key);
      if (over) {
        return unawaited(line.close());
      }
      final far = _far = _Way(line, screenKey, session, fromPc, fromPhone);
      // One after the other: each has its number.
      far.hears = line.comes.asyncMap((one) => _came(far, one)).listen((_) {}, onError: (_) => end('The line broke.'), onDone: () => end(line.why.isEmpty ? 'The line broke.' : line.why));
    } catch (_) {
      end('Your computer did not answer.');
    }
  }

  /// Both are in the same Wi-Fi, perhaps. If not, nothing changes.
  Future<void> _straight(String address) async {
    final place = readNear(address);
    final key = _fresh;
    if (place == null || _near != null || key == null) {
      return;
    }
    try {
      final line = await nearDoor(place.$1, place.$2);
      if (over || _near != null) {
        return unawaited(line.close());
      }
      final near = _Way(line, key, session, nearPc, nearPhone);
      void broke() {
        near.close();
        if (_near == near) {
          _near = null;
          if (!over) {
            notifyListeners();
            _again = Timer(const Duration(seconds: 3), () => _say({'door': true}));
          }
        }
      }

      near.hears = line.comes.asyncMap((one) => _came(near, one)).listen((_) {}, onError: (_) => broke(), onDone: broke);
      line.send(await near.ours.close(utf8.encode(jsonEncode({'hello': true, 'parts': true}))));
    } catch (_) {
      // It goes on over the cloud.
    }
  }

  static const _broken = 'What came could not be opened. Link this phone again.';

  Future<void> _came(_Way way, Uint8List message) async {
    if (over) {
      return;
    }
    final straight = way != _far;
    final plain = await way.theirs.open(message);
    if (over) {
      return;
    }
    if (plain == null || plain.isEmpty) {
      if (straight) {
        throw const FormatException();
      }
      return end(_broken);
    }
    if (straight && _near == null) {
      _near = way;
    }
    _wait(15, 'The line broke.');
    final body = Uint8List.sublistView(plain, 1);
    if (plain[0] == 0x4A) {
      final Json word;
      try {
        word = jsonDecode(utf8.decode(body)) as Json;
      } catch (_) {
        return end(_broken);
      }
      if (word['here'] == true) {
        if (_fresh != null) {
          return;
        }
        final said = word['fresh'];
        if (said is! String || said.length != 32) {
          return end('Mikuda on your computer is older. Update it there.');
        }
        final key = _fresh = await freshKey(screenKey, said);
        way.ours = Lock(key, session, way.to);
        way.theirs = Lock(key, session, way.from);
        return _say({'hello': true, 'parts': true});
      }
      if (word['over'] is String) {
        return end(word['over'] as String);
      }
      if (word['still'] == true) {
        return;
      }
      if (way != (_near ?? _far)) {
        return;
      }
      if (word['near'] is String) {
        unawaited(_straight(word['near'] as String));
      } else if (word['stopped'] == true) {
        stopped++;
      } else if ((word['no'] ?? word['lost']) case final String said) {
        told = said;
        tells++;
        if (word['lost'] != null) {
          state = {...state, 'control': false};
        }
      } else {
        state = word;
        live = true;
        had |= controls;
        if (word['hidden'] == true) {
          board.clear();
        }
      }
    } else {
      // What was still on its way over the cloud is older.
      if (way != (_near ?? _far)) {
        return;
      }
      try {
        await (plain[0] == 0x50 ? board.whole(body) : board.parts(body));
      } catch (_) {
        return end(_broken);
      }
      if (over) {
        return board.clear();
      }
      shown = way.theirs.last;
      pictures++;
      live = true;
    }
    notifyListeners();
    // The next one comes when this one is here, so a slow line never piles up.
    await _say({'seen': way.theirs.last});
  }

  Future<void> _last = Future.value();
  Future<void> _say(Json word) => _last = _last.then((_) async {
        final way = _near ?? _far;
        final locked = await way?.ours.close(utf8.encode(jsonEncode(word)));
        if (!over && locked != null) {
          way?.line.send(locked);
        }
      }).catchError((_) {
        if (_near == null) {
          end('The line broke.');
        }
      });

  /// Stops all that Mikuda does on the computer now.
  Future<void> stop() => _say({'stop': true});

  Future<void> next() {
    final screens = state['screens'] as int? ?? 1;
    return _say({'screen': ((state['at'] as int? ?? 0) + 1) % max(1, screens)});
  }

  // ---- The finger as mouse and keyboard ----

  Future<void> control(bool on) => _say({'control': on});

  static List<double> _part(Offset at) => [at.dx.clamp(0, 1), at.dy.clamp(0, 1)];

  /// About the picture the user looks at now: if it changed meanwhile, the
  /// computer does nothing.
  void _do(Json word) {
    if (controls) {
      unawaited(_say({...word, 'on': shown}));
    }
  }

  void tap(Offset at, {bool right = false}) => _do({'tap': _part(at), if (right) 'button': 'right'});
  void down(Offset at) => _do({'down': _part(at)});
  void move(Offset at) => _do({'move': _part(at)});
  void up(Offset at) => _do({'up': _part(at)});

  /// Up is positive.
  void scroll(int steps, Offset at) => _do({'scroll': steps, 'at': _part(at)});
  void press(String keys) => _do({'press': keys});

  /// Puts a private window in front there away.
  void away() => _do({'away': true});

  void type(String text) {
    final letters = text.runes.toList();
    for (var at = 0; at < letters.length; at += 200) {
      _do({'text': String.fromCharCodes(letters.sublist(at, min(at + 200, letters.length)))});
    }
  }

  void end(String why) {
    if (over) {
      return;
    }
    over = true;
    live = false;
    this.why = why;
    board.clear();
    _quiet?.cancel();
    _again?.cancel();
    _near?.close();
    _far?.close();
    notifyListeners();
  }
}
