`twemoji.ttf` has the 4,009 emoji of [Twemoji](https://github.com/discord/twemoji) 17.0.3 as vectors (font format COLR version 1).
The 39 that looked different in Twitter's own last version (14.0.2) come from [that one](https://github.com/twitter/twemoji).
The drawings are copyright Twitter, Inc. and other contributors, CC-BY 4.0 (`LICENSE-GRAPHICS`). Changed here: made into a font, and the few drawn only in near-black (such as ✔) are gray, to show on a dark page.

To make it again: name the files of `assets/svg` like `emoji_u1f468_200d_1f466.svg` and run [nanoemoji](https://github.com/googlefonts/nanoemoji)
with `--color_format=glyf_colr_1 --nokeep_glyph_names`, then `gray.py in.ttf out.ttf` (needs fonttools).
