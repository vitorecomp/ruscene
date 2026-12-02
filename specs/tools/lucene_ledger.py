#!/usr/bin/env python3
"""Build the feature ledger of ruscene from the Lucene sources.

ruscene is complete when every Lucene feature exists and behaves like Java Lucene
(specs/00-decisions.md, D01). Lucene publishes no list of its features, so this tool
derives one from the pinned Lucene release:

  type       a public, concrete class of a behaviour family (a query, a token filter, ...)
  extension  a public abstract class or interface of a behaviour family (an extension point)
  name       a component that Lucene loads by name through its service files
             (analysis factories, codecs and per-field formats, sort field providers)
  operation  a public method of a hub type such as IndexWriter or IndexSearcher

Every other Lucene type is listed in lucene-types.tsv with the role `support`, `internal`
or `tool` and carries no obligation of its own.

The tool then looks at the ruscene sources and records, for every ledger row, whether an
item with the same name exists. That is a name match and nothing more: it does not show
that the behaviour is right. The states `verified` and `deviation` come from the oracle
manifest and the deviation register (specs/07-conformance.md). Neither exists yet, so the
tool writes only `absent` and `named`. Work package E0-07 connects them.

Inputs
  --lucene PATH       checkout of apache/lucene at the pinned tag (releases/lucene/10.6.0)
  --ruscene PATH      checkout of ruscene (default: the repository this script lives in)
  --downstream PATH   optional: rucene-search's specs/data/lucene-usage.tsv, to tag every
                      type with the engine-contract level at which rucene-search needs it.
                      The tool keeps the four columns it needs in rucene-search-levels.tsv,
                      next to its outputs, and reads that snapshot when the option is absent.
                      A run therefore needs no checkout of rucene-search.
  --out DIR           where the TSV files go (default: specs/data)
  --update-doc FILE   rewrite the generated regions of this markdown file (repeatable)

Outputs (in --out)
  lucene-modules.tsv   one row per Lucene source module
  lucene-types.tsv     one row per top-level Lucene type
  feature-ledger.tsv   one row per feature (type, extension, name, operation)
  lucene-names.tsv     one row per component registered by name
  ruscene-types.tsv    one row per type name found in ruscene, with its Lucene namesake
  rucene-search-levels.tsv   the snapshot described under --downstream (only written when
                             the option is given)

A generated region of a markdown file is delimited by the HTML comments
  <!-- generated:NAME:begin -->   and   <!-- generated:NAME:end -->

Example, from the repository root:

  git clone --depth 1 --branch releases/lucene/10.6.0 \\
      https://github.com/apache/lucene target/lucene-src
  python3 specs/tools/lucene_ledger.py --lucene target/lucene-src \\
      --update-doc specs/README.md --update-doc specs/02-scope.md \\
      --update-doc specs/03-baseline.md --update-doc specs/04-feature-ledger.md \\
      --update-doc specs/08-plan-engine.md --update-doc specs/09-plan-breadth.md

The revision that the tables state is the HEAD of --ruscene. It carries the suffix
`+changes` when files under src/ differ from that commit.

The tool exits with status 1 when it assigns a type to a work package that the plan
documents do not declare.
"""
import argparse
import collections
import os
import re
import subprocess
import sys

LUCENE_PREFIX = 'org.apache.lucene.'
DOWNSTREAM_SNAPSHOT = 'rucene-search-levels.tsv'

# ---------------------------------------------------------------------------------------
# Modules. One entry per Lucene source module: the crate that holds it in the workspace
# (D04), the plan lane (D05), and the form in which it is ported (D03).
# ---------------------------------------------------------------------------------------
MODULES = collections.OrderedDict([
    ('core', ('ruscene-core', 'E', 'port', 'Index writer and readers, codecs, storage, search, analysis base, documents, geometry, and utilities')),
    ('analysis-common', ('ruscene-analysis-common', 'A', 'port', 'Analyzers, tokenizers, and filters in 40 language packages, plus generic components')),
    ('analysis-icu', ('ruscene-analysis-icu', 'A', 'adapted', 'ICU normalization, folding, transliteration, collation, and rule-based tokenization')),
    ('analysis-kuromoji', ('ruscene-analysis-kuromoji', 'A', 'adapted', 'Japanese morphological analysis with its dictionary')),
    ('analysis-morfologik', ('ruscene-analysis-morfologik', 'A', 'adapted', 'Dictionary-based lemmatization for Polish and Ukrainian')),
    ('analysis-nori', ('ruscene-analysis-nori', 'A', 'adapted', 'Korean morphological analysis with its dictionary')),
    ('analysis-opennlp', ('ruscene-analysis-opennlp', 'A', 'adapted', 'Sentence detection, tokenization, tagging, chunking, lemmatization, and name finding from OpenNLP models')),
    ('analysis-phonetic', ('ruscene-analysis-phonetic', 'A', 'adapted', 'Phonetic encoders and filters')),
    ('analysis-smartcn', ('ruscene-analysis-smartcn', 'A', 'adapted', 'Simplified Chinese segmentation with its dictionary')),
    ('analysis-stempel', ('ruscene-analysis-stempel', 'A', 'adapted', 'Polish stemming with its stemmer table')),
    ('backward-codecs', ('ruscene-backward-codecs', 'C', 'port', 'Codecs of earlier Lucene releases, to read older indices')),
    ('benchmark', ('ruscene-benchmark', 'T', 'adapted', 'Benchmark runner driven by algorithm files, and quality (TREC) evaluation')),
    ('benchmark-jmh', ('ruscene-benchmark-micro', 'T', 'adapted', 'Micro-benchmarks of hot kernels')),
    ('classification', ('ruscene-classification', 'Q', 'port', 'Document classifiers')),
    ('codecs', ('ruscene-codecs', 'C', 'port', 'Alternative codecs: SimpleText, block-tree with ordinals, bloom, direct, FST, uniform-split, and a bit-vector format')),
    ('core.tests', ('-', '-', 'not ported', 'A test of the Java module system')),
    ('demo', ('ruscene-demo', 'T', 'adapted', 'Example programs')),
    ('expressions', ('ruscene-expressions', 'Q', 'adapted', 'Arithmetic expression language over document values')),
    ('facet', ('ruscene-facet', 'Q', 'port', 'Taxonomy, sorted-set, range, and association faceting, drill-down, and drill-sideways')),
    ('grouping', ('ruscene-grouping', 'Q', 'port', 'Result grouping and collapsing')),
    ('highlighter', ('ruscene-highlighter', 'Q', 'port', 'Plain, unified, fast-vector, and match highlighters')),
    ('join', ('ruscene-join', 'Q', 'port', 'Block joins, query-time joins, and nested vector search')),
    ('luke', ('ruscene-luke', 'T', 'adapted', 'Index inspection tool')),
    ('memory', ('ruscene-memory', 'Q', 'port', 'In-memory index of a single document')),
    ('misc', ('ruscene-misc', 'Q', 'port', 'Index utilities, extra collectors, and extra directories')),
    ('monitor', ('ruscene-monitor', 'Q', 'port', 'Stored queries matched against a stream of documents')),
    ('queries', ('ruscene-queries', 'Q', 'port', 'Function queries, more-like-this, intervals, spans, and payload queries')),
    ('queryparser', ('ruscene-queryparser', 'Q', 'port', 'Classic, simple, complex-phrase, flexible, surround, and XML query parsers')),
    ('replicator', ('ruscene-replicator', 'Q', 'port', 'Index replication primitives')),
    ('sandbox', ('ruscene-sandbox', 'Q', 'port', 'Experimental queries, fields, and codecs')),
    ('spatial-extras', ('ruscene-spatial-extras', 'G', 'adapted', 'Spatial strategies on prefix trees and serialized geometries')),
    ('spatial-test-fixtures', ('ruscene-test-framework', 'T', 'adapted', 'Random geometry generators for tests')),
    ('spatial3d', ('ruscene-spatial3d', 'G', 'port', 'Geometry on the sphere and the ellipsoid')),
    ('suggest', ('ruscene-suggest', 'Q', 'port', 'Spell checkers and suggesters')),
    ('test-framework', ('ruscene-test-framework', 'T', 'adapted', 'Test support: mock directories, randomized writers, checkers, and asserting codecs')),
])

LANES = collections.OrderedDict([
    ('E', 'Engine'), ('A', 'Analysis'), ('Q', 'Query modules'), ('G', 'Spatial'),
    ('C', 'Codecs'), ('T', 'Tools'), ('-', 'Not ported'),
])

TOOL_MODULES = {'luke', 'benchmark', 'benchmark-jmh', 'demo', 'test-framework',
                'core.tests', 'spatial-test-fixtures'}

# Hub types: their public methods are features of their own (kind `operation`).
HUBS = collections.OrderedDict([
    ('org.apache.lucene.index.IndexWriter', 'index-writer'),
    ('org.apache.lucene.index.IndexWriterConfig', 'index-writer'),
    ('org.apache.lucene.index.LiveIndexWriterConfig', 'index-writer'),
    ('org.apache.lucene.index.IndexReader', 'index-reader'),
    ('org.apache.lucene.index.DirectoryReader', 'index-reader'),
    ('org.apache.lucene.index.LeafReader', 'index-reader'),
    ('org.apache.lucene.index.CheckIndex', 'index-tool'),
    ('org.apache.lucene.index.TieredMergePolicy', 'merge-policy'),
    ('org.apache.lucene.index.ConcurrentMergeScheduler', 'merge-scheduler'),
    ('org.apache.lucene.search.IndexSearcher', 'searcher'),
    ('org.apache.lucene.store.Directory', 'directory'),
    ('org.apache.lucene.document.FieldType', 'field'),
    ('org.apache.lucene.queries.intervals.Intervals', 'interval'),
])

# Modules in which every public type that no earlier rule claims belongs to one family.
MODULE_FAMILY = {
    'facet': 'facet', 'grouping': 'grouping', 'highlighter': 'highlighter', 'join': 'join',
    'monitor': 'monitor', 'classification': 'classification', 'expressions': 'expression',
    'replicator': 'replication', 'memory': 'memory-index', 'misc': 'misc',
    'spatial3d': 'spatial3d', 'spatial-extras': 'spatial',
}

LANGUAGE_PACKAGES = set(
    'ar bg bn br ca cjk ckb cz da de el en es et eu fa fi fr ga gl hi hu hy id in it lt lv ne nl '
    'no pt ro ru sr sv ta te th tr uk'.split())

DECL_RE = re.compile(
    r'^(?P<mods>(?:(?:public|protected|private|abstract|final|sealed|non-sealed|static|strictfp)\s+)*)'
    r'(?P<kind>class|interface|enum|record|@interface)\s+(?P<name>\w+)', re.M)
METHOD_RE = re.compile(
    r'^  public\s+(?:(?:static|final|abstract|synchronized|default|native)\s+)*(?:<[^>]+>\s+)?'
    r'[\w.<>\[\],? ]+?\s+(\w+)\s*\(', re.M)
NAME_CONST_RE = re.compile(r'public\s+static\s+final\s+String\s+NAME\s*=\s*"([^"]+)"')
SUPER_NAME_RE = re.compile(r'super\(\s*"([^"]+)"')
RUST_TYPE_RE = re.compile(
    r'^\s*(?:pub(?:\([a-z:]+\))?\s+)?(?:struct|enum|trait|type|union)\s+([A-Za-z_][A-Za-z0-9_]*)', re.M)
RUST_FN_RE = re.compile(r'\bfn\s+([a-z_][a-z0-9_]*)\s*[<(]')
# A bare integer of four or more digits in a rendered table: not part of a name, a
# version, or a decimal number.
BARE_INT_RE = re.compile(r'(?<![\w.`-])(\d{4,})(?![\w.`-])')


def short(package):
    return package[len(LUCENE_PREFIX):] if package.startswith(LUCENE_PREFIX) else package


# ---------------------------------------------------------------------------------------
# Lucene scan
# ---------------------------------------------------------------------------------------
def lucene_modules(root):
    base = os.path.join(root, 'lucene')
    found = []
    for name in sorted(os.listdir(base)):
        path = os.path.join(base, name)
        if not os.path.isdir(path):
            continue
        if name == 'analysis':
            for sub in sorted(os.listdir(path)):
                if os.path.isdir(os.path.join(path, sub, 'src', 'java')):
                    found.append(('analysis-' + sub, os.path.join(path, sub)))
        elif os.path.isdir(os.path.join(path, 'src', 'java')):
            found.append((name, path))
    return found


def scan_lucene(root):
    types, modules = [], collections.OrderedDict()
    for module, path in lucene_modules(root):
        facts = collections.Counter()
        src = os.path.join(path, 'src', 'java')
        for dirpath, _, files in os.walk(src):
            for f in sorted(files):
                if not f.endswith('.java'):
                    continue
                full = os.path.join(dirpath, f)
                facts['main_files'] += 1
                with open(full, errors='replace') as fh:
                    text = fh.read()
                facts['main_lines'] += text.count('\n')
                if f in ('package-info.java', 'module-info.java'):
                    continue
                name = f[:-5]
                package = os.path.relpath(dirpath, src).replace(os.sep, '.')
                kind, public, abstract = '?', False, False
                for m in DECL_RE.finditer(text):
                    if m.group('name') == name:
                        mods = m.group('mods').split()
                        kind, public, abstract = m.group('kind'), 'public' in mods, 'abstract' in mods
                        break
                tag = ''
                if '@lucene.internal' in text:
                    tag = 'internal'
                elif '@lucene.experimental' in text:
                    tag = 'experimental'
                types.append({'module': module, 'package': package, 'name': name, 'kind': kind,
                              'public': public, 'abstract': abstract, 'loc': text.count('\n'),
                              'tag': tag, 'file': full})
        test = os.path.join(path, 'src', 'test')
        for dirpath, _, files in os.walk(test):
            for f in files:
                if f.endswith('.java'):
                    full = os.path.join(dirpath, f)
                    facts['test_files'] += 1
                    with open(full, errors='replace') as fh:
                        text = fh.read()
                    facts['test_lines'] += text.count('\n')
                    facts['test_methods'] += len(
                        re.findall(r'^\s*public\s+void\s+test\w*\s*\(', text, flags=re.M))
        res = os.path.join(path, 'src', 'resources')
        for dirpath, _, files in os.walk(res):
            for f in files:
                facts['resource_bytes'] += os.path.getsize(os.path.join(dirpath, f))
        modules[module] = {'path': path, 'facts': facts}
    return types, modules


def is_analysis(module, pkg):
    return module.startswith('analysis-') or pkg.startswith('analysis') or pkg.startswith('collation') \
        or pkg.startswith('org.tartarus') or pkg.startswith('org.egothor')


def family_of(t):
    """Behaviour family of a public type, or None when the type is plumbing."""
    module, pkg, name = t['module'], short(t['package']), t['name']
    if name.endswith('Query') or name.endswith('QueryWrapper'):
        return 'query'
    if is_analysis(module, pkg):
        if pkg == 'analysis.tokenattributes' or pkg.endswith('.tokenattributes'):
            return 'token-attribute' if t['kind'] == 'interface' else None
        if name.endswith('Analyzer') or name.endswith('AnalyzerWrapper'):
            return 'analyzer'
        if name == 'TokenStream':
            return 'token-filter'
        if name.endswith('Tokenizer'):
            return 'tokenizer'
        if name.endswith('CharFilter'):
            return 'char-filter'
        if name.endswith('Filter'):
            return 'token-filter'
        if name.endswith('Stemmer'):
            return 'stemmer'
        if name.endswith('Normalizer'):
            return 'normalizer'
        if pkg.endswith('hunspell') and name in ('Hunspell', 'Dictionary', 'Suggester'):
            return 'hunspell'
        if pkg.startswith('collation'):
            return 'collation'
        if pkg.startswith('analysis.synonym'):
            return 'synonym'
        if pkg == 'analysis.payloads' and name.endswith('Encoder'):
            return 'payload-encoder'
        if name.endswith('Dictionary'):
            return 'dictionary'
        return None
    if name.endswith('Format') or name.endswith('Codec'):
        return 'format'
    if pkg == 'store' or pkg.endswith('.store'):
        if name.endswith('Directory') or name.endswith('DirectoryWrapper'):
            return 'directory'
        if name.endswith('LockFactory'):
            return 'lock'
        if name in ('IndexInput', 'IndexOutput', 'DataInput', 'DataOutput', 'ChecksumIndexInput',
                    'RandomAccessInput', 'IOContext', 'Lock', 'RateLimiter', 'ReadAdvice'):
            return 'directory'
        return None
    if name.endswith('Similarity') or pkg == 'search.similarities':
        return 'similarity'
    if name.endswith('Collector') or name.endswith('CollectorManager') or (
            pkg == 'search' and name in ('TopDocs', 'TopFieldDocs', 'ScoreDoc', 'FieldDoc', 'TotalHits')):
        return 'collector'
    if pkg == 'search' and name in (
            'Weight', 'Scorer', 'ScorerSupplier', 'BulkScorer', 'DocIdSetIterator', 'TwoPhaseIterator',
            'Scorable', 'Explanation', 'Matches', 'MatchesIterator', 'DocIdSet', 'QueryVisitor',
            'BooleanClause', 'ScoreMode'):
        return 'scoring'
    if pkg == 'search' and (name.endswith('Cache') or name.endswith('CachingPolicy')):
        return 'query-cache'
    if pkg == 'search' and name in ('SearcherFactory', 'ControlledRealTimeReopenThread', 'LiveFieldValues'):
        return 'manager'
    if name.endswith('SortField') or name == 'Sort' or pkg == 'search.comparators':
        return 'sort'
    if name.endswith('Rescorer'):
        return 'rescorer'
    if pkg.startswith('queries.function') or name.endswith('ValuesSource'):
        return 'function'
    if pkg == 'queries.intervals':
        return 'interval'
    if pkg == 'queries.payloads':
        return 'payload-function'
    if pkg == 'queries.mlt':
        return 'more-like-this'
    if module == 'queryparser':
        return 'query-parser' if name.endswith('Parser') else None
    if pkg == 'index' or pkg.endswith('.index'):
        if name.endswith('MergePolicy'):
            return 'merge-policy'
        if name.endswith('MergeScheduler'):
            return 'merge-scheduler'
        if name.endswith('DeletionPolicy'):
            return 'deletion-policy'
        if name.endswith('Reader') or name.endswith('ReaderWrapper'):
            return 'index-reader'
        if name.endswith('Manager'):
            return 'manager'
        if name in ('IndexUpgrader', 'TwoPhaseCommitTool', 'SimpleMergedSegmentWarmer'):
            return 'index-tool'
        if pkg == 'index' and name in (
                'Terms', 'TermsEnum', 'PostingsEnum', 'ImpactsEnum', 'Impacts', 'NumericDocValues',
                'SortedDocValues', 'SortedSetDocValues', 'SortedNumericDocValues', 'BinaryDocValues',
                'PointValues', 'StoredFields', 'TermVectors', 'StoredFieldVisitor', 'FloatVectorValues',
                'ByteVectorValues', 'KnnVectorValues', 'DocValuesSkipper', 'Fields', 'DocValues',
                'MultiDocValues', 'OrdinalMap', 'MultiTerms', 'Term', 'IndexCommit', 'SegmentInfos',
                'SegmentInfo', 'SegmentCommitInfo', 'FieldInfo', 'FieldInfos', 'IndexableField',
                'QueryTimeout', 'IndexSorter', 'Sorter'):
            return 'index-access'
        if module in MODULE_FAMILY:
            return MODULE_FAMILY[module]
        return None
    if pkg == 'search' and name.endswith('Manager'):
        return 'manager'
    if pkg.startswith('document') or pkg.endswith('.document'):
        if name in ('Document', 'DateTools', 'StoredValue', 'DocumentStoredFieldVisitor'):
            return None
        return 'field'
    if pkg == 'geo':
        return 'geometry'
    if pkg == 'util.automaton':
        return 'automaton'
    if pkg == 'util.fst':
        return 'fst'
    if pkg.startswith('search.spell'):
        return 'spell'
    if pkg.startswith('search.suggest'):
        return 'suggester'
    if module in MODULE_FAMILY:
        return MODULE_FAMILY[module]
    if module == 'sandbox' and (pkg.startswith('sandbox.search') or pkg.startswith('sandbox.facet')):
        return 'sandbox'
    return None


def classify(t):
    """(family, role) of a Lucene type."""
    module, pkg, name, kind = t['module'], short(t['package']), t['name'], t['kind']
    fqcn = t['package'] + '.' + name
    if module in TOOL_MODULES:
        return 'tool', 'tool'
    if not t['public'] or pkg.startswith('internal') or '.internal' in pkg:
        return '-', 'internal'
    if fqcn in HUBS:
        return HUBS[fqcn], 'hub'
    if kind == '@interface' or name.endswith('Exception'):
        return '-', 'support'
    if name.endswith('Factory') and is_analysis(module, pkg) and (
            name.endswith('FilterFactory') or name.endswith('TokenizerFactory')
            or name.endswith('CharFilterFactory')) and not t['abstract']:
        return 'analysis-factory', 'name'
    family = family_of(t)
    if family is None:
        return '-', 'support'
    if family == 'token-attribute':
        # Lucene models an attribute as an interface. What a user observes is that a token
        # carries the value, so the row is a `type` row, verified by the token recipe.
        return family, 'type'
    if t['abstract'] or kind == 'interface':
        return family, 'extension'
    return family, 'type'


def package_for(t):
    """Work package that owns a Lucene type (see specs/08-plan-engine.md and 09-plan-breadth.md).

    The order of the rules matters. A name such as `TermVectorsFormat` or `SortedDocValues`
    must reach its own rule before the broader `Vector` or `Sort` rule, or the type lands
    in a package of a later milestone and its gate can no longer close.
    """
    module, pkg, name = t['module'], short(t['package']), t['name']
    if module == 'core':
        if pkg == 'store':
            return 'E1-01'
        if pkg.startswith('codecs'):
            if 'compressing' in pkg or re.search(r'StoredFields|TermVectors', name):
                return 'E1-04'
            if re.search(r'Quantiz', name):
                return 'E6-03'
            if re.search(r'Hnsw|Vector|Knn', name) or pkg in ('codecs.hnsw', 'codecs.lucene95'):
                return 'E6-01'
            if pkg == 'codecs.lucene103.blocktree' or re.search(
                    r'Postings|Terms|SkipList|Impact|BlockTermState|TermStats|Fields(Consumer|Producer)|'
                    r'ForUtil|PostingIndexInput', name):
                return 'E1-03'
            if re.search(r'DocValues|Norms|Points|PointTree|IndexedDISI', name):
                return 'E1-05'
            return 'E1-02'
        if pkg == 'index':
            if name == 'CheckIndex':
                return 'E1-08'
            if name in ('IndexableField', 'IndexableFieldType'):
                return 'E1-07'
            if re.search(r'(?<!Term)Vector|Knn', name):
                return 'E6-01'
            if re.search(r'^(SegmentInfos?|SegmentCommitInfo|FieldInfos?|IndexFileNames|SegmentReadState|'
                         r'SegmentWriteState|IndexOptions|DocValuesType|DocValuesSkipIndexType|'
                         r'IndexFormatToo\w+|CorruptIndex\w*|CorruptSegment\w*|IndexNotFound\w*|SegmentOrder)$', name):
                return 'E1-02'
            if re.search(r'IndexUpgrader|UpgradeIndex', name):
                return 'C-01'
            if re.search(r'(DocValues|PointValues|NormValues)Writer|TermsHash|FreqProx|ParallelPostingsArray|'
                         r'ByteSlice|IndexingChain', name):
                return 'E4-01'
            if re.search(r'OrdinalMap|MultiDocValues|DocValuesSkipper', name):
                return 'E5-01'
            if re.search(r'PointValues', name):
                return 'E2-04'
            if re.search(r'SoftDeletes|DocValuesUpdate|FieldUpdates|BufferedUpdates|PendingDeletes|'
                         r'ReadersAndUpdates', name):
                return 'E4-02'
            if re.search(r'DocValues', name) and not re.search(r'Sorting', name):
                return 'E2-04'
            if re.search(r'Sort|SlowCodecReaderWrapper|DocIDMerger', name):
                return 'E4-06'
            if re.search(r'Merge', name):
                return 'E4-04'
            if re.search(r'DeletionPolicy|TwoPhaseCommit|IndexCommit|IndexFileDeleter', name):
                return 'E4-03'
            if re.search(r'ReaderManager|StandardDirectoryReader|ReaderPool', name):
                return 'E4-05'
            if re.search(r'IndexWriter|DocumentsWriter|FieldInvertState|FreqAndNormBuffer|'
                         r'PrefixCodedTerms|FlushPolicy|Flush', name):
                return 'E4-01'
            if re.search(r'StoredField|TermVectors', name):
                return 'E2-03'
            if re.search(r'Reader|Leaf|Composite|LeafMetaData|MultiBits|QueryTimeout', name):
                return 'E2-01'
            if re.search(r'Terms|Postings|Impacts|TermState|^Term$|Fields$|MultiFields', name):
                return 'E2-02'
            if re.search(r'Numeric|Sorted|Binary', name):
                return 'E2-04'
            return 'E4-01'
        if pkg.startswith('search'):
            if pkg == 'search.similarities':
                return 'E3-02'
            if pkg == 'search.comparators':
                return 'E3-05'
            if pkg == 'search.knn' or re.search(r'Knn|Vector|Hnsw', name):
                return 'E6-04'
            if re.search(r'SearcherManager|SearcherFactory|SearcherLifetime|ControlledRealTimeReopen|'
                         r'ReferenceManager|LiveFieldValues', name):
                return 'E4-05'
            if re.search(r'Point|DocValues|IndexOrDocValues|FieldExists', name):
                return 'E3-04'
            if re.search(r'Collector|TopDocs|TopField|TotalHits|ScoreDoc|FieldDoc|Sort|Comparator|HitQueue|'
                         r'Pruning|Rescorer', name):
                return 'E3-05'
            if re.search(r'Cache|CachingPolicy', name):
                return 'E3-06'
            if re.search(r'Similarity|Boolean|Disjunction|Conjunction|WAND|MaxScore|BlockMax|ReqExcl|ReqOpt|'
                         r'Boost|ConstantScore|Explanation|Impact|Disi|Statistics|DisMax', name):
                return 'E3-02'
            if name.endswith('Query') or re.search(
                    r'TermsEnum|Automaton|Phrase|Fuzzy|MultiTerm|Rewrite|Synonym|Wildcard|Prefix|Regexp|'
                    r'TermRange|TermInSet|Matches|NamedMatches', name):
                return 'E3-03'
            return 'E3-01'
        if pkg.startswith('document'):
            if re.search(r'LatLon|XY|Shape|Geo|Spatial', name):
                return 'E5-03'
            if re.search(r'Knn|Vector', name):
                return 'E6-01'
            if name.endswith('Query'):
                return 'E3-04'
            if pkg == 'document.column':
                # The column API feeds `IndexWriter.addBatch`, so it belongs with the writer.
                return 'E4-01'
            return 'E1-07'
        if pkg.startswith('analysis'):
            return 'A-01'
        if pkg == 'geo':
            return 'G-01'
        if pkg == 'util.hnsw':
            return 'E6-02'
        if pkg == 'util.quantization':
            return 'E6-03'
        if pkg == 'util.bkd':
            return 'E1-05'
        if pkg == 'internal.vectorization' or (pkg == 'util' and 'Vector' in name):
            return 'E6-05'
        return 'E1-06'
    if module == 'analysis-common':
        if pkg.endswith('hunspell'):
            return 'A-04'
        if 'snowball' in pkg:
            return 'A-05'
        if pkg.split('.')[-1] in LANGUAGE_PACKAGES:
            return 'A-03'
        return 'A-02'
    if (module == 'join' and re.search(r'Knn|Vector|Diversifying', name)) or (
            module == 'queries' and re.search(r'Knn|Vector', name)):
        # The vector parts of the query modules wait for the vector gate in a package of their own.
        return 'Q-14'
    if module == 'spatial-extras':
        # The prefix trees come first, because rucene-search needs two of them (level L3).
        # The S2 tree waits with the rest, because it needs the S2 library.
        return 'G-03' if pkg == 'spatial.prefix.tree' and not name.startswith('S2') else 'G-04'
    return {
        'analysis-phonetic': 'A-06', 'analysis-kuromoji': 'A-07', 'analysis-nori': 'A-08',
        'analysis-smartcn': 'A-09', 'analysis-stempel': 'A-10', 'analysis-morfologik': 'A-10',
        'analysis-icu': 'A-11', 'analysis-opennlp': 'A-12',
        'queries': 'Q-01', 'queryparser': 'Q-02', 'highlighter': 'Q-03', 'join': 'Q-04',
        'grouping': 'Q-05', 'suggest': 'Q-06', 'facet': 'Q-07', 'memory': 'Q-08', 'misc': 'Q-08',
        'sandbox': 'Q-09', 'monitor': 'Q-10', 'classification': 'Q-11', 'expressions': 'Q-12',
        'replicator': 'Q-13', 'spatial3d': 'G-02',
        'backward-codecs': 'C-01', 'codecs': 'C-02',
        'test-framework': 'T-01', 'spatial-test-fixtures': 'T-01', 'demo': 'T-02', 'luke': 'T-03',
        'benchmark': 'T-04', 'benchmark-jmh': 'T-05',
    }.get(module, '-')


# Work package of a single operation of a hub type, where it differs from the package of
# the type. First match wins. An operation belongs to the package that delivers the
# capability behind it, so that every row of a package can be verified when the package
# closes. Without these rules every operation of `IndexWriter` would sit in one package, and
# an operation such as `LeafReader.searchNearestVectors` would hold back the gate of readers.
_CONFIG_OPERATIONS = [
    (r'(Codec|UseCompoundFile|IndexCreatedVersionMajor)$', 'E1-02'),
    (r'Similarity$', 'E3-02'),
    (r'(MergePolicy|MergeScheduler|MergedSegmentWarmer|MaxFullFlushMergeWaitMillis)$', 'E4-04'),
    (r'(IndexDeletionPolicy|IndexCommit|CommitOnClose|OpenMode)$', 'E4-03'),
    (r'(IndexSort|IndexSortFields|LeafSorter)$', 'E4-06'),
    (r'(SoftDeletesField|MaxDocValuesOverlays)$', 'E4-02'),
    (r'ReaderPooling$', 'E4-05'),
]
OPERATION_PACKAGES = {
    'IndexWriter': [
        (r'^(incRefDeleter|decRefDeleter|advanceSegmentInfos\w+|getSegmentInfosCounter)$', 'E7-02'),
        (r'^addIndexes\w*$', 'E4-06'),
        (r'^(forceMerge\w*|maybeMerge|getMergingSegments|hasPendingMerges|numDeletesToMerge)$', 'E4-04'),
        (r'^(commit|prepareCommit|rollback|[gs]etLiveCommitData|deleteUnusedFiles|hasUncommittedChanges)$', 'E4-03'),
        (r'^(delete\w+|tryDeleteDocument|tryUpdateDocValue|update\w+|softUpdate\w+|hasDeletions|numDeletedDocs)$',
         'E4-02'),
    ],
    'IndexWriterConfig': _CONFIG_OPERATIONS,
    'LiveIndexWriterConfig': _CONFIG_OPERATIONS,
    'IndexReader': [
        (r'^(storedFields|termVectors)$', 'E2-03'),
        (r'^(docFreq|totalTermFreq|getDocCount|getSumDocFreq|getSumTotalTermFreq)$', 'E2-02'),
    ],
    'DirectoryReader': [
        # One row covers every overload, and one overload of `open` takes a writer.
        (r'^(open|openIfChanged|isCurrent)$', 'E4-05'),
    ],
    'LeafReader': [
        (r'^(getByteVectorValues|getFloatVectorValues)$', 'E6-01'),
        (r'^searchNearestVectors$', 'E6-04'),
        (r'^getDocValuesSkipper$', 'E5-01'),
        (r'^(get\w*DocValues|getNormValues|getPointValues)$', 'E2-04'),
        (r'^(docFreq|totalTermFreq|getDocCount|getSumDocFreq|getSumTotalTermFreq|postings|terms)$', 'E2-02'),
    ],
    'CheckIndex': [
        (r'^testVectors$', 'E6-01'),
        (r'^testSort$', 'E4-06'),
    ],
    'IndexSearcher': [
        (r'QueryCach', 'E3-06'),
        (r'^(collectionStatistics|termStatistics|explain)$|Similarity$', 'E3-02'),
        (r'^rewrite$|MaxClauseCount$', 'E3-03'),
        (r'^(search|searchAfter)$', 'E3-05'),
    ],
    'FieldType': [
        (r'^(setVectorAttributes|vectorDimension|vectorEncoding|vectorSimilarityFunction)$', 'E6-01'),
    ],
}


def operation_package(type_name, method, default):
    for pattern, package in OPERATION_PACKAGES.get(type_name, ()):
        if re.search(pattern, method):
            return package
    return default


def scan_names(types, modules):
    """Components that Lucene registers by name in its service files."""
    by_fqcn = {t['package'] + '.' + t['name']: t for t in types}
    rows = []
    for module, info in modules.items():
        services = os.path.join(info['path'], 'src', 'resources', 'META-INF', 'services')
        if not os.path.isdir(services):
            continue
        for service in sorted(os.listdir(services)):
            with open(os.path.join(services, service)) as fh:
                classes = [l.strip() for l in fh if l.strip() and not l.startswith('#')]
            for fqcn in classes:
                # A nested class such as SortField$Provider is listed under its outer type.
                t = by_fqcn.get(fqcn.split('$', 1)[0])
                name = ''
                if t:
                    with open(t['file'], errors='replace') as fh:
                        text = fh.read()
                    m = NAME_CONST_RE.search(text) or SUPER_NAME_RE.search(text)
                    name = m.group(1) if m else ''
                if not name:
                    name = fqcn.rsplit('.', 1)[1]
                rows.append({'module': module, 'service': service.rsplit('.', 1)[1], 'name': name,
                             'class': fqcn, 'type': t})
    return rows


def hub_operations(types):
    by_fqcn = {t['package'] + '.' + t['name']: t for t in types}
    out = collections.OrderedDict()
    for fqcn in HUBS:
        t = by_fqcn.get(fqcn)
        if not t:
            continue
        with open(t['file'], errors='replace') as fh:
            text = fh.read()
        names = collections.Counter(METHOD_RE.findall(text))
        out[fqcn] = collections.OrderedDict(sorted(names.items()))
    return out


# ---------------------------------------------------------------------------------------
# ruscene scan
# ---------------------------------------------------------------------------------------
def scan_ruscene(root):
    """Type names, module names and function names per Rust source file."""
    type_index = collections.defaultdict(list)   # lower-cased name -> [(name, path)]
    stems = {}                                   # module name (file stem) -> path
    fns = {}                                     # path -> set of fn names
    for top in ('src', 'crates'):
        base = os.path.join(root, top)
        for dirpath, dirs, files in os.walk(base):
            dirs[:] = [d for d in dirs if d != 'target']
            for f in sorted(files):
                if not f.endswith('.rs'):
                    continue
                full = os.path.join(dirpath, f)
                rel = os.path.relpath(full, root)
                with open(full, errors='replace') as fh:
                    text = fh.read()
                for m in RUST_TYPE_RE.finditer(text):
                    type_index[m.group(1).lower()].append((m.group(1), rel))
                fns[rel] = set(RUST_FN_RE.findall(text))
                stem = f[:-3] if f != 'mod.rs' else os.path.basename(dirpath)
                stems.setdefault(stem, rel)
    return type_index, stems, fns


def namesake(name, type_index, stems):
    """Path of a ruscene type or module that carries the name of a Lucene type, or ''.

    `IntPoint` matches a Rust type `IntPoint` and also a module `int_point`, because
    ruscene often turns a Java class of static helpers into a module of functions.
    """
    match = type_index.get(name.lower())
    if match:
        return match[0][1]
    return stems.get(snake(name), '')


def snake(name):
    s = re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', name)
    s = re.sub(r'([A-Z]+)([A-Z][a-z])', r'\1_\2', s)
    return s.lower()


def operation_candidates(method):
    s = snake(method)
    out = {s}
    for prefix in ('get_', 'is_'):
        if s.startswith(prefix):
            out.add(s[len(prefix):])
    if s.startswith('set_'):
        out.add('with_' + s[4:])
    return out


def git_revision(root):
    """Short hash of HEAD, marked when the scanned sources differ from that commit."""
    def git(*args):
        return subprocess.check_output(('git', '-C', root) + args, stderr=subprocess.DEVNULL).decode().strip()
    try:
        revision = git('rev-parse', '--short', 'HEAD')
        dirty = git('status', '--porcelain', '--', 'src')
    except (OSError, subprocess.CalledProcessError):
        return 'unknown'
    return revision + ('+changes' if dirty else '')


# ---------------------------------------------------------------------------------------
# Ledger
# ---------------------------------------------------------------------------------------
def build(args):
    types, modules = scan_lucene(args.lucene)
    type_index, stems, fns = scan_ruscene(args.ruscene)

    levels = {}
    snapshot = os.path.join(args.out, DOWNSTREAM_SNAPSHOT)
    source = args.downstream or (snapshot if os.path.isfile(snapshot) else None)
    if source:
        with open(source) as fh:
            header = fh.readline().rstrip('\n').split('\t')
            for line in fh:
                row = dict(zip(header, line.rstrip('\n').split('\t')))
                levels[(row['module'], row['package'], row['type'])] = row['first_level']

    for t in types:
        t['family'], t['role'] = classify(t)
        t['wp'] = package_for(t)
        t['level'] = levels.get((t['module'], t['package'], t['name']), '-')
        t['rust'] = namesake(t['name'], type_index, stems)
        t['state'] = 'named' if t['rust'] else 'absent'

    ledger = []
    for t in types:
        if t['role'] in ('type', 'extension'):
            ledger.append({'id': '%s:%s.%s' % (t['role'], t['package'], t['name']), 'kind': t['role'],
                           'module': t['module'], 'family': t['family'], 'name': t['name'],
                           'lucene': t['package'] + '.' + t['name'], 'wp': t['wp'], 'level': t['level'],
                           'state': t['state'], 'rust': t['rust']})

    names = scan_names(types, modules)
    for n in names:
        t = n['type']
        if t is None or t['module'] in TOOL_MODULES:
            continue
        product = re.sub(r'Factory$', '', t['name'])
        found = namesake(product, type_index, stems) or namesake(t['name'], type_index, stems)
        family = 'analysis-factory' if n['service'].endswith('Factory') else (
            'sort' if n['service'] == 'SortFieldProvider' else 'format')
        ledger.append({'id': 'name:%s:%s:%s' % (n['service'], n['name'], t['name']), 'kind': 'name',
                       'module': n['module'], 'family': family, 'name': n['name'],
                       'lucene': n['class'], 'wp': t['wp'], 'level': t['level'],
                       'state': 'named' if found else 'absent', 'rust': found})

    by_fqcn = {t['package'] + '.' + t['name']: t for t in types}
    hubs = hub_operations(types)
    for fqcn, methods in hubs.items():
        t = by_fqcn[fqcn]
        files = [p for _, p in type_index.get(t['name'].lower(), [])]
        if not files and stems.get(snake(t['name'])):
            files = [stems[snake(t['name'])]]
        for method, overloads in methods.items():
            found = ''
            for path in files:
                if operation_candidates(method) & fns.get(path, set()):
                    found = path
                    break
            ledger.append({'id': 'operation:%s#%s' % (fqcn, method), 'kind': 'operation',
                           'module': t['module'], 'family': t['family'],
                           'name': '%s.%s' % (t['name'], method), 'lucene': '%s#%s' % (fqcn, method),
                           'wp': operation_package(t['name'], method, t['wp']), 'level': t['level'],
                           'state': 'named' if found else 'absent', 'rust': found})
    return types, modules, ledger, names, hubs, type_index, levels


def write_tsv(path, header, rows):
    with open(path, 'w') as fh:
        fh.write('\t'.join(header) + '\n')
        for row in rows:
            fh.write('\t'.join(str(x) for x in row) + '\n')


def pct(part, whole):
    return '%d%%' % round(100.0 * part / whole) if whole else '-'


def render(types, modules, ledger, names, hubs, type_index, revision):
    """Markdown for every generated region."""
    out = {}
    by_module_types = collections.defaultdict(list)
    for t in types:
        by_module_types[t['module']].append(t)
    by_module_ledger = collections.defaultdict(list)
    for row in ledger:
        by_module_ledger[row['module']].append(row)

    def named(rows):
        return sum(1 for r in rows if r['state'] == 'named')

    # Scope: one row per module.
    lines = ['| Lucene module | Crate | Lane | Form | Content |', '|---|---|:-:|---|---|']
    for module, (crate, lane, form, desc) in MODULES.items():
        if module not in modules:
            continue
        lines.append('| `%s` | %s | %s | %s | %s |' % (
            module, '`%s`' % crate if crate != '-' else '-', lane, form, desc))
    out['scope-modules'] = '\n'.join(lines)

    # Sizes: one row per module.
    lines = ['| Lucene module | Source files | Source lines | Test files | Test lines | Test methods | Resources |',
             '|---|---:|---:|---:|---:|---:|---:|']
    total = collections.Counter()
    for module, info in modules.items():
        f = info['facts']
        total.update(f)
        lines.append('| `%s` | %d | %d | %d | %d | %d | %s |' % (
            module, f['main_files'], f['main_lines'], f['test_files'], f['test_lines'], f['test_methods'],
            ('%.1f MB' % (f['resource_bytes'] / 1e6)) if f['resource_bytes'] >= 50000 else '-'))
    lines.append('| **Total** | **%d** | **%d** | **%d** | **%d** | **%d** | **%.1f MB** |' % (
        total['main_files'], total['main_lines'], total['test_files'], total['test_lines'],
        total['test_methods'], total['resource_bytes'] / 1e6))
    out['lucene-sizes'] = '\n'.join(lines)

    # Baseline: name matches per module.
    lines = ['| Lucene module | Types | Types with a namesake | Features | Features with a namesake |',
             '|---|---:|---:|---:|---:|']
    tt = tn = ft = fn_ = 0
    for module in modules:
        ts, fs = by_module_types[module], by_module_ledger[module]
        a, b, c, d = len(ts), named(ts), len(fs), named(fs)
        tt, tn, ft, fn_ = tt + a, tn + b, ft + c, fn_ + d
        lines.append('| `%s` | %d | %d (%s) | %d | %s |' % (
            module, a, b, pct(b, a), c, ('%d (%s)' % (d, pct(d, c))) if c else '-'))
    lines.append('| **Total** | **%d** | **%d (%s)** | **%d** | **%d (%s)** |' % (
        tt, tn, pct(tn, tt), ft, fn_, pct(fn_, ft)))
    out['baseline-modules'] = '\n'.join(lines)

    # Baseline: core by package.
    lines = ['| Package of `core` | Types | Lines | Types with a namesake |', '|---|---:|---:|---:|']
    pk = collections.OrderedDict()
    for t in sorted(by_module_types['core'], key=lambda t: t['package']):
        p = pk.setdefault(short(t['package']), collections.Counter())
        p['types'] += 1
        p['lines'] += t['loc']
        p['named'] += 1 if t['state'] == 'named' else 0
    for package, p in pk.items():
        lines.append('| `%s` | %d | %d | %d (%s) |' % (
            package, p['types'], p['lines'], p['named'], pct(p['named'], p['types'])))
    out['baseline-core'] = '\n'.join(lines)

    # Baseline: Rust type names without a Lucene namesake.
    lucene_names = {t['name'].lower() for t in types}
    extras = sorted(n for n in type_index if n not in lucene_names)
    out['baseline-extras'] = (
        '| Measure | Value |\n|---|---:|\n'
        '| Distinct type names in ruscene | %d |\n'
        '| With a same-named Lucene type | %d |\n'
        '| Without one | %d |' % (len(type_index), len(type_index) - len(extras), len(extras)))

    # Ledger totals.
    kinds = collections.OrderedDict((k, collections.Counter()) for k in ('type', 'extension', 'name', 'operation'))
    for row in ledger:
        kinds[row['kind']]['all'] += 1
        kinds[row['kind']][row['state']] += 1
    label = {'type': 'Concrete types of behaviour families', 'extension': 'Extension points',
             'name': 'Components registered by name', 'operation': 'Operations of hub types'}
    lines = ['| Feature kind | Features | With a namesake in ruscene | Verified |', '|---|---:|---:|---:|']
    for kind, c in kinds.items():
        lines.append('| %s | %d | %d (%s) | 0 |' % (label[kind], c['all'], c['named'], pct(c['named'], c['all'])))
    lines.append('| **Total** | **%d** | **%d (%s)** | **0** |' % (
        len(ledger), named(ledger), pct(named(ledger), len(ledger))))
    out['ledger-totals'] = '\n'.join(lines)

    # Roles of all types.
    roles = collections.Counter(t['role'] for t in types)
    meaning = collections.OrderedDict([
        ('type', 'Feature: a concrete class of a behaviour family'),
        ('extension', 'Feature: an abstract class or interface of a behaviour family'),
        ('hub', 'Hub: its public methods are features'),
        ('name', 'Analysis factory: covered by the component name it registers'),
        ('support', 'Public plumbing: no obligation of its own'),
        ('internal', 'Not public, or in an `internal` package: no obligation'),
        ('tool', 'Part of a tool or test module: scoped by function in the scope document'),
    ])
    lines = ['| Role | Types | Meaning |', '|---|---:|---|']
    for role, text in meaning.items():
        lines.append('| `%s` | %d | %s |' % (role, roles.get(role, 0), text))
    lines.append('| **Total** | **%d** | |' % len(types))
    out['ledger-roles'] = '\n'.join(lines)

    # Ledger per module.
    lines = ['| Lucene module | Types | Extension points | Names | Operations | Features | With a namesake |',
             '|---|---:|---:|---:|---:|---:|---:|']
    for module in modules:
        fs = by_module_ledger[module]
        if not fs:
            continue
        c = collections.Counter(r['kind'] for r in fs)
        lines.append('| `%s` | %d | %d | %d | %d | %d | %d (%s) |' % (
            module, c['type'], c['extension'], c['name'], c['operation'], len(fs), named(fs),
            pct(named(fs), len(fs))))
    c = collections.Counter(r['kind'] for r in ledger)
    lines.append('| **Total** | **%d** | **%d** | **%d** | **%d** | **%d** | **%d (%s)** |' % (
        c['type'], c['extension'], c['name'], c['operation'], len(ledger), named(ledger),
        pct(named(ledger), len(ledger))))
    out['ledger-modules'] = '\n'.join(lines)

    # Ledger per family.
    fam = collections.OrderedDict()
    for row in sorted(ledger, key=lambda r: r['family']):
        f = fam.setdefault(row['family'], collections.Counter())
        f['all'] += 1
        f[row['kind']] += 1
        f['named'] += 1 if row['state'] == 'named' else 0
    lines = ['| Family | Features | Types | Extension points | Names | Operations | With a namesake |',
             '|---|---:|---:|---:|---:|---:|---:|']
    for family, f in fam.items():
        lines.append('| `%s` | %d | %d | %d | %d | %d | %d (%s) |' % (
            family, f['all'], f['type'], f['extension'], f['name'], f['operation'], f['named'],
            pct(f['named'], f['all'])))
    out['ledger-families'] = '\n'.join(lines)

    # Hubs.
    lines = ['| Hub type | Public operations | With a namesake in ruscene |', '|---|---:|---:|']
    for fqcn, methods in hubs.items():
        rows = [r for r in ledger if r['kind'] == 'operation' and r['lucene'].startswith(fqcn + '#')]
        lines.append('| `%s` | %d | %d (%s) |' % (short(fqcn), len(rows), named(rows), pct(named(rows), len(rows))))
    out['ledger-hubs'] = '\n'.join(lines)

    # Names per service and module.
    svc = collections.OrderedDict()
    for n in names:
        if n['type'] is None or n['module'] in TOOL_MODULES:
            continue
        svc.setdefault(n['service'], collections.Counter())[n['module']] += 1
    lines = ['| Service | Components | By module |', '|---|---:|---|']
    for service, c in svc.items():
        lines.append('| `%s` | %d | %s |' % (
            service, sum(c.values()), ', '.join('`%s` %d' % (m, k) for m, k in c.items())))
    out['ledger-names'] = '\n'.join(lines)

    # Work packages.
    def package_table(prefixes):
        wp = collections.OrderedDict()
        for t in types:
            if t['wp'][:1] in prefixes:
                w = wp.setdefault(t['wp'], collections.Counter())
                w['types'] += 1
                w['lines'] += t['loc']
        for row in ledger:
            if row['wp'][:1] in prefixes:
                w = wp.setdefault(row['wp'], collections.Counter())
                w['features'] += 1
                w['named'] += 1 if row['state'] == 'named' else 0
        rows = ['| Package | Lucene types | Lucene lines | Features | With a namesake |', '|---|---:|---:|---:|---:|']

        def key(item):
            m = re.match(r'([A-Z])(\d*)-(\d+)', item[0])
            return (m.group(1), int(m.group(2) or 0), int(m.group(3)))
        for name, w in sorted(wp.items(), key=key):
            rows.append('| %s | %d | %d | %d | %s |' % (
                name, w['types'], w['lines'], w['features'],
                ('%d (%s)' % (w['named'], pct(w['named'], w['features']))) if w['features'] else '-'))
        return '\n'.join(rows)
    out['packages-engine'] = package_table(('E',))
    out['packages-breadth'] = package_table(('A', 'Q', 'G', 'C', 'T'))

    # Tables print large numbers with a thousands separator. The TSV files keep plain integers.
    out = {name: BARE_INT_RE.sub(lambda m: format(int(m.group(1)), ','), body)
           for name, body in out.items()}
    out['revision'] = ('The generated tables and the data files describe ruscene at revision `%s` and\n'
                       'Lucene 10.6.0.' % revision)
    return out


def update_doc(path, sections):
    with open(path) as fh:
        text = fh.read()
    for name, body in sections.items():
        begin, end = '<!-- generated:%s:begin -->' % name, '<!-- generated:%s:end -->' % name
        pattern = re.compile(re.escape(begin) + r'.*?' + re.escape(end), re.S)
        if pattern.search(text):
            text = pattern.sub(lambda _m: begin + '\n' + body + '\n' + end, text)
    with open(path, 'w') as fh:
        fh.write(text)


def check_packages(types, ledger, spec_dir):
    """Every work package the tool assigns must be declared in a plan document."""
    declared = set()
    for name in ('08-plan-engine.md', '09-plan-breadth.md'):
        path = os.path.join(spec_dir, name)
        if os.path.isfile(path):
            with open(path) as fh:
                declared |= set(re.findall(r'^\| ([A-Z]\d*-\d{2}) \|', fh.read(), flags=re.M))
    if not declared:
        return []
    assigned = {t['wp'] for t in types} | {r['wp'] for r in ledger}
    return sorted(w for w in assigned if w != '-' and w not in declared)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    repo = os.path.normpath(os.path.join(here, '..', '..'))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--lucene', required=True)
    ap.add_argument('--ruscene', default=repo)
    ap.add_argument('--downstream')
    ap.add_argument('--out', default=os.path.join(repo, 'specs', 'data'))
    ap.add_argument('--update-doc', action='append', default=[])
    ap.add_argument('--revision', help='ruscene revision to print (default: git HEAD of --ruscene)')
    args = ap.parse_args()

    types, modules, ledger, names, hubs, type_index, levels = build(args)
    revision = args.revision or git_revision(args.ruscene)
    os.makedirs(args.out, exist_ok=True)

    if args.downstream:
        write_tsv(os.path.join(args.out, DOWNSTREAM_SNAPSHOT), ['module', 'package', 'type', 'first_level'],
                  sorted(key + (level,) for key, level in levels.items()))
    write_tsv(os.path.join(args.out, 'lucene-modules.tsv'),
              ['module', 'crate', 'lane', 'form', 'source_files', 'source_lines', 'test_files',
               'test_lines', 'test_methods', 'resource_bytes', 'types', 'features'],
              [(m, MODULES[m][0], MODULES[m][1], MODULES[m][2], i['facts']['main_files'],
                i['facts']['main_lines'], i['facts']['test_files'], i['facts']['test_lines'],
                i['facts']['test_methods'], i['facts']['resource_bytes'],
                sum(1 for t in types if t['module'] == m), sum(1 for r in ledger if r['module'] == m))
               for m, i in modules.items()])
    write_tsv(os.path.join(args.out, 'lucene-types.tsv'),
              ['module', 'package', 'type', 'kind', 'visibility', 'lines', 'tag', 'role', 'family',
               'package_id', 'rucene_search_level', 'state', 'ruscene_path'],
              [(t['module'], t['package'], t['name'], t['kind'], 'public' if t['public'] else 'package',
                t['loc'], t['tag'] or '-', t['role'], t['family'], t['wp'], t['level'], t['state'],
                t['rust'] or '-') for t in sorted(types, key=lambda t: (t['module'], t['package'], t['name']))])
    write_tsv(os.path.join(args.out, 'feature-ledger.tsv'),
              ['id', 'kind', 'module', 'family', 'name', 'lucene', 'package_id', 'rucene_search_level',
               'state', 'ruscene_path'],
              [(r['id'], r['kind'], r['module'], r['family'], r['name'], r['lucene'], r['wp'], r['level'],
                r['state'], r['rust'] or '-') for r in sorted(ledger, key=lambda r: (r['module'], r['kind'], r['id']))])
    write_tsv(os.path.join(args.out, 'lucene-names.tsv'),
              ['module', 'service', 'name', 'class'],
              [(n['module'], n['service'], n['name'], n['class'])
               for n in sorted(names, key=lambda n: (n['module'], n['service'], n['name'], n['class']))])
    lucene_names = collections.defaultdict(list)
    for t in types:
        lucene_names[t['name'].lower()].append(t['module'])
    write_tsv(os.path.join(args.out, 'ruscene-types.tsv'),
              ['name', 'path', 'lucene_modules'],
              [(name, path, ','.join(sorted(set(lucene_names.get(key, [])))) or '-')
               for key in sorted(type_index) for name, path in sorted(set(type_index[key]))])

    sections = render(types, modules, ledger, names, hubs, type_index, revision)
    for doc in args.update_doc:
        update_doc(doc, sections)

    missing = check_packages(types, ledger, os.path.join(repo, 'specs'))
    kinds = collections.Counter(r['kind'] for r in ledger)
    print('lucene: %d modules, %d types (%d public)' % (
        len(modules), len(types), sum(1 for t in types if t['public'])))
    print('roles:', dict(collections.Counter(t['role'] for t in types)))
    print('ledger: %d features %s; with a namesake: %d' % (
        len(ledger), dict(kinds), sum(1 for r in ledger if r['state'] == 'named')))
    print('ruscene: %d distinct type names at revision %s' % (len(type_index), revision))
    if missing:
        print('work packages assigned but not declared in the plan documents: %s' % ', '.join(missing),
              file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
