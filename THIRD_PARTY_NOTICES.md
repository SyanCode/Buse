# Third-party notices

## Bambu Lab root certificates

`crates/printer/certs/bambu-lab-roots.pem` holds the public root certificates used to verify a
printer. They come from `resources/cert/printer.cer` in
[Bambu Studio](https://github.com/bambulab/BambuStudio), licensed under AGPL-3.0.

Buse is an independent project. It is not affiliated with Bambu Lab.

## OrcaSlicer

Buse downloads [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) 2.5.5 and runs it, unmodified,
as a separate program. It is licensed under AGPL-3.0. Its source is the tag
[v2.5.5](https://github.com/OrcaSlicer/OrcaSlicer/tree/v2.5.5).

The files in `crates/slicer/profiles` are its profiles for the A1 mini and its filaments, flattened,
from the same tag (commit `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), under AGPL-3.0.

## Hanken Grotesk

The interface font, by the Hanken Design Co. authors, under the SIL Open Font License 1.1. It is
bundled from the npm package `@fontsource-variable/hanken-grotesk`.

## unslop

`.claude/skills/unslop` is a copy of [unslop](https://github.com/heydamir/unslop). Part of unslop by
Damir Sokolovsky (@heydamir), under CC BY 4.0. It is a guide for working on the interface and is not
part of the application.

## Libraries

The Rust and npm libraries, their licences and why Buse uses them are listed in `docs/decisions.md`.
The logo, the icons and the drawings in the guides were made for Buse.
