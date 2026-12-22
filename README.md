<div align="center">

<img src="assets/icon.png" width="96" height="96" alt="">

# BZCC Font Tool

**Any Windows font in Battlezone: Combat Commander, with one click.**

[![Build](https://github.com/vacterro/BZCC_Font_Tool/actions/workflows/release.yml/badge.svg)](https://github.com/vacterro/BZCC_Font_Tool/actions/workflows/release.yml)

### [Download BZCC_Font_Tool.exe](https://github.com/vacterro/BZCC_Font_Tool/releases/latest/download/BZCC_Font_Tool.exe)

Windows 10 and 11, 64-bit. One file, nothing to install.

![The window: a list of fonts, a preview and one main button](assets/window-en.png)

</div>

## How to use it

1. Start `BZCC_Font_Tool.exe` and choose a font. Type to search, arrows go through the list.
2. Press **Put it into the game**.
3. Start the game again.

**Take it out** brings the game's own fonts back.

Windows may warn about an unknown publisher the first time, because the file has no paid
certificate: **More info → Run anyway**.

## What you see is what you get

The preview is drawn from the finished font, by the rules of the game. Set **HUD scale**
as in the options of the game, and press **Game's own** to see the same text in the
original font.

Every font is made as high as the game's own letters and stands on the same line, so
nothing has to be tuned. If you want to:

| | |
| --- | --- |
| **Size** | 100 % is the size of the game's own letters |
| **Spacing** | pixels between letters |
| **Thicker** | adds pixels around the strokes |
| **Smooth**, **Sharpen**, **Contrast** | grey edges instead of hard pixels, and how hard they are |
| **Brightness** | less makes the letters darker |

A click on a number sets the usual value again, and the mouse wheel turns it. A wide font
may not fit the longest labels of the game: the window says how wide it is.

A font that is not installed can be opened with the button or dropped on the window.

![Messages and weapons of the game in a new font](assets/in-game.png)

## Is it safe

The files of the game are never changed. The fonts go into a folder of their own,
`Documents\My Games\Battlezone Combat Commander\addon\BZCC Font Tool`, which the game reads
first. It is only looks: maps, saves and multiplayer do not change.

If another folder in `addon` already has fonts with the same names, the program says which
one and does nothing, because the game does not take a name twice.

[VRV](https://bz.shatai.ee/vrv/) has a font page of its own in the game and does not need
this program.

## For authors of mods

**Into a mod…** takes a folder and draws every font file in it anew, under the same name.
A file `myfont_16.bmf` gets the size of the game's `bgmm_16.bmf`. The old files are copied
first, and **Put the old ones back** returns them.

## Building it

Needs [Rust](https://rustup.rs) and the C++ build tools of Visual Studio.

```powershell
./build.ps1        # makes BZCC_Font_Tool.exe
cargo test
```

To release: write the new version into `Cargo.toml` and `CHANGELOG.md`, and push to `main`.
The program is built, tested and released by itself.

| Path | |
| --- | --- |
| `src/face.rs` | the font files of the game, read and written |
| `src/render.rs` | a Windows font turned into one of the game |
| `src/stock.rs` | sizes of the game's own fonts |
| `src/game.rs` | into the game and out again |
| `src/ui/` | the window |

It contains FreeType and Rust libraries: [third-party notices](THIRD-PARTY-NOTICES.md).

## Project network

Part of the broader **SAIPEN / vacterro** project ecosystem.

[**Author hub**](https://github.com/vacterro) · [**SAIPEN HQ**](https://github.com/saipenhq) · [**SAIPEN Core**](https://github.com/vacterro/saipen) · [**ZAICODE**](https://github.com/vacterro/zaicode) · [**FastPrompter**](https://github.com/vacterro/FastPrompter) · [**SAIPEN Community**](https://discord.gg/SEYaYkuVgN)

For reproducible bugs and durable feature requests, use [GitHub Issues](https://github.com/vacterro/BZCC_Font_Tool/issues).

<!-- VACTERRO_SUPPORT:BEGIN -->
---
<sub>If BZCC Font Tool is useful to you, optional support: [Buy Me a Coffee](https://buymeacoffee.com/vacuum34) · [Boosty](https://boosty.to/vacuum34/donate) · [PayPal](https://paypal.me/AlexNelin) · [Revolut](https://revolut.me/alexnf7xb) · [other ways](https://github.com/vacterro/vacterro/blob/main/SUPPORT.md)</sub>
<!-- VACTERRO_SUPPORT:END -->
