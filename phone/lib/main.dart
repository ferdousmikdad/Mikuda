import 'package:flutter/material.dart';

import 'app.dart';
import 'phone.dart';
import 'screens.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final app = App(RealPhone());
  app.open();
  runApp(Mikuda(app));
}
