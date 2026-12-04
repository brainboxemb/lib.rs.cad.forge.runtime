# Change 0030 — Typed staged length parameters (#64)

Introduced in [commit c35a0776](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/c35a0776). Original file: `staged-length-parameters.md`.

The actual Remote #124 dynamic CAD test rejects symbolic source at its
first callback. Step0077's verified source at b54cb6c0 translates a
literal length declaration to parameters.add(name, expression:number,
unit:"mm"), and symbolic Box dimensions to declared names with center
coordinates. The existing parameter_box connector fixture includes
derived expressions; those are explicitly not part of this first slice.

Add a bounded declaration table and typed symbolic Box decoding using
the same strict structural decoder as the fixed transaction. Only
literal lengths and direct previously confirmed length references are
accepted; names, finite values, center, size and resulting bounding box
are bounded. A trusted normalized native reply must match the exact
declaration before it enters the table. Preserve the symbolic dimension
identity alongside the independently calculated numeric BoxSpec; never
forward arbitrary expression text. This helper is not a transaction,
does not execute CAD and grants no new callback or publication rights.
Existing BoxTransaction remains unchanged except shared decoder visibility.

Fast core qualification: exact accepted declaration and direct-reference
centered Box; reject duplicate/extra fields, undeclared/duplicate names,
wrong units, strings/derived expressions, invalid values and coordinates,
wrong confirmation and too many declarations. Test that rejection never
changes confirmed state. Next milestone integrates it into the existing
transaction, versioned WASM callback IDs and actual adapter, then checks
native parameters and associative recompute after independent reopen.
No dependency, lock, frozen Forge or consumer pin change.
