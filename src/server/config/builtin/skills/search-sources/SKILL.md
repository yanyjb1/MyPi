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

## Picking one

1. A picture: an `IMAGE:` name, by subject.
2. A paper: `HTTP:pubmed` for medicine and biology, `HTTP:arxiv` for preprints.
3. A page on the open web: an `HTTP:` engine for one quick batch; to browse a search engine's own result page, open it with the `browser` tool.
4. One call, one source. A question that wants several is several calls.
