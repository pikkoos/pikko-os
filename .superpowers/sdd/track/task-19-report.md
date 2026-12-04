# Task 19 report: places and grouping

Base: b146f66

Built: `desktop/apps/photos-core/src/places.rs` (PlaceIndex::load/nearest within 50 km using a 1 degree grid, wrap-safe and widened for high latitudes; Place; Group, GroupKind, GroupBy; `groups()`), exported from lib.rs. `tools/build_places.py` (GeoNames download or `--from-tsv`), `data/places.bin` (1.09 MB, generated once from GeoNames with network), `data/NOTICE` (CC BY 4.0 credit, sha256 of places.bin).

Left out (P36, no tests): tests/places.rs, the 40-city fixture and its places-test.bin, test runs. Only `cargo check -p pikko-photos-core` was run (clean).

Notes and concerns:
- Photos with no date go to an "Undated" month group so month counts sum to the library; place groups include only GPS photos within 50 km of a city, so place counts can be lower than the index count.
- Months are computed in UTC from EXIF time (no timezone in the index).
- Place groups are sorted by count then title; month groups newest first. Cover is the newest photo in the group.
- Packaging the NOTICE and showing it in About is not done here (outside this file list).
- Load time and size on the shipped file were not measured (no tests run); size is about 1 MB.
