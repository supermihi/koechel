---
title: Park files until I want to deal with them
tags: "#files"
status: partial
summary: Files and directories are left alone until I explicitly unpark them.
missing: candidates do not exist yet, so there is nothing to hide (D50)
---

I park files or whole directories, e.g. children's records or a bad rip, before or after scanning them. Köchel leaves them alone until I unpark them, or only some of them.

Decisions: [D51](../decisions/D51-parking.md)

## Acceptance criteria

- Files that appear later in a parked directory are parked.
- Parked files stay in the inventory and are visible in its reports as parked.
- Unparking needs no scan. Part of a parked directory can be unparked.
- No candidate contains a parked file.
