# Internal meter explorer

Run from the repository root:

```sh
cargo run -p watad-explorer --locked --offline
```

Open **http://127.0.0.1:3030**. Stop with Ctrl-C. Choose another port with
`-- --port 3031`. This is an internal local development server; it binds only
to loopback. No Node build, external assets, CDN or account is needed.

The Arabic graph starts with the five circles. Click a circle or meter, then
select a layout/context/terminal class. Choose permitted half paths or display
all of them. Within a path, follow connected arrows and choose one alternative
per foot; disconnected arrows do not authorize a transition. A compact template
is not a complete selected rhythm until a full connected path is chosen. Do not
combine feet from different paths. Non-Cartesian half pairings remain filtered.

Data comes directly from `watad_lugha::catalog`, its source recipes, compiled
beat words, profile metadata, original-letter adjacency rules and poem
requirements. The explorer does not maintain another meter-permission table.
Restart after catalog changes. Ordinary/tasri/ridf contexts and binding classes
remain distinct. Exact duplicate half templates share display nodes, while
every original form index and permitted half pairing remains in the JSON.
Wafir has 8 source rows and the usage catalog has 147 rows after exact duplicate
tasri removal. Counts mean catalog rows, not independently attested historical
terminal pairs.

Six unused rotations can be shown as structural nodes. They have no invented
usage recipes. Mashṭur/manhuk forms have no fabricated second hemistich.
The selected catalog's historical scope and competing source readings remain
those documented in `spec/profiles/classical-v1.md`.

`GET /api/catalog` returns the complete graph snapshot; `GET /health` returns
`ok`. A reproducible export without starting the server is available with:

```sh
cargo run -p watad-explorer --locked --offline -- --export-json > target/watad-graph.json
```

Count distinct complete beat pairs, applying original-letter exclusions before
surface deduplication, and check the pre-compact language baseline:

```sh
python3 tools/explorer/count-patterns.py target/watad-graph.json \
  --baseline tools/explorer/compact-language-baseline.json
```

The baseline preserves 145 meter/class/context/layout groups, including their
initial-only and single-line distinctions. The global union is 33,968 patterns.
The rendered-edge predicate is `web/rules.js`; check it with
`node tools/explorer/web/rules.test.js`.
These are local language-regression checks, not historical completeness claims
or substitutes for poem constraints and Verus contracts.

The HTTP server is intentionally small and read-only. Its contract is local
development use, not production hosting. Neither this viewer nor its JSON
serialization adds to the Verus proof boundary.
