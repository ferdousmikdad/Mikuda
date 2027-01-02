// The colours and the faces: black, white and grey, and one colour for each
// helper. Blue is Mikuda's.
import 'package:flutter/material.dart';

import 'faces.dart';
import 'store.dart';

const blue = Color(0xff0e78ff);
const green = Color(0xff35c27a);

class Tones {
  const Tones._(this.back, this.well, this.pick, this.line, this.words, this.quiet, this.mine, this.onMine, this.ink, this.onInk, this._blue, this._much);
  final Color back, well, pick, line, words, quiet, mine, onMine, ink, onInk;
  final Color _blue;
  final double _much;

  static const light = Tones._(Color(0xffffffff), Color(0xfff5f5f5), Color(0xffececec), Color(0xffe5e5e5), Color(0xff121212), Color(0xff666666), Color(0xff121212), Color(0xffffffff), Color(0xff121212), Color(0xffffffff), Color(0xffe0edff), .18);
  static const dark = Tones._(Color(0xff141414), Color(0xff1e1e1e), Color(0xff2a2a2a), Color(0xff303030), Color(0xfff2f2f2), Color(0xffa0a0a0), Color(0xff3a3a3a), Color(0xfff2f2f2), Color(0xfff0f0f0), Color(0xff121212), Color(0xff1d3350), .36);

  static Tones of(BuildContext context) => Theme.of(context).brightness == Brightness.dark ? dark : light;

  /// Of Mikuda (null), or of a helper by its face.
  Color tint(int? face) => face == null ? _blue : tintOf(face, back, _much);
}

ThemeData themeOf(Brightness light) {
  final tones = light == Brightness.dark ? Tones.dark : Tones.light;
  final colors = ColorScheme.fromSeed(seedColor: const Color(0xff808080), brightness: light, dynamicSchemeVariant: DynamicSchemeVariant.monochrome).copyWith(
    primary: tones.ink,
    onPrimary: tones.onInk,
    surface: tones.back,
    onSurface: tones.words,
    onSurfaceVariant: tones.quiet,
    secondaryContainer: tones.pick,
    onSecondaryContainer: tones.words,
    surfaceContainerLow: tones.well,
    surfaceContainerHigh: tones.well,
    surfaceContainerHighest: tones.pick,
  );
  return ThemeData(
    colorScheme: colors,
    scaffoldBackgroundColor: tones.back,
    appBarTheme: AppBarTheme(backgroundColor: tones.back, surfaceTintColor: Colors.transparent, elevation: 0),
    dividerColor: tones.line,
    cardTheme: CardThemeData(margin: const EdgeInsets.symmetric(horizontal: 12, vertical: 6), color: tones.well, elevation: 0),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: tones.well,
      border: const OutlineInputBorder(borderRadius: BorderRadius.all(Radius.circular(24)), borderSide: BorderSide.none),
      contentPadding: const EdgeInsets.symmetric(horizontal: 18, vertical: 11),
      isDense: true,
    ),
  );
}

int faceOf(Json helper) => helper['face'] is int ? helper['face'] as int : 0;

/// Mikuda in a circle, or a helper's own face.
class Face extends StatelessWidget {
  const Face(this.face, {this.size = 46, this.works = false, super.key});

  /// Null: Mikuda.
  final int? face;
  final double size;
  final bool works;

  @override
  Widget build(BuildContext context) => face != null
      ? CustomPaint(size: Size.square(size), painter: OwnFace(face!, works: works))
      : CircleAvatar(
          radius: size / 2,
          backgroundColor: Tones.of(context).tint(null),
          child: Image.asset('assets/mikuda.png', width: size * .92, height: size * .92, excludeFromSemantics: true),
        );
}

/// A computer, or another sign, with a point that says whether it is on.
class Sign extends StatelessWidget {
  const Sign(this.icon, {this.on, this.size = 46, super.key});
  final IconData icon;
  final bool? on;
  final double size;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return SizedBox.square(
      dimension: size,
      child: Stack(children: [
        Positioned.fill(child: CircleAvatar(backgroundColor: tones.pick, child: Icon(icon, size: size * .48, color: tones.words))),
        if (on != null) Positioned(right: 0, bottom: 0, child: Container(width: 12, height: 12, decoration: BoxDecoration(color: on! ? green : Colors.grey, shape: BoxShape.circle, border: Border.all(color: tones.back, width: 2)))),
      ]),
    );
  }
}
