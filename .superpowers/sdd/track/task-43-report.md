# Task 43 report: Pikko-only rollback

Base: a46c9ac.

Built: os/snapup/src/pikko_only.rs, wired into lib.rs and the pikko-snapup binary as `rollback-pikko <version>` (root only). It lists installed packages starting "pikko" from dpkg-query, simulates `apt-get -s install name=version ...`, refuses if apt would install/upgrade/remove any non-Pikko package, then installs, then `apt-mark hold` for 7 days (hold file in var/snapup/pikko-only-hold). The `run` timer verb lifts an expired hold. Settings words exported as WORDS_PIKKO_ONLY. Safety::PikkoPackagesOnly already existed (no marker means PikkoPackagesOnly).

Left out (P36): t_pikko_only.sh and its tests/Docker runs. Only cargo check run (passes).

Concerns: assumes all Pikko packages share one version number; the simulate step refuses otherwise. Converted-machine detection relies on the existing Task 27 marker. Settings UI display of the words is not wired (no UI in this task's files).
