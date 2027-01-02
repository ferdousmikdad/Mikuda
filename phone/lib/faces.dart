// Each helper's own face: a shape, a colour and two simple eyes. The same as
// src/character/own.rs draws on the computer, from the same lines.
import 'package:flutter/material.dart';

import 'shapes.dart';

class _Shape {
  _Shape(this.colour, this.eyes);
  final int colour;

  /// Left, right, and how far down.
  final List<double> eyes;
  final List<({bool shade, double thick, Path path})> parts = [];
}

typedef _Colour = ({Color light, Color deep, bool dark});

final (List<_Colour>, List<_Shape>) _all = _read();

(List<_Colour>, List<_Shape>) _read() {
  final colours = <_Colour>[], shapes = <_Shape>[];
  Color color(String text) => Color(0xff000000 | int.parse(text.substring(1), radix: 16));
  for (final line in shapesFile.split('\n')) {
    final words = line.trim().split(' ');
    switch (words.first) {
      case 'colour':
        colours.add((light: color(words[1]), deep: color(words[2]), dark: words[3] == 'dark'));
      case 'face':
        shapes.add(_Shape(int.parse(words[2]), [for (final one in words.sublist(3, 6)) double.parse(one)]));
      case 'body' || 'shade':
        shapes.last.parts.add((shade: words.first == 'shade', thick: double.parse(words[1]), path: _path(words.sublist(2))));
    }
  }
  return (colours, shapes);
}

Path _path(List<String> words) {
  final path = Path();
  for (var at = 0; at < words.length;) {
    double n(int i) => double.parse(words[at + 1 + i]);
    switch (words[at]) {
      case 'M':
        path.moveTo(n(0), n(1));
        at += 3;
      case 'L':
        path.lineTo(n(0), n(1));
        at += 3;
      case 'Q':
        path.quadraticBezierTo(n(0), n(1), n(2), n(3));
        at += 5;
      case 'C':
        path.cubicTo(n(0), n(1), n(2), n(3), n(4), n(5));
        at += 7;
      case 'O':
        path.addOval(Rect.fromCenter(center: Offset(n(0), n(1)), width: 2 * n(2), height: 2 * n(3)));
        at += 5;
      case 'R':
        path.addRRect(RRect.fromRectAndRadius(Rect.fromLTWH(n(0), n(1), n(2), n(3)), Radius.circular(n(4))));
        at += 6;
      default:
        path.close();
        at++;
    }
  }
  return path;
}

/// Twelve faces come before a shape comes again, and then it has another
/// colour.
(_Shape, _Colour) _whose(int face) {
  final (colours, shapes) = _all;
  final shape = shapes[face % 12];
  return (shape, colours[(shape.colour + 5 * (face ~/ 12)) % colours.length]);
}

/// The colour of its bubbles.
Color tintOf(int face, Color on, double much) => Color.lerp(on, _whose(face).$2.deep, much)!;

class OwnFace extends CustomPainter {
  const OwnFace(this.face, {this.works = false});
  final int face;

  /// It looks at its work.
  final bool works;

  @override
  void paint(Canvas canvas, Size size) {
    final (shape, colour) = _whose(face);
    canvas.scale(size.width / 100);
    final light = LinearGradient(begin: const Alignment(-.44, -.84), end: const Alignment(.36, .84), colors: [colour.light, colour.deep]);
    for (final part in shape.parts) {
      final paint = Paint()..isAntiAlias = true;
      if (part.shade) {
        paint.color = Color.lerp(Colors.black, colour.deep, .62)!;
      } else {
        paint.shader = light.createShader(const Rect.fromLTWH(0, 0, 100, 100));
      }
      canvas.drawPath(part.path, paint);
      if (part.thick > 0) {
        canvas.drawPath(
            part.path,
            paint
              ..style = PaintingStyle.stroke
              ..strokeJoin = StrokeJoin.round
              ..strokeWidth = part.thick);
      }
    }
    final ink = Paint()..color = colour.dark ? const Color(0xff1b1b24) : Colors.white;
    final [left, right, down] = shape.eyes;
    for (final x in [left, right]) {
      canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromCenter(center: Offset(x + (works ? -3.5 : 0), down), width: 7.5, height: works ? 12 : 14.5), const Radius.circular(3.75)), ink);
    }
  }

  @override
  bool shouldRepaint(OwnFace old) => old.face != face || old.works != works;
}
