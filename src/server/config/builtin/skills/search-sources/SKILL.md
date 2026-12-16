---
name: search-sources
description: The one list of every name the `search` tool accepts, with what each is good for, so a provider is picked without a trial.
---

# search-sources

`search` takes exactly one `provider` per call. The tool's own description names no source beyond the shape of the name; this file is the list.

Three shapes of name:

1. A bare engine name walks result pages in a real browser tab: slower, and the only shape that renders JavaScript or clears a cookie wall.
2. An `HTTP:` name reads one plain request: fast, no browser, and the answer is exactly one batch.
3. An `IMAGE:` name answers captioned pictures: the file, and the page that shows it.

## Text engines (browser build only)

- `google`: the widest index for general questions, English especially.
- `bing`: a general index, cheaper to reach than Google and rarely gated.
- `baidu`: the Chinese web; the name for Chinese-language pages.

## Text sources over plain HTTP

- `HTTP:google`: Google's result page read raw, `limit` links. Fast and browserless, and the one most likely to answer a verification page instead of results; the error says so plainly.
- `HTTP:bing`: Bing's result page read raw, `limit` links. The most reliable of the three: the first response already carries every card.
- `HTTP:baidu`: Baidu's result page read raw. Answers a verification page from many hosts; name it only when a browser is unavailable.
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
- `IMAGE:bing`: Bing's image search through a browser tab; the only general web picture search here, and the widest reach.

## Picking one

1. A picture: an `IMAGE:` name, by subject.
2. A paper: `HTTP:pubmed` for medicine and biology, `HTTP:arxiv` for preprints.
3. A page on the open web: an engine. The bare name walks pages; the `HTTP:` form reads one response and returns `limit` links.
4. One call, one source. A question that wants several is several calls.