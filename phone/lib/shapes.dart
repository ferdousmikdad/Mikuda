// The helpers' own faces. src/character/own.rs and faces.dart both
// draw from this, in a box of 100 by 100.
// colour: light, deep, and the eyes that are seen on it.
// face: name, its first colour, where the eyes are: left, right, down.
// Then its parts, from back to front: what colour (body or shade), how much
// thicker it is drawn all round, and the line: M L Q C Z, O a circle (middle,
// half width, half height), R a box (corner, size, how round).
const shapesFile = '''
colour #b993ff #7a3ff0 white
colour #6cc8ff #1670ee white
colour #ffe066 #f7a500 dark
colour #6fe6a0 #0fa75a white
colour #ffa35c #ef5a12 white
colour #dba376 #9c5f33 white
colour #ff9fd0 #ee3f93 white
colour #ff7d78 #d9232e white
colour #62e3df #0b8d98 white
colour #8f9bff #3c3fd0 white
colour #c8ee5a #7fbb1c dark
colour #eef1f6 #9aa5b8 dark
face Cat 0 38 62 54
body 0 M 20 46 L 19 12 Q 19 7 24 10 L 48 27 Z M 80 46 L 81 12 Q 81 7 76 10 L 52 27 Z
body 0 O 50 56 35 35
face Drop 1 40 60 59
body 0 M 50 6 C 58 24 84 40 84 62 C 84 80 69 94 50 94 C 31 94 16 80 16 62 C 16 40 42 24 50 6 Z
face Star 2 41 59 50
body 12 M 50 13 L 61 35 L 86 39 L 68 57 L 73 82 L 50 70 L 27 82 L 32 57 L 14 39 L 39 35 Z
face Sprout 3 40 60 56
shade 0 M 47.8 30 L 47.8 12 L 52.2 12 L 52.2 30 Z M 50 16 Q 53 2 70 4 Q 68 19 50 16 Z M 50 19 Q 46 8 32 11 Q 36 23 50 19 Z
body 0 O 50 44 22 22 O 29 55 18 18 O 71 55 18 18 O 38 70 17 17 O 62 70 17 17 O 50 60 20 20
face Fox 4 38 62 54
body 0 M 14 50 L 15 11 Q 16 6 21 9 L 50 29 L 79 9 Q 84 6 85 11 L 86 50 Q 86 62 76 71 L 57 88 Q 50 94 43 88 L 24 71 Q 14 62 14 50 Z
face Acorn 5 40 60 65
shade 0 R 46.5 7 7 16 3
body 0 M 18 46 L 82 46 C 82 72 64 84 54 92 Q 50 95 46 92 C 36 84 18 72 18 46 Z
shade 0 M 12 45 C 12 27 30 17 50 17 C 70 17 88 27 88 45 Q 88 51 82 51 L 18 51 Q 12 51 12 45 Z
face Ghost 6 39 61 46
body 0 M 16 48 C 16 25 31 10 50 10 C 69 10 84 25 84 48 L 84 86 Q 84 94 77 89 L 71 84 Q 67 81 63 85 L 56 91 Q 50 96 44 91 L 37 85 Q 33 81 29 84 L 23 89 Q 16 94 16 86 Z
face Robot 7 38 62 56
shade 0 R 48 12 4 14 1 O 50 10 6 6 R 5 45 14 22 5 R 81 45 14 22 5
body 0 R 13 22 74 68 19
face Cube 8 38 62 51
body 12 M 50 12 L 82 30 L 82 69 L 50 87 L 18 69 L 18 30 Z
face Owl 9 37 63 50
body 0 M 14 14 Q 32 14 43 20 Q 50 18.5 57 20 Q 68 14 86 14 Q 82 30 86 46 L 86 60 C 86 80 72 92 50 92 C 28 92 14 80 14 60 L 14 46 Q 18 30 14 14 Z
face Frog 10 30 70 29
body 0 O 30 29 18 18 O 70 29 18 18 O 50 60 41 31
face Egg 11 40 60 54
body 0 M 50 10 C 69 10 84 37 84 59 C 84 79 69 92 50 92 C 31 92 16 79 16 59 C 16 37 31 10 50 10 Z
# The design team: its head, its four experts, and one more.
face Triangle 7 41 59 66
body 26 M 50 25 L 80 77 L 20 77 Z
face Heart 1 37 63 44
body 0 M 50 90 C 40 82 10 64 10 38 C 10 22 21 12 33 12 C 41 12 47 16 50 22 C 53 16 59 12 67 12 C 79 12 90 22 90 38 C 90 64 60 82 50 90 Z
face Clover 0 41 59 50
body 0 O 35 35 21 21 O 65 35 21 21 O 35 65 21 21 O 65 65 21 21 O 50 50 20 20
face Arch 4 40 60 46
body 0 M 15 82 L 15 48 C 15 26 30 11 50 11 C 70 11 85 26 85 48 L 85 82 Q 85 90 77 90 L 23 90 Q 15 90 15 82 Z
face Pebble 8 36 64 52
body 0 R 6 24 88 56 28
face Leaf 3 40 60 56
body 0 M 14 24 Q 14 14 24 14 L 54 14 C 74 14 88 30 88 50 L 88 78 Q 88 88 78 88 L 50 88 C 30 88 14 74 14 54 Z
''';
