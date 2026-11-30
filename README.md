![Manbitna · منبتنا](brand/export/social-preview.png)

# منبتنا · Manbitna

Manbitna is an Arabic-first school operations and communication platform for independent Islamic schools. The founding pilot is a full-time school in Algeria. Product domain: `manbitna.com`.

## Specifications (Spec Kit)

Work in this repository follows [GitHub Spec Kit](https://github.com/github/spec-kit). Start with
[AGENTS.md](AGENTS.md).

- [Feature specs and build order](specs/README.md): eight features from sign-in to school onboarding
- [Constitution](.specify/memory/constitution.md): the project-wide rules every feature follows
- [Technical direction](docs/Technical-Brainstorm.md): chosen stack, free-tier budget and main risks

## Product brief (background)

- [Editable product specification](docs/Manbitna-Product-Spec.md)
- [Product specification for review (PDF)](docs/Manbitna-Product-Spec.pdf)
- [Arabic director’s brief (PDF)](docs/Manbitna-Director-Brief-AR.pdf)

## School-day walkthrough

Open [the standalone walkthrough](demo/Manbitna-Walkthrough.html) locally in a browser and select **جولة العرض**. It uses fictional records. Cover assignments, attendance, parent messages and tuition payments carry across screens in the same browser. Select **إعادة ضبط العرض** to start again.

The [editable screen source](demo/source/) includes the Arabic fonts and brand assets. For a local preview, run `python3 -m http.server 8000 --directory demo/source` from the repository root and open `http://localhost:8000`.

## Brand

The colour choice is open for review with the director.

- [Master icon and lockup sources](brand/source/): `mark.svg`, `lockup-ar.svg`, `lockup-lat.svg`. The wordmarks are live Readex Pro text marked `draft` until the typeface decision (FR-011).
- [Generated asset set](brand/export/): icons, lockups, favicons, app icons, store graphics and email headers. Regenerate with `cargo run -p brand -- export`; CI runs `cargo run -p brand -- check`.
- Previous identity, kept for reference: [palette comparison](brand/archive/Manbitna-Colour-Studies.png), [brand guide](brand/archive/Manbitna-Brand-Guide.pdf) and [preview](brand/archive/Brand-Preview.png), [downloadable kit](brand/archive/Manbitna-Brand-Kit.zip), [GitHub images](brand/archive/github/).
