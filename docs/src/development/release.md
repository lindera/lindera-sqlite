# Release

lindera-sqlite has the version of the Lindera that it is built with: lindera-sqlite 7.4.3 is built with Lindera 7.4.3. A release follows a release of Lindera.

## Change the version

A pull request changes the version of Lindera, and of the crate, in these files:

| File | What has the version |
| --- | --- |
| `Cargo.toml` | The version of the crate, and of the dependency `lindera` |
| `Cargo.lock` | The versions of the crates of Lindera, by `cargo update` |
| `Makefile` | `LINDERA_VERSION`, the release of Lindera that `make dictionary` downloads from |
| `e2e/Cargo.toml`, `examples/rust/Cargo.toml` | The dependency `lindera`, with their `Cargo.lock`, and that of `eval` |
| `examples/python/requirements.txt` | The Python package `lindera` |
| `examples/wasm/package.json` | The version of the example, with its `package-lock.json` |
| `src/lib.rs` | The version in the example of `Cargo.toml` in the documentation of the crate |
| The pages of this documentation, `README.md`, and the READMEs of the examples | The URLs of the archives of the release, and the paths of `make dictionary` |

Find them with `grep -rn` and the old version. The numbers of [Measuring the Weights](../guide/measuring_weights.md) and of the examples come from the analysis of Lindera: when its new version changes them, measure them again, and change the tables and the outputs.

## Make the release

When the pull request is merged, make the tag on `main`:

```sh
git switch main
git pull
make tag
```

`make tag` reads the version of the crate, makes the tag `v<version>`, such as `v7.4.3`, and pushes it. The tag starts the workflow `release.yml`:

| Job | What it does |
| --- | --- |
| Build | On Linux, macOS, and Windows, each on x86_64 and on ARM64: runs `make test` and `make e2e-release`, and archives the extension that the tests loaded, which embeds no dictionary |
| Build Wasm | Runs `make test-wasm`, and makes the archive for SQLite WASM and the package `lindera-sqlite-wasm` |
| Publish release | Uploads the seven archives to the release of the tag, and makes it public and the latest. A draft made for the tag before keeps its notes. A release that is already public is left as it is |
| Publish crate | Publishes the crate to crates.io, unless crates.io has the version |
| Publish npm | Publishes `lindera-sqlite-wasm` to npm, unless npm has the version |

The jobs that publish run after both builds, so a failed test publishes nothing. A run by hand on a branch builds and tests the archives, and publishes nothing.

## Secrets

| Where | What |
| --- | --- |
| crates.io | The secret `CRATES_TOKEN` of the repository |
| npm | No token: npm takes the ID token of the job for the trusted publisher of the package, which the settings of the package on npmjs.com have to name, with this repository and `release.yml` (Issue [#124](https://github.com/lindera/lindera-sqlite/issues/124)) |

## After the release

- Check the release: the seven archives, and the notes
- Check that the archive of one platform loads, as [Quick Start](../guide/quickstart.md) does
- Check the version on [crates.io](https://crates.io/crates/lindera-sqlite) and on [npm](https://www.npmjs.com/package/lindera-sqlite-wasm)
