# Visual identity

A cramped underground that becomes a working world: dark, close rock, held up by things the player built, with small
warm and cool lights that show what is alive. The rock stays quiet so that machines, magic and text stand out.

![Enlarged block and item, both at game size, and the palette](../../assets/samples/sheet.png)

The samples are drawn by [`scripts/art_samples.py`](../../scripts/art_samples.py). They show the style; their names and
functions are not a content decision.

## Palette

Use only these colours. A new one needs a change to this page. The key is the letter used in the script.

| Key | Colour | Name | Use |
| --- | --- | --- | --- |
| `k` | `#15131B` | Ink | Outlines, gaps, deepest background |
| `d` | `#25212D` | Deep | Slots, empty gauges, shade |
| `s` | `#3B3644` | Slate | Panels, shaded edge of deep rock |
| `m` | `#5A5363` | Stone | Deep rock, shade of near rock |
| `l` | `#847B8A` | Edge | Near rock, lit edge of deep rock, metal edges. Not for text |
| `t` | `#BDB2B4` | Dust | Secondary text, pale metal, lit edge of near rock |
| `b` | `#EDE3CF` | Bone | Main text, highlights, selection, marks in rock |
| `r` | `#4B2E28` | Rust | Supports in shade |
| `c` | `#8F5A3C` | Clay | Supports, handles, frames |
| `a` `o` `y` | `#8C4A14` `#F09A2E` `#FFD98A` | Lamp: dark, main, light | Industry |
| `i` `u` `w` | `#1E4C70` `#4AA8DE` `#B4ECFA` | Thread: dark, main, light | Magic |

## The two accents

| | Industry | Magic |
| --- | --- | --- |
| Colour | Lamp orange | Thread blue |
| Shape | Squares, straight bars, right angles | Rounds, beads, curves, loose ends |
| Behaviour | Steps: a segment is on or off | Flows along a line |

- Never tell them apart by colour alone. Orange and blue stay distinct in common colour blindness, but they have nearly
  the same brightness, so shape has to carry the difference in greyscale.
- An accent means "active" or "belongs to this path". Do not use it as decoration. Keep it to about a tenth of a block
  texture; an item may use more. Something that joins both paths shows both.

## Textures

| Block | Item |
| --- | --- |
| ![Shored slate](../../assets/samples/shored_slate.png) `shored_slate.png` | ![Thread spool](../../assets/samples/thread_spool.png) `thread_spool.png` |

- 16 by 16 pixels, no partial transparency, no smoothing. One pixel is one pixel; do not mix scales.
- Light comes from the upper left. Use two or three steps of one colour ramp for each material.
- Rock is long, slightly tilted slabs with ink gaps, not grains or bricks. Shapes are clusters of pixels; avoid
  single-pixel noise.
- Rock gets darker with depth, in value and not only in shape: loose leaf has an average brightness of 109 of 255, bowed
  leaf 94, folded leaf 75. No rock may average below 70, because the light underground takes away
  more than half. A test checks this for the three layers. A seam is a step lighter than the leaf around it.
- Marks that a player must find in rock (the lip, the anchor corners, the fold) are Bone.
- Built things have an ink outline and sit in front of the rock.
- Blocks must tile on all four sides. Check at least three by three.
- Items have a closed ink outline, one clear silhouette, and must read on both a dark and a light background.
- Judge at game size first. If it is unclear there, remove detail.

## Light

- Lamps are warm. Where no lamp reaches, rock keeps a faint cool rest of light in the palette's Deep: the
  `ambient_light_color` of our dimension type. It changes only the picture, not the light level
  that decides about mobs, and existing worlds get it too.
- Judge textures in the game at default brightness, in the start room and at a bay with one lamp.

## Interface

![Mock-up of a machine screen](../../assets/samples/machine_screen.png)

- **Shaft.** A rail on the left has one lamp for each section of a screen. The open section is lit.
- **Machine beside pack.** The machine is in the middle and the player's pack is a six by six block to its right.
- **Read left to right.** What goes in, progress, what comes out. Needs are listed below, each with its accent shape,
  name, gauge and exact number.
- **Always say why.** The bottom strip shows the state as a symbol and a word, then the reason in plain language.
  States do not get their own colours.
- Panels have cut corners, a light upper edge and a dark lower edge. Slots are recessed, 18 pixels wide, and hold a
  16-pixel item. Selection is a bone outline.
- Work on a whole-pixel grid and scale by whole numbers only. The mock-up is 296 by 160.

The mock-up is a picture, not a working screen. Whether Horizon menus can place the pack this way is for the capability
audit to establish. The lettering covers only capitals, digits and a slash; a font for the game must cover every
supported language.

## Readability

Text needs a contrast of at least 4.5:1 with its background, and gauges and symbols 3:1. Use only Bone or Dust for text.
The tests check these text pairs.

| WCAG contrast | on Ink | on Deep | on Slate |
| --- | --- | --- | --- |
| Bone | 14.5 | 12.4 | 9.2 |
| Dust | 8.9 | 7.6 | 5.7 |
| Lamp main | 8.2 | 7.0 | 5.2 |
| Thread main | 7.0 | 6.0 | 4.4 |

The main accents were compared in simulated full colour blindness (Machado 2009 matrices, CIE76 colour difference): 97 for
protanopia, 105 for deuteranopia and 89 for tritanopia, against 107 in normal vision. This was calculated, not
tested with colour-blind players.

## Originality

- Make every asset from scratch. Do not trace, recolour, sample or imitate Minecraft, a mod or a modpack, and do not
  use one as a side-by-side reference.
- Start from what the thing is and does in our world, then apply the rules above.
- Record the origin of every file: see [provenance.md](provenance.md).
