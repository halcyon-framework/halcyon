![Halcyon — sunrise over the city](docs/images/readme/halcyon-github-hero.webp)

### A retained-mode, GPU-accelerated UI framework for building feature-rich applications in Rust.

[![crates.io](https://img.shields.io/crates/v/halcyon-rs)](https://crates.io/crates/halcyon-rs)
[![License](https://img.shields.io/badge/license-MIT-green)](https://github.com/halcyon-framework/halcyon/blob/master/LICENSE)
![Status](https://img.shields.io/badge/status-beta-yellow)
![Development](https://img.shields.io/badge/development-active-green)

Halcyon is grounded in applied software engineering, with an emphasis on practical application development, predictable behavior, and maintainable architecture.

Halcyon is designed for native and browser applications, from ordinary interfaces to complex, data-intensive workspaces. No high-end GPU is required for everyday UI.

[Website](https://halcyon-framework.org/) · [Live Showcase](https://halcyon-framework.org/showcase) · [Documentation](https://github.com/halcyon-framework/halcyon/blob/master/docs/guide/index.md) · [Philosophy](https://github.com/halcyon-framework/halcyon/blob/master/PHILOSOPHY.md) · [Design Rationale](https://github.com/halcyon-framework/halcyon/blob/master/docs/guide/design-rationale.md) · [crates.io](https://crates.io/crates/halcyon-rs)

## Rust beyond systems programming

**The software people use every day deserves the same engineering attention as the systems running underneath it.**

Halcyon is intended to make Rust a practical choice for everyday application development, from small personal tools to complex enterprise workspaces. This includes content management systems (CMS), ERP and CRM applications, administrative interfaces, interactive websites, document and knowledge systems, analytical tools, and ZeroUI or agent-oriented applications that need rich visual presentation when appropriate.

Tables, trees, forms, editors, menus, navigation, text selection, and predictable interaction are just as important to this direction as advanced GPU rendering. The aim is not to deliver ready-made business systems, but to give application developers a coherent UI foundation on which to build them.

Read [PHILOSOPHY.md](PHILOSOPHY.md) for the reasoning behind this application focus and the broader opportunity for Rust.

<table width="100%">
  <tr>
    <td align="center" valign="top" colspan="2">
      <a href="docs/images/readme/todo.webp"><img src="docs/images/readme/todo.webp" width="100%" alt="TODO"></a><br>
      <sub>TODO</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <a href="docs/images/readme/showcase-inputs-and-controls.webp"><img src="docs/images/readme/showcase-inputs-and-controls.webp" width="100%" alt="Inputs and Controls"></a><br>
      <sub>Inputs and Controls</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <a href="docs/images/readme/showcase-property-editor.webp"><img src="docs/images/readme/showcase-property-editor.webp" width="100%" alt="Property Editor"></a><br>
      <sub>Property Editor</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <a href="docs/images/readme/showcase-tree-view.webp"><img src="docs/images/readme/showcase-tree-view.webp" width="100%" alt="Tree View"></a><br>
      <sub>Tree View</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <a href="docs/images/readme/showcase-list-view.webp"><img src="docs/images/readme/showcase-list-view.webp" width="100%" alt="List View"></a><br>
      <sub>List View</sub>
    </td>
  </tr>
</table>

Halcyon is in beta and is now undergoing stabilization, API refinement, and broader platform validation. Public APIs and integration requirements can change between releases.

## Getting started

Run the View-based counter from the `0.298.0-beta` Halcyon source checkout:

~~~sh
cargo run --locked -p halcyon-rs --example hello_world
~~~

[Getting started](docs/guide/getting-started.md#current-source-your-first-native-application)
shows the complete program, explains its declared handler and label source, and turns it into
a separate Cargo application using the current source API. The
[published-package recipe](docs/guide/getting-started.md#published-package-native-and-web)
keeps its own exact version and native/Web commands.

For the larger widget demonstration, close the counter and run Showcase:

~~~sh
cargo run --locked -p halcyon-rs --example showcase
~~~

The published Rust package is [halcyon-rs](https://crates.io/crates/halcyon-rs), and the library is named `halcyon`. See crates.io for the current beta and installation command.

Import windowing types through `halcyon::winit` to use the framework's windowing dependency on both native and WebAssembly targets.

- [Documentation index](docs/guide/index.md)
- [Project philosophy](PHILOSOPHY.md)
- [Design philosophy and architectural rationale](docs/guide/design-rationale.md)
- [Roadmap](ROADMAP.md)
- [Web Showcase](examples/web_showcase/README.md)
- [Control Room: five native and browser desktop sheets](examples/control_room/README.md)
- [Web Touch Input](examples/web_touch_input/README.md)
- [Wireframe native editor and Rust API](tools/wireframe/README.md)

## Platform support

Halcyon has been developed and tested primarily on macOS, with Windows 10 being the second most extensively tested platform.

Linux has received comparatively little testing so far. This is a known limitation of the current beta, and broader cross-platform testing and validation remain important areas for further development.

## Development history

Halcyon has been in active development since November 2025. It was originally developed for my own use, with no plans for a public release. Its development priorities were driven by the needs of my own projects. The decision to make it open source came much later.

Halcyon was first released publicly on November 25, 2026. This repository originally started with a public source snapshot, not the first development commit. To make the earlier engineering history accessible, the private development history has been imported as a sanitized archival reconstruction.

The import preserves the original authorship, author and committer dates, commit relationships, development milestones and historical tags. Private working material and client-specific information are excluded; selected historical passages and commit messages are sanitized. The MIT license was extended to the retained historical code during archive preparation in November 2026, with applicable third-party notices supplied where needed. This is not a claim that the historical snapshots were public or licensed under MIT at the time they were originally created.

The imported commit IDs differ from the original IDs starting with the first commit, because Git commit identity depends on the recorded tree and parent IDs. The original cryptographic signatures remain with the original private history; they cannot certify the reconstructed objects. All imported commits and annotated tags carry new maintainer signatures, created during archival preparation. These signatures authenticate the reconstruction, not the original historical objects or their signing dates. The existing public commits and their signatures have not been rewritten.

[HISTORY.md](https://github.com/halcyon-framework/halcyon/blob/master/HISTORY.md) remains the unchanged chronological record of the original private master history. [HISTORY-MAP.tsv](https://github.com/halcyon-framework/halcyon/blob/master/HISTORY-MAP.tsv) maps each original commit ID in that record to its imported equivalent. The historical snapshots document the development process; they are not newly qualified or supported releases.

## Participation

Ideas, feature requests, suggestions, bug reports, technical questions, and constructive criticism are very welcome.

I am particularly interested in real-world use cases, what developers find useful, what is missing, and what could be improved. Feedback helps shape Halcyon's development, although not every suggestion can be implemented, and no particular delivery timeline is guaranteed.

Feel free to share your thoughts through [GitHub Issues](https://github.com/halcyon-framework/halcyon/issues).

Halcyon is developed and maintained by its founder, [Andrey Gubarev](https://github.com/agubarev), with extensive AI assistance. It has one human maintainer. External pull requests are not accepted at this time.

See the [FAQ](docs/guide/faq.md) and [CONTRIBUTING.md](CONTRIBUTING.md) for further information about the development and participation model. For community conduct and vulnerability reporting, see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md).

## License

Halcyon is licensed under the [MIT License](LICENSE). Bundled third-party code and assets retain their own licenses; see [Third-party notices](docs/THIRD-PARTY-NOTICES.md).

## Support Halcyon

If you would like to support the ongoing development and maintenance of Halcyon, you can do so through [GitHub Sponsors](https://github.com/sponsors/agubarev).

Sponsorship is voluntary and does not confer influence over project decisions, priority support, or a commitment to deliver particular features.
