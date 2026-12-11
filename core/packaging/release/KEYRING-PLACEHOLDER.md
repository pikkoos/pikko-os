# FOUNDER: commit the apt site's public keyring here

The release build (`.github/workflows/release.yml`, job `build`) looks for
`core/packaging/release/pikko-archive-keyring.gpg`: the PUBLIC keyring of the key
that signs the Pikko apt repository (`PIKKO_APT_SIGNING_KEY`). `pikko-os-image`
ships it, so installed Pikko systems trust the apt source.

- A full release (vX.Y.Z) fails until that file is committed. A pre-release
  (vX.Y.Z-suffix) builds without it and its `pikko-os-image` ships the apt source
  disabled.
- Public keyring only: never commit a secret key. Export it yourself, for example
  `gpg --export <key id> > pikko-archive-keyring.gpg`.
- Delete this note once the file is in.
