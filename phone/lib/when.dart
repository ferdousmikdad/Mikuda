// Dates in words, understood on the phone itself, with no internet.

/// Days since 1 January 1970 on the user's own calendar, as on the computer.
int dayOf(DateTime at) => DateTime.utc(at.year, at.month, at.day).millisecondsSinceEpoch ~/ 86400000;
DateTime dateOf(int day) {
  final at = DateTime.fromMillisecondsSinceEpoch(day * 86400000, isUtc: true);
  return DateTime(at.year, at.month, at.day);
}

class Wish {
  Wish(this.what, this.day, this.minute);
  final String what;
  final int? day;

  /// Minutes since midnight.
  final int? minute;
}

const _days = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];
const _bnDays = ['সোমবার', 'মঙ্গলবার', 'বুধবার', 'বৃহস্পতিবার', 'শুক্রবার', 'শনিবার', 'রবিবার'];
const _bnDigits = '০১২৩৪৫৬৭৮৯';

/// Bangla letters with a dot can be written in two ways. Always the longer.
String bn(String text) => text.replaceAll('\u09df', '\u09af\u09bc').replaceAll('\u09dc', '\u09a1\u09bc').replaceAll('\u09dd', '\u09a2\u09bc');

String _plain(String text) {
  var out = bn(text);
  for (var i = 0; i < 10; i++) {
    out = out.replaceAll(_bnDigits[i], '$i');
  }
  return out;
}

/// "remind me to call Rafi tomorrow at 5 pm", "add a task: feed the goats",
/// "কাল সকাল ৯টায় মনে করিয়ে দিও রাফিকে ফোন করতে". Null when it is neither.
Wish? understand(String said, DateTime now) {
  final text = _plain(said.trim());
  final task = RegExp(r'^(?:please )?(?:remind me(?: to| that| about)?|add(?: a| the)? task(?: to)?|add to my list|task|todo)\b\s*:?\s*', caseSensitive: false).firstMatch(text);
  final bangla = RegExp(bn(r'(?:মনে করিয়ে\s*(?:দিও|দাও|দিয়ো)|মনে করাও)'));
  String rest;
  if (task != null) {
    rest = text.substring(task.end);
  } else if (bangla.hasMatch(text)) {
    rest = text.replaceFirst(bangla, ' ').replaceFirst(RegExp(r'^\s*আমাকে\s'), ' ');
  } else {
    return null;
  }
  final today = dayOf(now);
  int? day;
  int? minute;
  String take(RegExp what, void Function(RegExpMatch) then) {
    final found = what.firstMatch(rest);
    if (found == null) {
      return rest;
    }
    then(found);
    return rest = rest.replaceRange(found.start, found.end, ' ');
  }

  // In so many minutes or hours.
  take(RegExp(r'\bin (\d{1,3}|an?|half an) (minute|min|hour)s?\b', caseSensitive: false), (m) {
    final count = int.tryParse(m[1]!) ?? 1;
    final hours = m[2]!.toLowerCase() == 'hour';
    final minutes = m[1]!.toLowerCase().startsWith('half') ? 30 : count * (hours ? 60 : 1);
    final at = now.add(Duration(minutes: minutes));
    day = dayOf(at);
    minute = at.hour * 60 + at.minute;
  });
  take(RegExp(r'\b(today|tonight|day after tomorrow|tomorrow)\b', caseSensitive: false), (m) {
    final word = m[1]!.toLowerCase();
    day = today + (word.startsWith('day') ? 2 : word == 'tomorrow' ? 1 : 0);
    if (word == 'tonight') {
      minute = 20 * 60;
    }
  });
  take(RegExp(r'(আগামীকাল|কালকে|কাল|আজকে|আজ|পরশু)(?=\s|$)'), (m) => day = today + (m[1]!.startsWith('আজ') ? 0 : m[1] == 'পরশু' ? 2 : 1));
  for (final names in [_days, _bnDays]) {
    take(RegExp('(?:\\b(?:on|next|by) )?(${names.join('|')})(?=\\s|\$|[.,!?])', caseSensitive: false), (m) {
      final at = names.indexOf(m[1]!.toLowerCase());
      day = today + ((at - (now.weekday - 1) - 1) % 7) + 1;
    });
  }
  take(RegExp(r'\b(?:at )?(\d{1,2})(?::(\d{2}))? ?(am|pm)\b|\bat (\d{1,2})(?::(\d{2}))?\b(?! ?%)', caseSensitive: false), (m) {
    var hour = int.parse(m[1] ?? m[4]!);
    final min = int.parse(m[2] ?? m[5] ?? '0');
    final half = m[3]?.toLowerCase();
    if (half != null) {
      hour = hour % 12 + (half == 'pm' ? 12 : 0);
    } else if (hour < 7) {
      hour += 12; // "At 5" is the afternoon.
    }
    if (hour < 24 && min < 60) {
      minute = hour * 60 + min;
    }
  });
  take(RegExp(bn(r'(ভোর|সকাল|দুপুর|বিকাল|বিকেল|সন্ধ্যা|রাত)?\s*(\d{1,2})(?::(\d{2}))?\s*(?:টায়|টা)')), (m) {
    var hour = int.parse(m[2]!);
    final part = m[1];
    final late = part == null ? hour < 7 : !(part == 'ভোর' || part == 'সকাল');
    if (late && hour < 12 && !(part == 'রাত' && hour < 5)) {
      hour += 12;
    } else if (part == 'রাত' && hour == 12) {
      hour = 0;
    }
    if (hour < 24) {
      minute = hour * 60 + int.parse(m[3] ?? '0');
    }
  });
  final what = rest.replaceAll(RegExp(r'\s+'), ' ').trim().replaceAll(RegExp(r'^(to|that|about)\s+|[\s,.;:।]+$', caseSensitive: false), '').trim();
  if (what.isEmpty) {
    return null;
  }
  // Only a time: today, or tomorrow when that is over.
  if (minute != null && day == null) {
    day = today + (minute! <= now.hour * 60 + now.minute ? 1 : 0);
  }
  return Wish(what, day, minute);
}

String two(int n) => n.toString().padLeft(2, '0');
String timeSaid(int minute) => '${minute ~/ 60 % 12 == 0 ? 12 : minute ~/ 60 % 12}:${two(minute % 60)} ${minute < 720 ? 'AM' : 'PM'}';
String daySaid(int day, DateTime now) {
  final away = day - dayOf(now);
  if (away >= -1 && away <= 1) {
    return ['Yesterday', 'Today', 'Tomorrow'][away + 1];
  }
  final at = dateOf(day);
  return '${at.year}-${two(at.month)}-${two(at.day)}';
}
