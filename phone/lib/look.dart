// The live screen of the computer. Each picture was locked there with the key
// that came with the link, so the cloud between cannot read it. Nothing of it
// is kept on the phone. The phone can look and say stop, and no more.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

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

/// One look, from asking to its end.
class Look extends ChangeNotifier {
  Look(this.address, this.key, this.screenKey, {required this.door}) : session = List.generate(32, (_) => Random.secure().nextInt(16).toRadixString(16)).join();
  final String address;
  final String key;
  final String screenKey;
  final String session;
  final Door door;

  late final _ours = Lock(screenKey, session, fromPhone);
  late final _theirs = Lock(screenKey, session, fromPc);
  Line? _line;
  StreamSubscription<void>? _hears;
  Timer? _quiet;

  Uint8List? picture;
  Json state = {};
  bool live = false;
  bool over = false;

  /// Why it ended, in words for the user.
  String why = '';

  /// The computer said that it stopped, so many times.
  int stopped = 0;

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
      _line = line;
      // One after the other: each has its number.
      _hears = line.comes.asyncMap(_came).listen((_) {}, onError: (_) => end('The line broke.'), onDone: () => end(line.why.isEmpty ? 'The line broke.' : line.why));
    } catch (_) {
      end('Your computer did not answer.');
    }
  }

  Future<void> _came(Uint8List message) async {
    if (over) {
      return;
    }
    final plain = await _theirs.open(message);
    if (over) {
      return;
    }
    if (plain == null || plain.isEmpty) {
      return end('What came could not be opened. Link this phone again.');
    }
    _wait(15, 'The line broke.');
    final body = Uint8List.sublistView(plain, 1);
    if (plain[0] == 0x50) {
      picture = body;
      live = true;
    } else {
      final Json word;
      try {
        word = jsonDecode(utf8.decode(body)) as Json;
      } catch (_) {
        return end('What came could not be opened. Link this phone again.');
      }
      if (word['here'] == true) {
        return _say({'hello': true});
      }
      if (word['over'] is String) {
        return end(word['over'] as String);
      }
      if (word['stopped'] == true) {
        stopped++;
      } else {
        state = word;
        live = true;
        if (word['hidden'] == true) {
          picture = null;
        }
      }
    }
    notifyListeners();
    // The next one comes when this one is here, so a slow line never piles up.
    await _say({'seen': _theirs.last});
  }

  Future<void> _last = Future.value();
  Future<void> _say(Json word) => _last = _last.then((_) async {
        final locked = await _ours.close(utf8.encode(jsonEncode(word)));
        if (!over) {
          _line?.send(locked);
        }
      }).catchError((_) => end('The line broke.'));

  /// Stops all that Mikuda does on the computer now.
  Future<void> stop() => _say({'stop': true});

  Future<void> next() {
    final screens = state['screens'] as int? ?? 1;
    return _say({'screen': ((state['at'] as int? ?? 0) + 1) % max(1, screens)});
  }

  void end(String why) {
    if (over) {
      return;
    }
    over = true;
    live = false;
    this.why = why;
    picture = null;
    _quiet?.cancel();
    unawaited(_hears?.cancel());
    unawaited(_line?.close().catchError((_) {}));
    notifyListeners();
  }
}
