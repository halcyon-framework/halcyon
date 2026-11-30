# Philosophy

**Rust should be a practical choice for the software people use every day.**

Not just the systems running underneath it. Not just specialized tools for
engineers. The applications through which people organize their work, manage
information, make decisions, and run businesses.

Halcyon is a retained-mode, GPU-accelerated UI framework for building
feature-rich applications in Rust. Its development is grounded in applied
software engineering, with an emphasis on practical application development,
predictable behavior, and maintainable architecture.

## Ordinary software deserves serious engineering

A well-designed application does not have to be extraordinary to be valuable.
Consider a content management system, an inventory application, a document
editor, or the administrative interface through which someone spends most of
their working day.

The difficult questions are often remarkably ordinary. Can a person select
several records and edit them without losing context? Does a form preserve its
unfinished work when related data changes? Can a table remain useful as its
contents grow? Does the keyboard behave consistently? Can an application add
new features without making its existing behavior increasingly fragile?

These details are not incidental to application development. Together, they
determine whether an application is pleasant to use and sustainable to
maintain. A framework should help developers solve those problems rather than
make each application solve them independently.

## A wider place for Rust

Rust is an attractive language for systems whose correctness, performance, and
long-term maintainability matter. Those considerations are equally relevant
to the applications people interact with.

Enterprise application development has long benefited from established
ecosystems such as Java and .NET. Their significance goes beyond the languages
themselves: they give developers practical ways to build, organize, distribute,
and maintain business software.

Rust deserves to be considered in that same application landscape. An
enterprise application is not simply a database with a graphical front end.
It is a system of information, actions, relationships, and evolving workflows.
The interface is an essential part of that system.

The opportunity is to make Rust a natural candidate for such applications,
including those for which a development team might otherwise choose a
traditional enterprise or web application stack. Halcyon is intended to
contribute to that opportunity at the UI layer.

This is not a proposal to replace other languages, ecosystems, or established
application architectures. Nor does it require every application to be written
entirely in Rust. It is about giving developers a credible additional choice.

## The application landscape

The intended scope extends from modest, focused applications to sophisticated
professional workspaces. Examples of where Halcyon could be useful include:

- Content management systems (CMS), from simple website content editors to
  complex editorial, publication, and content administration workflows.
- Enterprise resource planning (ERP), customer relationship management (CRM),
  inventory, accounting, and other line-of-business applications.
- Administrative interfaces, operational dashboards, workflow systems, and
  tools for managing complex data.
- Interactive websites and browser applications, particularly those with rich
  application-like interfaces.
- Document readers, knowledge systems, technical documentation workspaces,
  editors, and information-intensive applications.
- Trading, financial analysis, monitoring, and other applications that work
  with continuously changing data.
- Everyday personal and consumer applications, including small utilities
  that should not require a disproportionate amount of UI infrastructure.
- ZeroUI and agent-oriented systems, where the primary interaction may happen
  without a conventional graphical interface, but people still need a clear,
  trustworthy presentation of information, decisions, and available actions.

These are directions for application development, not a catalog of ready-made
Halcyon products. Halcyon does not provide an ERP, CMS, database, web server,
business process engine, or agent runtime. The application and its other
dependencies own those responsibilities.

Nor is a GPU-rendered interface necessarily the right choice for every website.
Search-engine discoverability, accessibility, content delivery, and other
deployment requirements must be considered on their own merits.

## Graphics and application development belong together

There is considerable value in sophisticated graphics, custom visualization,
and visually expressive interfaces. Halcyon's rendering architecture is
deliberately intended to accommodate them.

But a framework's graphical capabilities should not come at the expense of
ordinary application behavior. A chart and the form used to configure it are
parts of the same application. So are a 3D viewport and its property inspector,
or a document viewer and its navigation tree.

The aim is to make these elements work together through a coherent architecture,
rather than treat conventional controls and advanced graphics as separate
worlds that applications have to reconcile.

Native and browser presentation are part of the same direction. Where practical,
developers should be able to reuse their Rust application structure and UI
composition across those environments, while respecting the actual differences
between platform capabilities and deployment requirements.

## Let applications demonstrate the framework

A widget showcase is useful for exploring individual components. A graphical
demonstration can reveal what a renderer makes possible. Neither alone
demonstrates what it takes to build and maintain an application.

Halcyon also needs reference applications with recognizable purposes and
ordinary interactions. The existing [TODO reference application](examples/todo/)
is one example: a task planner rather than a collection of disconnected widgets.

A further direction is Halcyon's own documentation. Instead of treating the
website as a separate collection of manually duplicated documentation pages,
the intention is to build a useful, repository-backed documentation workspace
with Halcyon itself.

Readers should be able to explore the actual documents and specifications,
navigate their relationships, find relevant information, and understand which
revision and authority a statement belongs to. The original Markdown documents
should remain the content authority. Reading, selection, search, and
navigation should be properties of the application, not reasons to maintain a
second documentation corpus.

This would serve an actual need of the project and provide a particularly
meaningful application-development example. Its longer-term direction includes
document annotations and discussions. Those capabilities remain planned; the
existing repository documentation and read-only Markdown viewer are their
starting point, not evidence that the complete workspace already exists.

The [roadmap](ROADMAP.md) records this direction separately from the
framework's implemented capabilities.

## Engineering for continued use

Halcyon places particular importance on predictable ownership, stable identity,
explicit actions, composable interfaces, and well-defined boundaries between
application data and the UI. The reason is practical: an application should be
able to grow without becoming more difficult to understand at every step.

These principles do not eliminate the need for application engineering. They
are intended to make it possible to concentrate that engineering on the
application's actual purpose.

Halcyon is currently in beta, with development focused on stabilization, API
refinement, and broader platform validation. The scope described here is a
development philosophy and a direction for the framework, not a claim that it
is already suitable for every listed domain, a guarantee of production
readiness, or a commitment to a release schedule. Its capabilities must be
established by implementation and verification.

For the architectural reasoning behind this approach, read the
[design philosophy and architectural rationale](docs/guide/design-rationale.md).
For the current framework and its verification boundaries, start with the
[documentation index](docs/guide/index.md). This document is explanatory and
non-binding; the governing specifications retain their declared authority.
