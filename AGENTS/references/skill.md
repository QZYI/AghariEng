Engineering and design standard for TypeScript and React code. Use whenever writing, refactoring, reviewing or scaffolding anything in TS, TSX or React, including small components, hooks, API clients, state, and UI styling, even if the user does not mention quality or architecture. Enforces modular OOP domain code, thin function components, no AI slop, no singletons or dead code, and distinctive non-generic UI.

TS/React Craft

Write code a strong senior engineer would approve on first review: every line has a reason, each change has an obvious home, and the UI looks like it was designed for this product.

Precedence
The user's explicit instruction.
The existing codebase's conventions. Match them in code you touch; report conflicts with this skill instead of rewriting unasked.
This skill.
Workflow
Read before writing. Open the files you will change, their callers, package.json and tsconfig.json. Search for an existing class, hook, component or utility that already does the job.
Name the change axis. In one or two sentences: what is likely to vary (data source, pricing rule, export format) and which layer owns it.
Write the smallest complete change. No features, options or layers nobody asked for. Complete means no TODO, stubs or mock data posing as real.
Verify. Run typecheck, lint, tests and knip. For UI, look at it rendered at narrow and wide widths if you can.
Report honestly. Say what changed, what you assumed, and what you could not run.

Never make a check pass by weakening it: no new eslint-disable, @ts-ignore, any, loosened config, skipped or rewritten test. If a rule is wrong for a case, explain it and ask.

Architecture

Dependencies point inward only.

features/<name>/
  domain/   classes, abstract contracts, types. No React, DOM or fetch.
  data/     gateways implementing domain contracts. All I/O lives here.
  ui/       function components and hooks. Rendering and interaction only.
app/        composition root: the one place concrete classes are constructed.
shared/     code with at least two real feature consumers.
OOP for behaviour, functions for rendering. Business rules, state machines and I/O live in classes. Components are functions. The only class component is an error boundary.
Abstract class when implementations share an algorithm or state. Interface when they share only a shape.
Earn abstractions. Create a base class or interface only for a second implementation that exists now (a test fake of an I/O boundary counts) or a variation the user named.
One level of inheritance. Past abstract base to concrete class, compose instead.
Inject dependencies through constructors. Constructors assign fields and do nothing else.
Namespaces are type-only. Use them to group a class's or module's related types (Invoice.Props, Invoice.Status). They erase at build time. Group runtime code with ES modules.
Organise by feature, not by kind. No global utils/, helpers/ or types/ dumping grounds, and no barrel index.ts files inside features.

Read architecture.md before adding a class, store, gateway or feature.

Forbidden
Pattern	Do instead
Singletons: getInstance, static instance, export const api = new Api()	Construct in the composition root, pass in
Mutable module-level state	State owned by an instance
Dead code: unused exports, params, props, commented-out blocks	Delete it; git remembers
Pass-through wrappers, one-line services, IFoo/FooImpl pairs	Call the thing directly
any, !, as casts on external data	unknown plus schema validation at the boundary
enum, runtime namespace, constructor parameter properties	as const unions, ES modules, explicit fields
Boolean soup: isLoading, isError, data?	One discriminated union
catch that logs and continues, or returns a fake default	Handle it meaningfully or let it propagate
useEffect to derive state or react to a click	Compute during render; act in the event handler
Manual useMemo/useCallback by reflex when React Compiler is on	Let the compiler do it; memoise only on measured need
Index keys on reorderable lists, clickable div	Stable ids, button or a
Secrets or tokens in client code, unsanitised HTML	Keep them server-side; render text
AI slop
Comments that restate code, banner dividers, narration of your edit ("now using the new hook"), JSDoc that repeats the signature. Comment only the why the code cannot show.
Vague names: data, item, handleStuff, Manager, Helper, processData. Use the domain's words.
Defensive checks for states the types already rule out.
A second way to do something the codebase already does.
New dependencies for a few lines of work, or packages and APIs you have not confirmed exist in the installed version.
Placeholder content: "John Doe", lorem ipsum, invented statistics, console.log handlers.
Tests that assert the mock, snapshot everything, or restate the implementation.

Use this skill's AI slop rules when reviewing or cleaning up code.

Size limits

Signals to split by responsibility, not to chop mechanically: file 250 lines, function 40, component JSX 80, parameters 3, props 7, cyclomatic complexity 10.

UI

Before writing any new screen or visual component, read ui.md. Reuse the project's design system if it has one. If it has none, write a short design brief and tokens first. Untouched library defaults are not a finished design.

Project setup

assets/tsconfig.json and assets/eslint.config.js enforce much of this mechanically. Merge them into new projects. Offer them to existing projects, never overwrite.

Definition of done
Typecheck, lint, tests and knip pass, or you said which were not run.
Every new export has a consumer; every abstraction has a reason you can state.
Async UI handles pending, empty, error and success.
Keyboard works, focus is visible, contrast is sufficient, reduced motion is respected.
The diff contains nothing unrelated to the request.