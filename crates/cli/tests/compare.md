# Whether an earlier promise is kept

How often it is right that a function no longer keeps what an earlier version of it promised. The
functions are in [`after.rs`](versions/after.rs), which says of each what is known, and were those in
[`before.rs`](versions/before.rs). They are small and were written for this, so how many are right says
little of how many would be elsewhere.

`breaks` is found where a function promises less than before or no longer costs what it promises,
`leans` where it now relies on what nobody promises, and `keeps` where neither is so. *Because of* names
the function called whose change may be why.

`cargo test -p landaulet-cli --test compare` measures both again and fails if the table is no longer
what comes out.

| Function | Known | Found | Because of | |
| --- | --- | --- | --- | --- |
| `look` | breaks | breaks |  | right |
| `counts` | breaks | breaks | `look` | right |
| `tag` | breaks | breaks |  | right |
| `tags` | leans | leans | `tag` | right |
| `total` | keeps | keeps |  | right |
| `totals` | breaks | breaks | `total` | right |
| `sooner` | keeps | keeps |  | right |
| `same` | keeps | keeps |  | right |
| `roomy` | keeps | keeps |  | right |
| `nobody_knows` | breaks | breaks |  | right |
| `worse` | breaks | breaks |  | right |
| `later` | keeps | keeps |  | right |
| `longer` | breaks | breaks |  | right |
| `starts_to_lean` | leans | leans |  | right |
| `added` | leans | leans |  | right |
| `added_too` | keeps | keeps |  | right |

`landaulet measure` of the later version alone passes `look`, `counts`, `tag`, `nobody_knows`, `worse` and `longer`: each costs
what it now declares.
