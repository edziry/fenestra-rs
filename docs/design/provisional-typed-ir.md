# Provisional typed IR plan

Status: active
Work unit: WU-0003
Branch: `feat/provisional-typed-ir`
Research baseline: `fenestra-research` commit `176c42139776ed9f1ef879cd135bddadaf12a9da`
Last updated: 2026-08-08

## Research

ADR-0001, the authoring and runtime boundary, and the feasibility spine already
fix the constraints required for this unit:

- construction and style programs are specialized representations linked by a
  shared typed schema, not a DOM or string property bag;
- the schema owns stable component and property symbols, source anchors,
  versioning, and declared invalidation metadata;
- construction owns template nodes, parentage, keys, and structural-region
  descriptors, while runtime identities and mutable state are created later;
- invalidation names are experimental instrumentation labels rather than a
  frozen public flag layout;
- production execution must not require a parser, browser, VM, or JavaScript
  runtime.

That baseline is sufficient for a hand-authored construction fixture. No new
external source or dependency is required. This unit exists separately from
transactions so runtime convenience cannot silently determine the upstream IR.

## Owned responsibility

`fenestra-ui-ir` owns the following unpublished prototype contracts:

- a supported schema format version;
- numeric `ComponentTypeId`, `PropertyId`, `TemplateNodeId`,
  `StructuralRegionId`, and `SourceId` values with explicit lookup scopes;
- half-open byte-range `SourceSpan` anchors with a distinct synthetic variant;
- a closed bootstrap value vocabulary: boolean, signed 32-bit fixture scalar,
  RGBA8, and the exact input-policy values `Accept` and `Ignore`;
- component property schemas containing a type, default value, source span,
  and declared invalidation set;
- one construction program containing template nodes and keyed structural
  regions;
- validation into an immutable representation with deterministic iteration;
- typed validation errors that retain the source span responsible for failure.

The invalidation vocabulary contains `structure`, `style-match`, `intrinsic`,
`layout`, `semantics`, `hit-test`, `paint`, `composition`, and `surface` in one
stable iteration order for experiment artifacts. The representation of the set
is private and replaceable.

Component identity is `(SchemaVersion, ComponentTypeId)`, and property identity
is `(SchemaVersion, ComponentTypeId, PropertyId)`. Template-node and region IDs
are scoped to one construction program. `SourceId` is scoped to the source
bundle supplied by the fixture. Numeric zero is a valid ID, never a sentinel.
All IDs and byte offsets use `u32`; keyed member keys use `u64`. None are
registry assignments, serialized ABI
promises, runtime identities, or trace correlation IDs.

A concrete source span is the half-open byte range `[start, end)`, and an empty
range is valid. `SourceId` is only an opaque diagnostic namespace token in this
unit: validation does not receive source contents, resolve filenames, or check
an ID or byte offset against an external catalog.

The signed fixture scalar has ordinary `i32` equality and deliberately carries
no units or layout semantics. RGBA8 is four equality-comparable bytes without a
color-space or premultiplication promise. Input policy is fixture data and does
not imply a platform capability result.

## Construction fixture model

The provisional program uses explicit records rather than markup syntax:

```text
SchemaManifest
  -> ComponentSchema
       -> PropertySchema

ConstructionProgram
  -> TemplateNode
       -> initial typed property assignments
       -> ordered ChildSlot::Static or ChildSlot::Region entries
  -> StructuralRegion
       -> owner node
       -> repeat-body template root
       -> ordered initial u64 keys

validate_and_link(manifest, construction)
  -> ValidatedConstruction
```

Each node's child-slot vector defines exact order among static children and
regions. Each region's key vector defines exact initial member order. This
makes an empty region and multiple adjacent regions positionable without an
index inferred from unrelated node declarations. A region is placed exactly
once in its declared owner's child sequence and names one validated repeat-body
template root. Each initial key instantiates that template as a direct child of
the owner. A future keyed insert can therefore use the same validated factory
instead of inventing a parallel runtime construction path. Keys are `u64` and
unique only inside one region.

The repeat body may contain static descendants and nested regions. Its template
root belongs to exactly one region definition and is not an initially live node
by itself. Runtime `NodeId` values are minted separately for every instantiated
key.

An initial property assignment identifies a property in the target node's
component schema and supplies a typed value and span. Missing assignments use
the schema default. This is construction initialization, not a style rule or
runtime mutation.

Exactly one root is required by this bootstrap fixture. That is not a global
decision about fragments, portals, multiple windows, or future construction
programs.

## Invariants

Validation fails closed unless all of these conditions hold:

1. The manifest uses the supported `SchemaVersion`. The construction header
   uses the supported `ConstructionFormatVersion` and references that same
   schema version.
2. Component IDs are unique; property IDs are unique within their component.
3. Every property default matches its declared bootstrap value type and has a
   non-empty invalidation set.
4. Every initial assignment names a property owned by the node's component,
   has the declared type, and appears at most once per node.
5. Node and region IDs are unique, and every component, static child, region,
   owner, and repeat-body template reference resolves.
6. Every node except the root has exactly one owner through a static child slot
   or repeat-body declaration. There is exactly one program root, and template
   ownership is acyclic.
7. Every region is placed exactly once under its declared owner, and no two
   initial keys of one region are equal.
8. Every byte span has `start <= end`; synthetic spans need no numeric sentinel.

Manifest and construction headers, component, property, node, initial-property,
child-slot, region, and initial-key records each carry a span. A duplicate
reports the second declaration; a bad reference reports the referencing record;
a root-count error reports the construction header; and a cycle reports the
edge that first closes it.

Validation reports the first error in this deterministic traversal: headers,
components and their properties in declaration order, nodes and their contents
in declaration order, regions and initial keys in declaration order, then a
depth-first ownership walk using node declaration order, child-slot order, and
initial-key order. Lookup tables may accelerate validation but never choose the
diagnostic.

The exact provisional error kinds are:

```text
unsupported-schema-version
unsupported-construction-format
schema-version-mismatch
invalid-source-span
duplicate-component
duplicate-property
property-default-type-mismatch
empty-property-invalidation
duplicate-node
duplicate-initial-property
unknown-initial-property
initial-property-type-mismatch
duplicate-region
missing-component
missing-static-child
missing-region
missing-region-owner
region-owner-mismatch
duplicate-region-placement
missing-region-template
duplicate-node-owner
invalid-root-count
ownership-cycle
unplaced-region
duplicate-region-key
```

Within one record, checks use span, identity, references, then payload order;
the taxonomy above breaks ties inside one category. Tests depend on the typed
error kind and span, not prose formatting. Reachability
is not a separate error: with resolved references and exactly one owner for
every non-root node, a disconnected component is either another root or an
ownership cycle.

## Non-goals and replacement boundary

This unit does not add:

- runtime `NodeId` or future `FragmentId`, mutable property slots, mutation
  logs, transactions, generations, rollback, or projection state;
- a style program, matching, selectors, precedence, inheritance, tokens,
  animation, or computed style;
- `.fen`, `ui!`, a parser, proc macros, code generation, reactive expressions,
  development reload, or serialized artifacts;
- arbitrary property names, `Any` values, a universal node, DOM mutation, or
  browser recovery behavior;
- component child-type constraints, events, portals, semantics, geometry,
  layout, scene, renderer, GPU, platform, or native-resource types;
- a stable API, ABI, version migration policy, or facade re-export.

EXP-0007 must validate and evolve these schemas before either authoring route is
accepted. WU-0007 adds a distinct provisional style program before the headless
spine; it does not expand this unit. The closed value vocabulary and numeric IDs
are disposable experiment choices. Non-empty invalidation is required only for
the mutable fixture properties in this unit, not every future schema record.

## Tests written before behavior

1. A minimal root, static child, initial property overrides, and empty and
   populated keyed regions validate into immutable, deterministic records.
2. Unsupported and mismatched versions fail with typed errors.
3. A table-driven malformed-fixture corpus covers every listed validation kind
   and asserts the offending span, including duplicate and unknown initial
   properties, duplicate region placement, and an unplaced region.
4. Duplicate component, property, node, and region IDs fail.
5. Missing component, static-child, region, owner, and repeat-body references
   fail.
6. Defaults and initial properties with the wrong type fail.
7. Empty invalidation and inverted source spans fail.
8. Missing roots, multiple roots, multiple owners, and ownership cycles fail.
9. Missing, repeated, or mismatched region placement and duplicate keys fail.
10. Invalidation union and iteration cover all nine labels deterministically.
11. Diagnostics retain the offending source anchor.
12. Two regions among static children preserve exact placement, including when
    either region is empty.
13. Same local property IDs in different components and same template and region
    IDs in separately validated programs do not collide across their scopes.
14. Numeric zero is accepted for every ID type.
15. Two failures in one validation stage select the first declaration-order
    error.

## Verification and exit

The unit passes locally only after:

```text
cargo fmt --all -- --check
cargo clippy -p fenestra-ui-ir --all-targets --all-features --locked -- -D warnings
cargo test -p fenestra-ui-ir --all-targets --all-features --locked
RUSTDOCFLAGS="-D warnings" cargo doc -p fenestra-ui-ir --no-deps --locked
```

Workspace tests, dependency direction, `publish = false`, `forbid(unsafe_code)`,
ASCII, diff cleanliness, and the 400-line file limit are also required. Passing
this unit proves only that one provisional hand-authored construction fixture
can be validated. It does not prove authoring ergonomics, runtime correctness,
style semantics, compatibility, performance, or any feasibility gate.
