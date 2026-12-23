# 3. Nothing on the internal disk

- Status: Accepted
- Date: 2026-12-22

## Context

A session takes about 10 GB and a Rust build several more. The internal disk of the machine this was made for is small and fills up quickly.

## Decision

- sunlapse refuses to make a session on the internal disk, unless `allow_internal_disk = true` is set.
- A path under `/Volumes` whose drive is not connected is an error. It is not created, because that would silently write to the internal disk.
- During development the toolchain, the caches, the temporary files and the builds are inside the repository's own `.local/`, set up by an `env.sh` that every shell loads.

## Alternatives considered

- **Only document it:** one forgotten variable is enough to fill the disk.

## Consequences

Somebody with a large internal disk has to set one option. The settings window offers it when such a folder is chosen.
