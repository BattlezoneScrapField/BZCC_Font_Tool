# Changelog

## 1.0.0

Written anew as one small program. Python is no longer needed.

- One button puts a font into the game and another takes it out. The files of the
  game stay as they are.
- Any font takes the size and the line of the game's own letters by itself, at every
  HUD scale.
- The preview shows exactly what the game will draw, and the game's own font to
  compare with.
- The fonts of a mod are copied before they are replaced, and one button puts them
  back.
- Two languages: English and Russian.

Repaired since the Python version:

- Capital letters with accents stood too low, and some letters a pixel beside their
  place.
- *Thicker* had no effect: the thin letter was drawn over the thick one.
- Low contrast painted a grey box around every letter.
- Big letters could make a font file the game cannot read.
- Only the first font of a `.ttc` collection was listed.
- Bold and other styles are fonts of their own; fonts without Latin letters are left
  out.
