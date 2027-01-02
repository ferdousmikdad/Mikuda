import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mikuda_phone/faces.dart';

void main() {
  test('no two helpers look alike', () async {
    final all = <String>{};
    for (var face = 0; face < 144; face++) {
      final record = ui.PictureRecorder();
      OwnFace(face).paint(Canvas(record), const Size.square(40));
      final image = await record.endRecording().toImage(40, 40);
      all.add((await image.toByteData())!.buffer.asUint8List().join(','));
    }
    expect(all.length, 144);
    expect({for (var face = 0; face < 12; face++) tintOf(face, Colors.white, .2)}.length, 12);
    // A number of a newer computer breaks nothing.
    OwnFace(999).paint(Canvas(ui.PictureRecorder()), const Size.square(40));
  });
}
