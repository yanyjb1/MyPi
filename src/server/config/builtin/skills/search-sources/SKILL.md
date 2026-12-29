---
name: search-sources
description: The one list of every name the `search` tool accepts, with what each is good for, so a provider is picked without a trial.
---

# search-sources

`search` takes exactly one `provider` per call. The tool's own description names no source beyond the shape of the name; this file is the list.

Two shapes of name:

1. An `HTTP:` name reads one plain request: fast, no browser, and the answer is exactly one batch.
2. An `IMAGE:` name answers captioned pictures: the file, and the page that shows it.

## Text sources over plain HTTP

- `HTTP:public`: general web search. Queries `bing`, `google`, `duckduckgo`, `exa`, `keenable`, and `baidu` in parallel, deduplicates URLs, ranks by cross-engine consensus, and tags each hit with the source(s) that returned it. Individual engine failures (rate limits, captchas, timeouts) are skipped silently.
- `HTTP:hackernews`: Hacker News stories via Algolia's public keyless API. Reach for it for engineering discussions.
- `HTTP:pubmed`: biomedical literature, `limit` citations. Two calls per query: the identifier list, then a citation for each. Reach for it when the query names a disease, a drug, a gene, or an author.
- `HTTP:arxiv`: preprints in physics, mathematics, computer science, quantitative biology, `limit` entries. Reach for it for a method or a theorem rather than clinical evidence.

## Image sources

- `IMAGE:wikimedia`: Wikimedia Commons, the encyclopedic commons; widest coverage of named things.
- `IMAGE:openverse`: openly licensed work from many sources, for a picture that may be republished.
- `IMAGE:nasa`: space and earth imagery from NASA's library.
- `IMAGE:europe_pmc`: captioned figures inside open-access biomedical papers; costs a full-text fetch per paper.
- `IMAGE:openi`: captioned figures from open-access biomedical papers, indexed by NLM.
- `IMAGE:met`: the Metropolitan Museum's collection photographs and artwork.
- `IMAGE:sciencebase`: pictures attached to USGS earth-science records.
- `IMAGE:zenodo`: figures and supplementary pictures deposited beside papers.
- `IMAGE:inaturalist`: wildlife photographs as observers recorded them in the field.
- `IMAGE:gbif`: specimen and field photos from biodiversity collections; best when the query is a species name.
- `IMAGE:pubchem`: one 2D chemical structure drawing per compound the query names.

## Picking one

1. A page on the open web: use `HTTP:public` first so every general-web source runs in parallel with deduplication and source tags, instead of trying engines one by one.
2. Engineering discussions: `HTTP:hackernews`.
3. A paper: `HTTP:pubmed` for medicine and biology, `HTTP:arxiv` for preprints.
4. A picture: an `IMAGE:` name, by subject.
5. One call, one source; to browse a result page directly, open it with the `browser` tool.
