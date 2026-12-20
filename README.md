# Skådis Pegs for Solid Craft

A [Solid Craft](https://github.com/tangency-labs/solidcraft) plugin that adds **IKEA SKÅDIS pegboard pegs** to any part in one click. Pick the face that goes against the board, choose how many columns and rows you want, and the pegs land on the real SKÅDIS grid, with fillets and a lead-in chamfer included.

![Pegs on the back of a shelf, staggered 3 × 2 grid](docs/staggered-grid.png)

## Features

- **The real SKÅDIS grid.** 40 mm pitch, staggered: each 40 mm square has a hole in its centre, so the plugin can fill those too (20 mm offset).
- **Half steps.** Ask for 1.5 columns or 2.5 rows to add the offset column or row. You choose which side it goes on.
- **Four ways to place them.** Centred on the face, centred on the point you clicked, or flush left or right with an optional edge offset in mm.
- **Any orientation.** Rotate the pegs by 0, 90, 180 or 270° about the face normal. Horizontal faces work too.
- **Forgiving.** A peg that wouldn't sit fully on the face (in a notch, past an edge, on a hole) is skipped. The others are still made, and the reply counts what was skipped.
- **Remove by clicking.** "Remove Skådis pegs" takes away the pegs whose faces you click and restores the back face underneath.
- **Tidy timeline.** Everything the plugin adds goes into a "Skådis pegs" folder in the timeline.
- **Print-ready profile.** Fillets on the top and under the arm, and a chamfer on the inside of the lip only, so the peg slides into the slot easily.

| A single peg | Pegs that don't fit are skipped |
| --- | --- |
| ![Close-up of one peg](docs/peg-profile.png) | ![A notched part: only the pegs that sit on the face are made](docs/skips-notch.png) |

It was made for this double bar-clamp holder, then turned into a plugin so every SKÅDIS accessory gets the same pegs:

![A holder for two bar clamps, with two pegs](docs/clamp-holder.png)

## Install

1. In Solid Craft, open **Preferences › Plugins** and click **Install from URL…**
2. Paste this repository's address:

   ```
   https://github.com/LoopingStudio/solidcraft-skadis-pegs
   ```

   `LoopingStudio/solidcraft-skadis-pegs` works too.
3. Click **Review package**, check what the plugin asks for, then click **Install**.

Two buttons appear in the **Plugins** group of the **Model** tab: **Skådis pegs** and **Remove Skådis pegs**.

Solid Craft downloads the latest release and checks it against the digest GitHub lists for it. The plugin then checks this repository for updates. It needs Solid Craft 0.68 or later.

You can also install the zip yourself: download `skadis-pegs.zip` from the [latest release](https://github.com/LoopingStudio/solidcraft-skadis-pegs/releases/latest), then choose it with **Preferences › Plugins › Install plugin…**

## Usage

### Add pegs

1. Click **Skådis pegs**.
2. Click the flat face that will sit against the board. If you use *Centered on the clicked point*, click where you want the centre of the pegs.
3. Set the columns and rows, then press **Run**. The live preview shows the result before you run it.

Facing the board, the pegs' "up" is +Z, or +Y on a horizontal face. Use **Rotation** to turn them.

| Field | Default | What it does |
| --- | --- | --- |
| Back face | | The flat face that goes against the board |
| Columns | 1 | In half steps: 1.5 adds a column offset by 20 mm |
| Rows | 2 | In half steps: 1.5 adds a row offset by 20 mm |
| Staggered | on | Also fills the holes offset by 20 mm, in the centre of each 40 mm square |
| Half column | right | Side of the extra half column (shown with a .5 count) |
| Half row | below | Side of the extra half row (shown with a .5 count) |
| Position | centered on the face | Or centered on the clicked point, flush left, flush right |
| Edge offset | 0 mm | With flush left/right: from the face's edge to the nearest peg |
| Rotation | 0° | Turns the pegs clockwise about the face normal |
| Top margin | 6 mm | From the top of the face to the top of the pegs |

The **Peg geometry** section is folded by default. Its values fit a real SKÅDIS board and were checked by printing:

| Field | Default |
| --- | --- |
| Grid pitch | 40 mm |
| Width | 4.7 mm |
| Arm height | 6.5 mm |
| Lip drop (below the arm) | 6.5 mm |
| Board gap | 4.9 mm |
| Lip thickness | 5.1 mm |
| Top fillet | 1.5 mm |
| Bottom fillet | 2.35 mm |
| Lip lead-in chamfer (inside only) | 1.5 mm |

A run makes at most 40 pegs.

### Remove pegs

1. Click **Remove Skådis pegs**.
2. Click any face of each peg you want to take away, then press **Run**.

It works on any peg this plugin added, including ones from the earlier French version ("Tenon Skådis").

## Build from source

You need Rust with the `wasm32-unknown-unknown` target and [`wasm-tools`](https://github.com/bytecodealliance/wasm-tools):

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install wasm-tools
```

Then build:

```bash
./build.sh
```

This writes `skadis-pegs/skadis-pegs.wasm` and `dist/skadis-pegs.zip`. To check the package and run its 22 test cases with the Solid Craft CLI:

```bash
solidcraft-cli plugin check skadis-pegs
```

```bash
solidcraft-cli plugin test skadis-pegs
```

### Layout

```
skadis-pegs/          the plugin package (manifest, built module, tests)
  plugin.json
  tests/              test cases (*.json) and their designs (*.sc)
src/                  the Rust crate, built into a WebAssembly component
  src/lib.rs
  wit/plugin.wit      Solid Craft's plugin interface (craft:plugin@0.2.0)
docs/                 README pictures
build.sh
```

The plugin is a WebAssembly component that drives Solid Craft through its commands: it boxes out the arm and lip of each peg, checks every footprint with `inspect.classify_points`, then adds the fillets and chamfers and groups the features in the timeline.

## License

[MIT](LICENSE)
