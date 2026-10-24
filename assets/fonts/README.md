# Bundled fonts

Only the three font files embedded by `src/theme.rs` are kept here:

- Geomini Regular: UI text.
- Geomini Medium: headings.
- Space Mono Regular: code and request values.

The SIL Open Font Licenses remain in `Geomini/OFL.txt` and `Space_Mono/OFL.txt`
and are copied into the macOS app by the packaging script. Egui's default fallback
fonts remain enabled for symbols and characters outside these fonts' coverage.
