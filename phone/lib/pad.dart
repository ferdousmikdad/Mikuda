// The picture of the computer under the user's fingers. While the phone
// controls: a tap clicks, a hold is the right button, hold and move drags, two
// fingers scroll. As a trackpad the finger moves the pointer instead.
import 'dart:async';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'look.dart';

/// Where the picture is in its box, and how big.
class Place {
  Size box = Size.zero;
  Size picture = const Size(16, 10);
  double zoom = 1;
  Offset shift = Offset.zero;

  Rect get area {
    final fit = min(box.width / picture.width, box.height / picture.height) * zoom;
    return Rect.fromCenter(center: box.center(shift), width: picture.width * fit, height: picture.height * fit);
  }

  /// The part of the picture at a place, from 0 to 1. Null beside it.
  Offset? part(Offset at) {
    final area = this.area;
    return area.contains(at) ? Offset((at.dx - area.left) / area.width, (at.dy - area.top) / area.height) : null;
  }

  Offset at(Offset part) => area.topLeft + Offset(part.dx * area.width, part.dy * area.height);

  /// The picture never leaves the box.
  void _stay() {
    final area = this.area;
    double side(double shift, double room) => room <= 0 ? 0 : shift.clamp(-room, room);
    shift = Offset(side(shift.dx, (area.width - box.width) / 2), side(shift.dy, (area.height - box.height) / 2));
  }

  void by(Offset step) {
    shift += step;
    _stay();
  }

  /// What is under the fingers stays there.
  void zoomTo(double to, Offset around) {
    final under = part(around);
    zoom = to.clamp(1, 6);
    if (under != null) {
      shift += around - at(under);
    }
    _stay();
  }

  /// The pointer never leaves what can be seen.
  void follow(Offset part) {
    final place = at(part);
    final edge = Offset(min(48, box.width / 4), min(48, box.height / 4));
    final inside = Offset(place.dx.clamp(edge.dx, box.width - edge.dx), place.dy.clamp(edge.dy, box.height - edge.dy));
    by(inside - place);
  }
}

enum _Does { nothing, maybe, holds, drags, slides, two, zooms, scrolls, over }

class Pad extends StatefulWidget {
  const Pad(this.look, {required this.trackpad, super.key});
  final Look look;
  final bool trackpad;
  @override
  State<Pad> createState() => _PadState();
}

class _PadState extends State<Pad> {
  static const slop = 10.0, line = 24.0;
  static const hold = Duration(milliseconds: 450), every = Duration(milliseconds: 40);

  final place = Place();
  final fingers = <int, Offset>{};
  _Does does = _Does.nothing;
  Offset began = Offset.zero;
  Timer? _hold, _moves, _still;
  double _apart = 1, _zoom = 1, _left = 0;
  Offset _middle = Offset.zero;

  /// Our own pointer: it is where the finger brought it, before the computer
  /// says so.
  Offset? pointer;
  DateTime _moved = DateTime(2000);
  Offset? _goes;

  /// The last tap, for a double click at the very same place.
  (DateTime, Offset)? _tapped;

  Look get look => widget.look;
  bool get steers => look.controls;

  @override
  void dispose() {
    _hold?.cancel();
    _moves?.cancel();
    _still?.cancel();
    super.dispose();
  }

  Offset get _now => pointer ?? look.pointer ?? const Offset(0.5, 0.5);

  /// Many small moves are one, and the last one always goes.
  void _move(Offset part) {
    _goes = part;
    _moves ??= Timer.periodic(every, (timer) {
      final goes = _goes;
      _goes = null;
      if (goes == null) {
        timer.cancel();
        _moves = null;
      } else {
        look.move(goes);
      }
    });
  }

  void _down(PointerDownEvent event) {
    fingers[event.pointer] = event.localPosition;
    if (fingers.length == 1) {
      does = _Does.maybe;
      began = event.localPosition;
      _hold = Timer(hold, () {
        if (does == _Does.maybe && steers) {
          does = _Does.holds;
          HapticFeedback.mediumImpact();
        }
      });
    } else if (fingers.length == 2 && does != _Does.drags) {
      _hold?.cancel();
      does = _Does.two;
      final [a, b] = fingers.values.toList();
      _apart = max(1, (a - b).distance);
      _zoom = place.zoom;
      _middle = (a + b) / 2;
      _left = 0;
    }
  }

  void _moveTo(PointerMoveEvent event) {
    if (!fingers.containsKey(event.pointer)) {
      return;
    }
    fingers[event.pointer] = event.localPosition;
    if (does.index >= _Does.two.index) {
      return _both();
    }
    final far = (event.localPosition - began).distance > slop;
    if (far && does == _Does.maybe) {
      _hold?.cancel();
      does = _Does.slides;
    } else if (far && does == _Does.holds) {
      final from = widget.trackpad ? _now : place.part(began);
      if (from == null) {
        does = _Does.over;
        return;
      }
      does = _Does.drags;
      look.down(from);
      // The computer lets go when it hears nothing for two seconds.
      _still = Timer.periodic(const Duration(milliseconds: 500), (_) => look.move(widget.trackpad ? _now : place.part(fingers.values.firstOrNull ?? began) ?? from));
    }
    if (does != _Does.slides && does != _Does.drags) {
      return;
    }
    if (steers && widget.trackpad) {
      setState(() {
        final area = place.area;
        // A quick finger goes further, a slow one is exact.
        final step = event.localDelta * (1 + min(2, event.localDelta.distance / 8));
        final now = _now + Offset(step.dx / area.width, step.dy / area.height);
        pointer = Offset(now.dx.clamp(0, 1), now.dy.clamp(0, 1));
        _moved = DateTime.now();
        place.follow(pointer!);
      });
      _move(pointer!);
    } else if (does == _Does.drags) {
      final part = place.part(event.localPosition);
      if (part != null) {
        _move(part);
      }
    } else if (place.zoom > 1 || !steers) {
      setState(() => place.by(event.localDelta));
    } else {
      _scroll(event.localDelta.dy, began);
    }
  }

  void _scroll(double by, Offset at) {
    _left += by;
    final steps = (_left / line).truncate();
    if (steps != 0) {
      _left -= steps * line;
      look.scroll(steps, widget.trackpad ? _now : place.part(at) ?? _now);
    }
  }

  void _both() {
    if (fingers.length < 2 || does == _Does.over) {
      return;
    }
    final [a, b, ...] = fingers.values.toList();
    final (apart, middle) = ((a - b).distance, (a + b) / 2);
    if (does == _Does.two) {
      if ((apart - _apart).abs() > line) {
        does = _Does.zooms;
        _apart = max(1, apart);
      } else if ((middle - _middle).distance > slop) {
        does = steers ? _Does.scrolls : _Does.zooms;
      }
    }
    if (does == _Does.zooms) {
      setState(() {
        place.by(middle - _middle);
        place.zoomTo(_zoom * apart / _apart, middle);
      });
    } else if (does == _Does.scrolls) {
      _scroll(middle.dy - _middle.dy, middle);
    }
    if (does != _Does.two) {
      _middle = middle;
    }
  }

  void _up(PointerEvent event, {bool gone = false}) {
    final at = fingers.remove(event.pointer);
    if (at == null) {
      return;
    }
    _hold?.cancel();
    if (does == _Does.drags && fingers.isEmpty) {
      _still?.cancel();
      _moves?.cancel();
      _moves = null;
      _goes = null;
      look.up(widget.trackpad ? _now : place.part(at) ?? place.part(began) ?? _now);
    } else if (!gone && steers && (does == _Does.maybe || does == _Does.holds)) {
      _tap(right: does == _Does.holds);
    }
    does = fingers.isEmpty ? _Does.nothing : (does == _Does.drags ? does : _Does.over);
  }

  void _tap({required bool right}) {
    final now = DateTime.now();
    if (widget.trackpad) {
      // The pointer must have arrived before the button goes down.
      final goes = _goes;
      _goes = null;
      if (goes != null) {
        look.move(goes);
      }
      return look.tap(_now, right: right);
    }
    var part = place.part(began);
    if (part == null) {
      return;
    }
    final last = _tapped;
    final again = !right && last != null && now.difference(last.$1) < const Duration(milliseconds: 450) && (place.at(last.$2) - began).distance < 24;
    if (again) {
      part = last.$2;
    }
    _tapped = right || again ? null : (now, part);
    look.tap(part, right: right);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, room) {
        final image = look.board.image;
        place.box = room.biggest;
        if (image != null) {
          place.picture = Size(image.width.toDouble(), image.height.toDouble());
        }
        place.by(Offset.zero);
        if (DateTime.now().difference(_moved) > const Duration(milliseconds: 700)) {
          pointer = null;
        }
        return Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: _down,
          onPointerMove: _moveTo,
          onPointerUp: _up,
          onPointerCancel: (event) => _up(event, gone: true),
          child: ClipRect(child: CustomPaint(size: room.biggest, painter: _Painter(image, place.area, steers ? place.at(_now) : null))),
        );
      });
}

class _Painter extends CustomPainter {
  _Painter(this.image, this.area, this.pointer);
  final ui.Image? image;
  final Rect area;
  final Offset? pointer;

  @override
  void paint(Canvas canvas, Size size) {
    final image = this.image;
    if (image != null) {
      canvas.drawImageRect(image, Offset.zero & Size(image.width.toDouble(), image.height.toDouble()), area, Paint()..filterQuality = FilterQuality.medium);
    }
    final pointer = this.pointer;
    if (pointer != null) {
      final arrow = Path()..addPolygon([for (final (x, y) in const [(0.0, 0.0), (0.0, 17.0), (4.5, 13.0), (7.5, 19.5), (10.5, 18.0), (7.5, 12.0), (13.0, 12.0)]) pointer + Offset(x, y)], true);
      canvas
        ..drawPath(arrow, Paint()..color = Colors.black)
        ..drawPath(arrow, Paint()
          ..color = Colors.white
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5);
    }
  }

  @override
  bool shouldRepaint(_Painter old) => old.image != image || old.area != area || old.pointer != pointer;
}
