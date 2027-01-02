import 'package:flutter/material.dart';

import 'app.dart';
import 'phone.dart';
import 'screens.dart';
import 'worker.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final app = App(RealPhone());
  app.open();
  runApp(Mikuda(app));
}

/// Begun by WorkService.kt, with no page.
@pragma('vm:entry-point')
void worker() => runWorker();
