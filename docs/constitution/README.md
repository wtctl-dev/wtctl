# wtctl constitution

These are the guiding principles for how wtctl is managed and maintained. They
describe how the project is run and the conventions its code follows, not how
the code works.

| Document | Covers |
| --- | --- |
| [Purpose and scope](purpose-and-scope.md) | What wtctl is for, and what it will not do |
| [Product principles](product-principles.md) | The guarantees every design must keep |
| [Engineering principles](engineering-principles.md) | Specifying, documenting and testing |
| [Rust conventions](rust.md) | Code layout, design, writing Rust, async, errors, tests, comments and lints |
| [Contributions](contributions.md) | What outside contributions wtctl accepts, and where they go |
| [Issues](issues.md) | When an issue is needed, closing and credit |
| [Git workflow and releases](git-workflow.md) | Branching, merging, tagging and releasing |
| [What users can rely on](support.md) | Platforms, release support, compatibility and security |

How the principles are carried out day to day, such as repository settings,
labels and release steps, is in [Maintaining wtctl](../maintaining.md).

Where another document in this repository disagrees with the constitution, the
constitution is right and the other document needs fixing.

## Changing the constitution

Dipayan Bhowmick maintains wtctl and decides what these documents say.
Suggestions are welcome as issues or discussions. Every change lands as a
commit on `main`, so the git history shows how the principles have evolved.
