# ADR 0597: License TASTEGEO under GPL-3.0-or-later

## Context

ADR 0376 chose `GPL-2.0-or-later`. The programs link components that are available only under
Apache-2.0, such as `parquet`. The Free Software Foundation considers Apache-2.0 incompatible with GPL
version 2 and compatible with version 3. The packages also contained no copy of the product license.

## Decision

License the workspace and the admin console under `GPL-3.0-or-later`. The copyright notice does not
change. Every Windows and Linux package includes `LICENSE.md` and `NOTICE.md`.

## Consequences

Versions up to 0.3.10 were offered under `GPL-2.0-or-later`, and copies received under those terms keep
them. GeoServer's own terms, version 2 or later, allow its sample data to be distributed with
version 3. Someone who distributes a modified TASTEGEO must provide the source; someone who only runs
a modified server for others does not have to.
