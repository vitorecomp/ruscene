#!/bin/sh
# Regenerates every snowball_gen language module from the downloaded
# Lucene `org.tartarus.snowball.ext` sources. Run from the repo root.
set -e
cd "$(dirname "$0")/../.." || exit 1
T=./target/translate
G=src/analysis/snowball_gen

$T Arabic              arabic              target/ArabicStemmer.java              $G/arabic.rs
$T Armenian            armenian            target/ArmenianStemmer.java            $G/armenian.rs
$T Basque              basque              target/BasqueStemmer.java              $G/basque.rs
$T Catalan             catalan             target/CatalanStemmer.java             $G/catalan.rs
$T Danish              danish              target/DanishStemmer.java              $G/danish.rs
$T Dutch               dutch               target/DutchStemmer.java               $G/dutch.rs
$T Esperanto           esperanto           target/EsperantoStemmer.java           $G/esperanto.rs
$T Estonian            estonian            target/EstonianStemmer.java            $G/estonian.rs
$T Finnish             finnish             target/FinnishStemmer.java             $G/finnish.rs
$T French              french              target/FrenchSnowballStemmer.java      $G/french.rs
$T German              german              target/GermanStemmer.java              $G/german.rs
$T GreekSnowball       greek_snowball      target/GreekSnowballStemmer.java       $G/greek_snowball.rs
$T Hindi               hindi               target/HindiStemmer.java               $G/hindi.rs
$T Hungarian           hungarian           target/HungarianSnowballStemmer.java   $G/hungarian.rs
$T IndonesianSnowball  indonesian          target/IndonesianStemmer.java          $G/indonesian.rs
$T Irish               irish               target/IrishStemmer.java               $G/irish.rs
$T Italian             italian             target/ItalianStemmer.java             $G/italian.rs
$T Lithuanian          lithuanian          target/LithuanianStemmer.java          $G/lithuanian.rs
$T Nepali              nepali              target/NepaliStemmer.java              $G/nepali.rs
$T Norwegian           norwegian           target/NorwegianStemmer.java           $G/norwegian.rs
$T PortugueseSnowball  portuguese_snowball target/PortugueseSnowballStemmer.java  $G/portuguese_snowball.rs
$T Romanian            romanian            target/RomanianStemmer.java            $G/romanian.rs
$T Russian             russian             target/RussianStemmer.java             $G/russian.rs
$T SerbianSnowball     serbian_snowball    target/SerbianStemmer.java             $G/serbian_snowball.rs
$T Spanish             spanish             target/SpanishStemmer.java             $G/spanish.rs
$T Swedish             swedish             target/SwedishStemmer.java             $G/swedish.rs
$T Tamil               tamil               target/TamilStemmer.java               $G/tamil.rs
$T Turkish             turkish             target/TurkishStemmer.java             $G/turkish.rs
$T Yiddish             yiddish             target/YiddishStemmer.java             $G/yiddish.rs

# The three modules whose struct name differs from the Java class name keep a
# doc reference to the real Lucene class.
sed -i 's/The Snowball GreekSnowball stemmer/The Snowball Greek stemmer/' $G/greek_snowball.rs
sed -i 's/GreekSnowballStemmer/GreekStemmer/g' $G/greek_snowball.rs
sed -i 's/The Snowball SerbianSnowball stemmer/The Snowball Serbian stemmer/' $G/serbian_snowball.rs
sed -i 's/SerbianSnowballStemmer/SerbianStemmer/g' $G/serbian_snowball.rs
sed -i 's/The Snowball IndonesianSnowball stemmer/The Snowball Indonesian stemmer/' $G/indonesian.rs
sed -i 's/IndonesianSnowballStemmer/IndonesianStemmer/g' $G/indonesian.rs
sed -i 's/The Snowball PortugueseSnowball stemmer/The Snowball Portuguese stemmer/' $G/portuguese_snowball.rs
sed -i 's/PortugueseSnowballStemmer/PortugueseStemmer/g' $G/portuguese_snowball.rs

# The generated modules are formatted like the rest of the crate.
cargo fmt
