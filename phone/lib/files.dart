// Files of the user's computers, on the phone. Everything is locked between
// the two with the key that came with the link, as the live screen is, so the
// cloud between cannot read it. In the same Wi-Fi it comes straight. What is
// shared, and whether it may be changed from here, is switched on there.
import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:cryptography/cryptography.dart';
import 'package:flutter/foundation.dart';

import 'look.dart';
import 'store.dart';

const piece = 512 * 1024;

/// The marks of what the phone says and hears, over the cloud and straight.
const askFar = 0x61, giveFar = 0x67, askNear = 0x41, giveNear = 0x47;
const broke = 'The line broke.';
const stoppedHere = 'Stopped.';

class Trouble implements Exception {
  Trouble(this.why);
  final String why;
}

/// One message: a word, or a piece of a file and where it begins.
typedef Message = ({Json? word, int at, Uint8List bytes});

class _Way {
  _Way(this.line, this.ours, this.theirs) {
    _hears = line.comes.listen((one) {
      _came.add(one);
      _wakes();
    }, onError: (_) => _end(), onDone: _end);
  }
  final Line line;
  Lock ours, theirs;
  final _came = Queue<Uint8List>();
  Completer<void>? _waits;
  late final StreamSubscription<void> _hears;
  bool over = false;

  void _wakes() {
    _waits?.complete();
    _waits = null;
  }

  void _end() {
    over = true;
    _wakes();
  }

  Future<void> say(Json word) async => line.send(await ours.close([0x4a, ...utf8.encode(jsonEncode(word))]));

  Future<void> give(int at, Uint8List bytes) async {
    final head = ByteData(9)
      ..setUint8(0, 0x44)
      ..setUint64(1, at);
    line.send(await ours.close(Uint8List.fromList([...head.buffer.asUint8List(), ...bytes])));
  }

  Future<Message> next(Duration wait) async {
    final until = DateTime.now().add(wait);
    while (_came.isEmpty) {
      final left = until.difference(DateTime.now());
      if (over || left <= Duration.zero) {
        throw Trouble(broke);
      }
      await (_waits ??= Completer()).future.timeout(left, onTimeout: () {});
    }
    final plain = await theirs.open(_came.removeFirst());
    if (plain == null || plain.isEmpty) {
      throw Trouble(broke);
    }
    if (plain[0] == 0x44 && plain.length >= 9) {
      return (word: null, at: ByteData.sublistView(plain, 1, 9).getUint64(0), bytes: Uint8List.sublistView(plain, 9));
    }
    final word = plain[0] == 0x4a ? jsonDecode(utf8.decode(Uint8List.sublistView(plain, 1))) : null;
    if (word is! Json) {
      throw Trouble(broke);
    }
    return (word: word, at: 0, bytes: Uint8List(0));
  }

  bool get waits => _came.isNotEmpty;

  void close() {
    unawaited(_hears.cancel());
    unawaited(line.close().catchError((_) {}));
    _end();
  }
}

String _hex(List<int> bytes) => bytes.map((one) => one.toRadixString(16).padLeft(2, '0')).join();
Future<String> _mark(String text) async => _hex((await Sha256().hash(utf8.encode(text))).bytes);

/// The name of a key, which the cloud may know.
Future<String> nameOf(String key) async => (await _mark(key)).substring(0, 16);

/// An errand to one computer, from hello to its end.
class Errand {
  Errand._(this._far, this._near, this.hello);
  final _Way _far;
  final _Way? _near;
  final Json hello;
  static const answers = Duration(seconds: 60);

  _Way get _way => _near ?? _far;
  bool get near => _near != null;
  bool get over => _far.over || _way.over;

  static Future<Errand> open(String address, String key, String lock, String to, {Door door = openLine, NearDoor nearDoor = openNear}) async {
    final any = Random.secure();
    final session = _hex(List.generate(16, (_) => any.nextInt(256)));
    final first = await _mark('mikuda files 1 $lock $session');
    final _Way far;
    try {
      far = _Way(await door(Uri.parse('$address/files?session=$session&to=$to&key=${await nameOf(lock)}'), key), Lock(first, session, askFar), Lock(first, session, giveFar));
    } catch (_) {
      throw Trouble('Your computer did not answer.');
    }
    try {
      // The computer looks every five seconds whether somebody asks.
      final here = (await far.next(const Duration(seconds: 25))).word;
      final fresh = here?['fresh'];
      if (here?['here'] != true || fresh is! String || fresh.length != 32) {
        throw Trouble(broke);
      }
      // Something new of each time, so an old errand cannot be played again.
      final bytes = [for (var at = 0; at < 64; at += 2) int.parse(first.substring(at, at + 2), radix: 16)];
      final mixed = _hex((await Sha256().hash([...ascii.encode('mikuda files fresh 1 '), ...bytes, ...ascii.encode(fresh)])).bytes);
      far.ours = Lock(mixed, session, askFar);
      far.theirs = Lock(mixed, session, giveFar);
      await far.say({'op': 'hello'});
      final hello = _said(await far.next(answers));
      return Errand._(far, await _straight(hello['door'], mixed, session, nearDoor), hello);
    } on Trouble catch (no) {
      far.close();
      throw no.why == broke ? Trouble('Your computer did not answer.') : no;
    } catch (_) {
      far.close();
      rethrow;
    }
  }

  static Future<_Way?> _straight(Object? address, String key, String session, NearDoor nearDoor) async {
    final place = address is String ? readNear(address) : null;
    if (place == null) {
      return null;
    }
    _Way? way;
    try {
      way = _Way(await nearDoor(place.$1, place.$2), Lock(key, session, askNear), Lock(key, session, giveNear));
      await way.say({'near': true});
      if ((await way.next(const Duration(seconds: 2))).word?['near'] == true) {
        return way;
      }
    } catch (_) {
      // It goes on over the cloud.
    }
    way?.close();
    return null;
  }

  static Json _said(Message message) {
    final word = message.word;
    if (word == null) {
      throw Trouble(broke);
    }
    final why = word['over'] ?? word['no'];
    if (why is String) {
      throw Trouble(why);
    }
    return word;
  }

  Future<Json> _answer() async {
    for (;;) {
      final said = _said(await _way.next(answers));
      if (said['still'] != true) {
        return said;
      }
    }
  }

  Future<Json> ask(Json word) async {
    await _way.say(word);
    return _answer();
  }

  DateTime _awake = DateTime.now();

  /// While all goes straight, the cloud's line is only kept awake.
  Future<void> _stay() async {
    if (_far.over) {
      throw Trouble(broke);
    }
    if (_near != null && DateTime.now().difference(_awake).inSeconds >= 20) {
      _awake = DateTime.now();
      await _far.say({'still': true});
    }
  }

  /// The rest of a file, from where `kept` ends.
  Future<void> take(String path, Kept kept, void Function() told, bool Function() stop) async {
    final about = await ask({'op': 'about', 'path': path});
    final size = about['size'] as int;
    if (kept.at > 0 && (kept.size != size || kept.time != about['time'])) {
      throw Trouble('The file changed meanwhile.');
    }
    kept
      ..size = size
      ..time = about['time']
      ..name = about['name'] as String;
    final said = await ask({'op': 'read', 'path': path, 'from': kept.at, 'size': size, 'time': kept.time});
    if (said['from'] != kept.at || said['size'] != size) {
      throw Trouble('The file changed meanwhile.');
    }
    for (;;) {
      if (stop()) {
        await _way.say({'enough': true});
        throw Trouble(stoppedHere);
      }
      await _stay();
      final came = await _way.next(answers);
      if (came.word == null) {
        if (came.at != kept.at || came.at + came.bytes.length > size) {
          throw Trouble('The file did not come over whole. Try again.');
        }
        await kept.add(came.bytes);
        told();
        await _way.say({'got': kept.at});
      } else if (_said(came)['end'] == size) {
        if (kept.at != size || await kept.sum() != came.word!['sum']) {
          throw Trouble('The file did not come over whole. Try again.');
        }
        return;
      }
    }
  }

  /// A file of the phone goes there. Gives the name it has there.
  Future<String> put(File file, String name, String tag, void Function(int done) told, bool Function() stop) async {
    final size = await file.length();
    final from = (await ask({'op': 'put', 'name': name, 'size': size, 'tag': tag}))['from'] as int;
    final reads = await file.open();
    try {
      final sum = Sha256().newHashSink();
      for (var at = 0; at < from;) {
        final some = await reads.read(min(piece, from - at));
        sum.add(some);
        at += some.length;
      }
      var at = from, got = from, ended = false;
      for (;;) {
        if (stop()) {
          await _way.say({'enough': true});
          throw Trouble(stoppedHere);
        }
        await _stay();
        if (at < size && at < got + 4 * piece) {
          final some = await reads.read(min(piece, size - at));
          if (some.isEmpty) {
            throw Trouble('The file changed meanwhile.');
          }
          sum.add(some);
          await _way.give(at, some);
          at += some.length;
          if (!_way.waits) {
            continue;
          }
        } else if (at == size && !ended) {
          ended = true;
          sum.close();
          await _way.say({'end': size, 'sum': _hex((await sum.hash()).bytes)});
        }
        final said = _said(await _way.next(answers));
        if (said['done'] is String) {
          return said['done'] as String;
        }
        got = max(got, said['got'] as int? ?? 0);
        told(got);
      }
    } finally {
      await reads.close();
    }
  }

  void close() {
    _near?.close();
    _far.close();
  }
}

/// What came of a file so far, so a broken line costs nothing.
class Kept {
  Kept(this.file);
  final File file;
  String name = '';
  int size = 0, at = 0;
  Object? time;
  final _sum = Sha256().newHashSink();
  RandomAccessFile? _out;

  Future<void> add(Uint8List bytes) async {
    final out = _out ??= await file.open(mode: FileMode.writeOnly);
    await out.writeFrom(bytes);
    _sum.add(bytes);
    at += bytes.length;
  }

  Future<String> sum() async {
    final out = _out ??= await file.open(mode: FileMode.writeOnly);
    await out.close();
    _sum.close();
    return _hex((await _sum.hash()).bytes);
  }

  Future<void> forget() async {
    await _out?.close().catchError((_) {});
    if (await file.exists()) {
      await file.delete();
    }
  }
}

/// One file on its way, for the page.
class Going {
  Going(this.name, {required this.comes});
  String name;
  final bool comes;
  int done = 0, size = 0;
  bool over = false, stops = false;
  String why = '';
}

/// The page's view of one computer.
class Files extends ChangeNotifier {
  Files(this.address, this.key, this.lock, this.computer, {this.door = openLine, this.nearDoor = openNear});
  final String address, key, lock;
  final Json computer;
  final Door door;
  final NearDoor nearDoor;

  Errand? _line;
  DateTime _used = DateTime.now();
  bool busy = false, ended = false;
  String why = '';
  List<Json> all = const [];
  List<Json> roots = const [];
  String? path, up, word;
  bool more = false, full = false;
  final List<Going> going = [];

  void _tell() {
    if (!ended) {
      notifyListeners();
    }
  }

  Future<Errand> _reach() => Errand.open(address, key, lock, computer['id'] as String, door: door, nearDoor: nearDoor);

  Future<Json> _ask(Json what, {bool again = true}) async {
    final old = _line;
    if (old != null && (old.over || DateTime.now().difference(_used).inSeconds > 80)) {
      old.close();
      _line = null;
    }
    final fresh = _line == null;
    final line = _line ??= await _reach();
    roots = ((line.hello['roots'] as List?) ?? const []).cast<Json>();
    full = line.hello['full'] == true;
    _used = DateTime.now();
    try {
      return what['op'] == 'hello' ? line.hello : await line.ask(what);
    } on Trouble catch (no) {
      if (no.why != broke) {
        rethrow;
      }
      line.close();
      _line = null;
      if (fresh || !again) {
        rethrow;
      }
      return _ask(what, again: false);
    }
  }

  Future<bool> _try(Future<void> Function() what) async {
    if (busy) {
      return false;
    }
    busy = true;
    why = '';
    _tell();
    try {
      await what();
      return true;
    } on Trouble catch (no) {
      why = no.why;
    } catch (_) {
      why = 'It did not work.';
    } finally {
      busy = false;
      if (ended) {
        _line?.close();
      }
      _tell();
    }
    return false;
  }

  Future<void> start() => _try(() async {
        await _ask({'op': 'hello'});
        all = [for (final one in roots) {...one, 'folder': true}];
        path = up = word = null;
        more = false;
      });

  Future<void> go(String to) => _try(() async {
        final said = await _ask({'op': 'list', 'path': to});
        all = (said['all'] as List).cast<Json>();
        path = said['path'] as String;
        up = said['up'] as String?;
        more = said['more'] == true;
        word = null;
      });

  Future<void> find(String what) => _try(() async {
        final said = await _ask({'op': 'find', 'what': what});
        all = (said['all'] as List).cast<Json>();
        word = what;
        more = false;
      });

  /// Rename, delete into the bin, or open there. Never said twice.
  Future<void> change(Json what) async {
    if (await _try(() => _ask(what, again: false))) {
      final (at, looked) = (path, word);
      await (looked != null ? find(looked) : at != null ? go(at) : start());
    }
  }

  /// `save` puts it where the user finds it, and gives its name there.
  Future<String?> bring(Json file, Directory room, Future<String> Function(File file, String name) save) async {
    final one = Going(file['name'] as String, comes: true)..size = file['size'] as int? ?? 0;
    final kept = Kept(File('${room.path}/bring-${DateTime.now().microsecondsSinceEpoch}'));
    final name = await _errand(one, (line) async {
      await line.take(file['path'] as String, kept, () {
        one
          ..done = kept.at
          ..size = kept.size;
        _tell();
      }, () => one.stops);
      return save(kept.file, kept.name);
    });
    await kept.forget();
    return name;
  }

  Future<String?> send(File file, String name) async {
    final one = Going(name, comes: false)..size = await file.length();
    final tag = _hex(List.generate(16, (_) => Random.secure().nextInt(256)));
    return _errand(
        one,
        (line) => line.put(file, name, tag, (done) {
              one.done = done;
              _tell();
            }, () => one.stops));
  }

  Future<String?> _errand(Going one, Future<String> Function(Errand line) what) async {
    going.insert(0, one);
    _tell();
    String? name;
    for (var tried = 0; tried < 6; tried++) {
      Errand? line;
      try {
        line = await _reach();
        name = one.name = await what(line);
        one.why = '';
        break;
      } on Trouble catch (no) {
        one.why = no.why;
        final again = no.why == broke || (tried > 0 && no.why == 'Your computer did not answer.');
        if (!again || one.stops || ended) {
          break;
        }
        // It goes on where it stopped.
        await Future<void>.delayed(Duration(seconds: 1 + tried));
      } catch (_) {
        one.why = 'It did not work.';
        break;
      } finally {
        line?.close();
      }
    }
    one.over = true;
    _tell();
    return name;
  }

  /// The app went away: what was on the page needs the user's face, finger
  /// or code again. A file on its way goes on.
  bool locked = false;
  void shut() {
    locked = true;
    _tell();
  }

  void open() {
    locked = false;
    _tell();
  }

  void end() {
    ended = true;
    for (final one in going) {
      one.stops = true;
    }
    if (!busy) {
      _line?.close();
    }
  }
}
