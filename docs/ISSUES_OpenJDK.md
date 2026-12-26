# OpenJDK で再現した不具合と互換性上の注意点

unjw の開発中に見つけた現象を、OpenJDK 単体で再現した結果とともに記録する。ここに記載した項目はプロジェクト内での観測であり、OpenJDK 側での不具合認定や修正状況は未確認。unjw 側の残課題と判断待ちの項目は [PLAN.md](PLAN.md) で管理する。

末尾の[Tomcat の互換性メモ](#tomcat-jsp-param)は JSP コンテナでの観測であり、OpenJDK 単体の再現試験には含めない。

## 再現方法

リポジトリのルートで、JDK 11 以上の `javac` を使って実行する。引数を省略すると PATH 上の `java` を使う。複数の JDK を照合するには、各 `java` のパスを引数に並べる。

```sh
tools/low-load bash tests/probe-openjdk-issues.sh
```

[再現スクリプト](../tests/probe-openjdk-issues.sh) はバージョンと観測値を表示する。将来の JDK で修正された場合も差を読めるよう、問題のある出力を成功条件にはしていない。

| 対象 | 確認した OpenJDK |
| --- | --- |
| Matcher の領域末尾とサロゲートペア | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| GIF・BMP・JPEG の 2 成分出力 | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| TIFF・JRT | 11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| ZipFS・XSD・XSLT | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| Arrays.parallelSort | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |

<a id="parallel-sort"></a>

## 参照配列の parallelSort で同じキーの順序が逆転し、比較例外で完了待ちになる

上表の 5 版で `-Djava.util.concurrent.ForkJoinPool.common.parallelism=2` を指定し、次のコードを実行した。`fail` は通常の整列では `false`、例外の試験では `true` とする。例外の試験はタイムアウト付きの別プロセスで実行する。

```java
int n = 16385;
Integer[] a = new Integer[n + 2];
for (int i = 0; i < a.length; i++) a[i] = i;
java.util.Arrays.parallelSort(a, 1, n + 1, (x, y) -> {
    if (fail && (x == n / 3 || y == n / 3)) throw new IllegalStateException();
    return Integer.compare(x % 37, y % 37);
});
```

- 通常の整列では要素の集合とキーの昇順は正しいが、添字 8089 と 8090 に同じ剰余の 12450、18 がこの順に並んだ。安定ソートを期待した場合と 337 要素の位置が異なる。並列度 1 では一致した。
- 例外の試験では並列度 1 で呼び出し元に例外が返り、並列度 2 で 5 秒以内に完了しなかった。計測用の同期を除いた上の最小例でも、3 秒後のスレッドダンプで呼び出し元が `ForkJoinTask` の完了を待っていた。

[比較スクリプト](../tests/compare-array-parallel.sh) は参照側の順序の差を表示し、差があるときは `Arrays.sort` の安定な結果を期待値に使う。unjw は現在、逐次実行で同じキーの順序を保ち、比較例外を呼び出し元に返した。[並列実行の残課題](PLAN.md#todo-arrays)。

<a id="bundle-script-parent"></a>

## ResourceBundle で直前に使った地域の親バンドルが残る

[再現コード](../tests/fixtures/ValidationBundleCache.java) は [地域別プロパティ](../tests/fixtures/ValidationScriptProbe/) を使い、同じ文字体系のまま地域を変更してから元に戻す。OpenJDK 17.0.21.1、21.0.2、25.0.2 のすべてで以下の値を観測した。Jakarta Validation を使わずに再現する。

| ロケール | 初回の `region` | 途中で指定するロケール | 元に戻した後の `region` |
| --- | --- | --- | --- |
| `sr-Latn` | `-` | `sr-Latn-ME` | `sr_ME` |
| `zh-Hans` | `zh_CN` | `zh-Hans-TW` | `zh_TW` |

unjw はロケールに地域がなく文字体系がある場合、今回の候補順から親を確認してキャッシュを使う。地域を戻した後は `sr-Latn` で `-`、`zh-Hans` で `zh_CN` になる。すでに呼び出し元へ返したバンドルの親は変更しない。[回帰テスト](../tests/compare-bundle-script-parent.sh)では unjw のキャッシュを地域変更時に消去せず、毎回キャッシュを消去した OpenJDK 8・11・17・21・25 の結果と照合した。

[Validation の候補選択テスト](../tests/fixtures/ValidationScriptProbe.java) は地域を省略した 2 例を別の JVM で実行し、ロケールの照合とキャッシュの影響を分けて確認する。

<a id="zip-principal-listing"></a>

## OpenJDK 25 の ZipFS で所有者とグループを変更すると子が一覧から外れる

既存の ZIP で、明示的なディレクトリーの直下にファイルを 1 個だけ置く。`enablePosixFileAttributes=true` で開き、そのファイルの `setOwner`、`setGroup` を続けて呼ぶ。OpenJDK 25.0.2 では最初の変更で親の子リストから当該エントリーが外れる。次の変更で `ZipFileSystem.removeFromTree` が空の子リストの先頭に対して `equals` を呼び、`NullPointerException` を送出した。

unjw は所有者とグループをマウント内の属性として管理し、一覧と内容を維持する。閉じた後には引き継がない。[単一の子の回帰試験](../tests/fixtures/ZipPrincipalListingProbe.java) は unjw の期待動作を検査する。

<a id="zip-uri-8"></a>

## OpenJDK 8 で ZIP 名に空白があると URI から元の Path に戻せない

[再現コード](../tests/fixtures/ZipUriRoundTripProbe.java) は同じ内容の `plain.zip` と `sample files.zip` を `jar:` URI で開き、同一マウント内で `Paths.get(path.toUri())` を呼ぶ。実行には `tools/low-load bash tests/probe-zip-uri.sh` に各版の java 実行ファイルを指定する。

| ZIP 名 | 内部パス | 8u514 | 11.0.33.1・17.0.21.1・21.0.2・25.0.2 |
| --- | --- | --- | --- |
| `plain.zip` | `/one` と `/hello world` | 元のパスと一致 | 元のパスと一致 |
| `sample files.zip` | `/one` と `/hello world` | `FileSystemNotFoundException` | 元のパスと一致 |

ZIP 内の名前だけに空白があっても再現しない。正常時は元のファイルシステムと同一のオブジェクトが返る。Java 8 では既にエスケープされたファイル URI を再度エスケープするため、空白は `%2520` になる。unjw は Java 8 設定でも 11 以降と同じく一度だけエスケープし、元のマウントとパスに戻す。空白は `%20`、名前に含まれる文字列 `%20` は `%2520` として区別する。リテラルの `%20` と `#` を含む ZIP 名についても確認した。

<a id="jrt-uri-11"></a>

## OpenJDK 11 の JRT リソース URI と Path の変換

[再現コード](../tests/fixtures/JrtFileSystemProbe.java) は `String.class.getResource("String.class").toURI()` と同じ URI を `Paths.get` に渡し、実在するパスからの逆変換も調べる。JDK 11 以上を使い、`tools/low-load bash tests/probe-jrt-filesystem.sh` に確認したい各版の java 実行ファイルを指定する。

| OpenJDK | `Paths.get(URI.create("jrt:/java.base/java/lang/String.class"))` | 存在 | 実在するファイルの `toUri()` |
|---|---|---|---|
| 11.0.33.1 | `/java.base/java/lang/String.class` | なし | `jrt:/modules/java.base/java/lang/String.class` |
| 17.0.21.1・21.0.2・25.0.2 | `/modules/java.base/java/lang/String.class` | あり | `jrt:/java.base/java/lang/String.class` |

unjw では Java 11 の設定でも 17 以降と同じ変換を採用する。公開対象はアプリの仮想リソースにあるモジュールとクラスに限る。

全版でクラスのリソース URI は `jrt:/java.base/java/lang/String.class` だった。11 ではその URI を変換したパスから属性を読むと `NoSuchFileException` が発生する。全版で `/modules/java.base/java/lang/String.class` を直接開くと先頭の 4 バイトは `CA FE BA BE` となった。

<a id="jrt-attributes"></a>

## JRT の名前指定の属性取得で NOFOLLOW_LINKS が効かない

[再現コード](../tests/fixtures/JrtAttributesProbe.java)で OpenJDK 11・17・21・25 の `/packages/java.lang/java.base` を調べた。`NOFOLLOW_LINKS` を渡して `BasicFileAttributeView.readAttributes()` を呼ぶと `isSymbolicLink()` は真になる。同じリンクへの `Files.getAttribute(path, "isSymbolicLink", NOFOLLOW_LINKS)` はリンク先の値である偽を返す。型を指定した場合は `isRegularFile()` と `isSymbolicLink()` がともに真になる。unjw でもこの差を再現する。

<a id="xsd-required-attribute"></a>

## OpenJDK 11 で XSD の必須属性エラーが二度通知される

[XmlValidationEventsProbe](../tests/fixtures/XmlValidationEventsProbe.java) で、必須の `id` 属性を省略した `r` 要素の開始を `ValidatorHandler` に一度だけ通知する。`ErrorHandler.error` が例外を投げずに戻ると、OpenJDK 11.0.33.1 では同じ行番号 7 と同じ診断 `cvc-complex-type.4` が、出力先の `startElement` より前に二度届いた。8u514、17.0.21.1、21.0.2、25.0.2 では一度だけ届いた。unjw は Java 11 設定を含む全バージョンで、不足した必須属性ごとに一度だけ通知する。別の要素で同じ属性が不足した場合は、それぞれ通知する。

[複数の要素での比較](../tests/fixtures/DomSchemaErrorsProbe.java)では、必須属性が欠けた要素が3個ある文書に対して、DocumentBuilder と Validator はいずれも OpenJDK 11 で6回、OpenJDK 17 と unjw の Java 11・17 設定で3回通知した。Java 11 設定の比較では、[影響を受ける5本](../tests/xsd-reference.sh)に限り、参照用の Java に 17 以降を使う。比較スクリプトの引数か PATH に該当する Java がない場合は `UNJW_XSD_REFERENCE_JAVA` に実行ファイルのパスを指定する。

<a id="validation-dom-stax"></a>

## XSD 検証の DOM 出力と StAX 部分木

OpenJDK 8・11・17・21・25 の標準プロバイダーで以下の結果を確認した。

[XmlValidationIdProbe](../tests/fixtures/XmlValidationIdProbe.java) は `<entry key='a'/>` の `key` を `xs:ID` と宣言する。出力先を指定しない検証では入力の属性は ID にならない。入力文書そのものを `DOMResult` に指定すると `Attr.isId()` が真になり、`getElementById("a")` で要素を取得できる。一方、引数なしの `DOMResult` と、別の空文書を渡した `DOMResult` では共に `DOMException.NOT_FOUND_ERR`（コード 8）になる。OpenJDK 25 のスタックでは `DOMResultBuilder.startElement` から呼ばれる `ElementImpl.setIdAttributeNode` が例外を送出した。

[XmlValidationStaxProbe](../tests/fixtures/XmlValidationStaxProbe.java) の `subtree` は親要素を読み、次の `order` 開始イベントを残した `XMLEventReader` を `StAXSource` に渡す。`<order><count/></order>` は文書全体または `XMLStreamReader` の部分木なら検証に成功する。同じ部分木をイベントリーダーで検証すると `SAXException` となり、直後の `peek()` は `END_ELEMENT`（2）を返す。8・11 の診断では、子要素 `count` を期待した位置に再び `order` が現れたと報告される。

**unjw の互換方針**　全対象バージョンで、有効な入力は検証を成功させる。別の DOM 文書への出力でも ID 属性として登録し、検証だけの場合は入力を変更しない。イベントリーダーの部分木は開始イベントを 1 回だけ処理し、直後の兄弟要素を残す。[unjw の回帰試験](../tests/compare-xml-validation-extensions.sh) で両方を検査する。

<a id="validation-reset"></a>

## Validator の設定変更後に reset すると初回の検証が失敗する

OpenJDK 8u514、11.0.33.1、17.0.21、21.0.2、25.0.2 で確認した。[再現コード](../tests/fixtures/XmlValidatorResetProbe.java) は引数なしの `SchemaFactory.newSchema()` から作った検証器で `ACCESS_EXTERNAL_SCHEMA` または `FEATURE_SECURE_PROCESSING` を設定し、初回の `validate(StreamSource)` より前に `reset()` を呼ぶ。全版で次の検証が `NullPointerException` になった。OpenJDK 25 では `StreamValidatorHelper.initialize` から `XMLDocumentFragmentScannerImpl.setProperty` に渡ったセキュリティ設定の管理オブジェクトが null だった。設定を変更せずに `reset()` した場合は、同じ入力を検証できた。

unjw は [Validator.reset() の契約](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/validation/Validator.html#reset()) に従い、検証器を作成した時点の設定へ戻す。上記の例外は再現しない。[設定の比較](../tests/fixtures/XmlValidationSettingsProbe.java) では、セキュア処理を有効から無効に変更してリセットすると OpenJDK 8u514 だけが無効のままだった。unjw は Java 8 設定でも元の値に戻す。[回帰試験](../tests/compare-xml-validator-reset.sh) は外部スキーマの許可・禁止、作成後のファクトリー設定変更、連続リセット、ゲストにディレクトリーを公開しない場合を区別する。

## XSLT 1.0 のテンプレート照合、結果ツリー断片、採番、キー検索

[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) を OpenJDK 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 で実行し、5 版とも次の出力を確認した。上記の再現スクリプトに含まれる。

```text
xslt first=FKLF-LK-
xslt reused=F-L-KL
xslt fresh=F-LFKL
xslt fragment=true:false:false
xslt numbers=(001)Z(026)AA(027)AB
xslt keys=4:123
xslt keys=4:123
xslt keys=3:13
xslt keys=2:13
xslt keys=0:
xslt keys=0:
```

### スタイルシートの xml:space が子の出力要素に引き継がれない

OpenJDK 21.0.2 と 25.0.2 で [XmlLiteralStylesheetProbe](../tests/fixtures/XmlLiteralStylesheetProbe.java) を実行した。`xml:space="preserve"` を指定した `out` の直下の空白は残ったが、指定を上書きしていない子要素 `a` では `xsl:value-of` の前後の空白が消えた。比較用の `b` には明示的に `default` を指定した。

```xml
<out xml:space="preserve">  <a>text</a><b xml:space="default"><c/></b>  </out>
```

OpenJDK 25 の XSLTC の `compiler/Text.java` は直近の親のリテラル結果要素だけを調べている。unjw でもスタイルシート内の空白について同じ扱いにした。入力 XML に適用する `xsl:strip-space` とは別の処理になる。

### 同じ Transformer を再利用すると先頭要素の照合結果が変わる

スタイルシートは各 group 内の最初の i を F、最後を L、指定属性に一致した要素を K、それ以外の i をハイフンで出力する。文書 A を変換した後に同じ Transformer で文書 B を変換すると、B の 2 番目の group の先頭要素が通常の i として処理される。同じ Templates から新しい Transformer を生成して B を変換すると、その要素は F になる。再利用の有無だけで B の結果が異なる。OpenJDK 25 の XSLTC では StepPattern が数値位置述語のイテレーターを変換器に保持する。unjw では親子の文書内位置だけを Transformer ごとに保持する。元の DOM は保持しない。[XSLT 1.0 §5.2](https://www.w3.org/TR/xslt-10/#patterns) では位置述語を対象ノードとその兄弟に対して評価する。

### 空要素を引数として渡すと真偽値が変わる

変数の本文で空要素 `<empty/>` を作成し、同じ値を名前付きテンプレートに渡す。変数を直接 boolean に変換すると true、渡した引数を変換すると false になる。引数の既定値を同じ空要素にした場合も false になる。[XSLT 1.0 §11.1](https://www.w3.org/TR/xslt-10/#section-Result-Tree-Fragments) では、結果ツリー断片に対して許可された演算はルートノードを 1 つ含むノード集合と同様に扱う。文字列値が空でもこの集合は空ではない。unjw では引数として受け取った断片の真偽値を文字列値から求め、copy-of 用に元の構造を保持する。

### 別の xsl:number の明示値が次の兄弟の採番に影響する

同じ親の下の 3 個の i 要素について、各回で `<xsl:number format="(001)"/>` と `<xsl:number value="position()+25" format="A"/>` を順に実行する。兄弟の順番と英字を独立に計算すると `(001)Z(002)AA(003)AB` になる。5 版とも 2 個目と 3 個目に直前の英字に対応する 26 と 27 が出た。Transformer の再利用や並べ替えは不要。OpenJDK 25 の XSLTC は count と from を省略した場合に同じ level の NodeCounter を共有する。setStartNode を呼んでも setValue で指定した値が残る。unjw でも同じ範囲で明示値を保持する。[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) の numbers を参照。

### 外部文書の xsl:number で文書境界を越える

[複数文書の比較コード](../tests/fixtures/XmlDocumentSetProbe.java) は `document(r/src)` で複数の文書を読み、`v` の子の `item` に対して `level="any" count="item"` を実行する。OpenJDK 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 は次の結果になった。

| from の指定 | 結果 |
| --- | --- |
| `v` | 各文書の先頭の item は 1 |
| 省略 | `ArrayIndexOutOfBoundsException` を原因とする `TransformerException` |
| `/` | XSLTC が生成した matchesFrom の検証で `VerifyError` |

OpenJDK 25 の AnyNodeCounter はノード番号を減らしながら from に一致するノードか主文書の先頭まで調べる。from を省略した再現例では SAX2DTM2 の getExpandedTypeID2 で配列境界を越えた。from に存在しない要素名を指定しても同様だった。from にスラッシュを指定した場合は、生成されたメソッドのオペランドスタックが空というエラーになる。unjw は外部文書を採番する際に同じ例外型と原因を再現する。実際に不正なコードを生成したり、配列の範囲外にアクセスしたりする必要はない。

### xsl:key の match に属性を指定しても検索結果が空になる

[比較コード](../tests/fixtures/XmlStylesheetProbe.java) の attrKeys では `@a` を対象に `use="."` を指定した。同じ値の属性が 2 個あっても `count(key('v','2'))` は 0 になる。同名のキーを要素と属性に対して宣言した例では要素だけが返り、OpenJDK 8・11・17・21・25 の出力は `attrkeys=0:j3:3` だった。OpenJDK 25 の XSLTC は索引の構築時に子孫軸をたどるため、属性を照合しない。unjw でもこの挙動を維持する。

### key() の検索結果で count() が反復件数と一致しない

[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) で、属性 v が順に a、b、a の 3 要素に対し、検索値を含むノード集合を `key('k',r/find)` に渡す。検索値が b、a の場合も b、a、b の場合も、xsl:for-each は文書順に 1、2、3 の 3 要素を出力する。同じ式を count() に渡すと、入力に存在する i 要素の総数を超える 4 が返る。上記 5 版で再現した。OpenJDK 25 の KeyIndexIterator は複数回ヒットした場合にヒープを使う。getLast が reset 後に数えると、先頭の初期値も 1 件に含まれる。unjw では直接の count(key(...)) だけにこの差を反映する。反復時は文書順に重複を除いた結果を返す。

<a id="tiff-reduced"></a>

## TIFF で書き込む成分を減らすと読み戻せない

OpenJDK 11・17・21・25 の TIFF ライターで 9×7 の 8 ビット RGB 画像に対し、`ImageWriteParam.setSourceBands` で `[0]` または `[2,0]` を指定すると、`SamplesPerPixel`（277）が 3 のまま残る。`StripByteCounts`（279）は選択後の 63 または 126 バイトになり、同じ JDK で読み込むと `EOFException` が発生する。RGBA から 3 成分に減らす場合も同様。RGB の全成分を `[2,1,0]` と並べ替える場合は 189 バイトを正常に読み戻せる。

unjw は選択後の成分数でタグと画素を出力する。2 成分では RGB の `[2,0]` は青と赤をグレーと補助サンプルとして、RGBA の `[0,3]` は赤とアルファをグレーと透過として保存する。OpenJDK 25 の `TIFFDecompressor` は各 8 ビットの 2 成分をグレーとアルファとして読み込む。補助サンプル（`ExtraSamples=0`）の値が 0 の場合、OpenJDK では透明、unjw では不透明となる。[読戻し試験](../tests/fixtures/ImageTiffBandsProbe.java)では元画像のラスターにある各成分を期待値にする。

## TIFF の標準メタデータ

[再現コード](../tests/fixtures/OpenJdkTiffIssues.java) は `TIFFDirectory` と標準ツリー `javax_imageio_1.0` の変換だけを行う。

### インチ単位の画像位置が実寸の10倍になる

`ResolutionUnit`（296）をインチにして `XPosition`（286）と `YPosition`（287）にそれぞれ分数 1/2 を設定する。実寸は 12.7 mm だが、標準ツリーの `HorizontalPosition` と `VerticalPosition` はともに `127.0` になる。換算係数が 254 になっている。

**unjw の方針は OpenJDK 互換。** [位置の変換処理](../src/wasm/bytecode/desktop/tiff/directory/standard.rs)ではこの係数を維持する。対象は画像の位置情報に限られ、画素寸法や画素値は変わらない。

### NewSubfileType を標準ツリー経由で復元できない

`NewSubfileType`（254）を LONG 型の値 1 として設定すると、標準ツリーに `SubimageInterpretation=ReducedResolution` が出力される。同じツリーを空の TIFF メタデータへ `mergeTree` すると、SHORT 型で復元しようとして次の例外が発生する。

```text
java.lang.IllegalArgumentException: Illegal data type Short for tag "NewSubfileType"
```

unjw は標準ツリーからの復元時にタグ 254 を LONG 型で格納する。対象は ReducedResolution（1）、SinglePage（2）、TransparencyMask（4）。[TiffNodeProbe](../tests/fixtures/TiffNodeProbe.java) で Java 11・17・21・25 設定の各値を標準ツリー経由で復元し、元の LONG 型、要素数 1、値が一致することを確認した。複数のフラグを同時に保持するには TIFF 固有のツリーを使う。

<a id="rendered-origin"></a>

## 部分画像の getData() と独自 RenderedImage の GIF 書き込み

OpenJDK 8u514・11.0.33.1・17.0.21.1・21.0.2・25.0.2 で次の二つの現象を別々に確認した。

1. `TYPE_INT_RGB` の 9×10 画像から `getSubimage(1, 2, 6, 5)` で切り出し、部分画像の左上を白にする。`getRaster()` は 6×5 で先頭の赤成分は 255、引数なしの `getData()` は 9×10 で先頭の赤成分は 0 だった。このラスターをそのまま渡すと書き込み前に寸法と画素が異なる。unjw の `getData()` は部分画像の範囲だけをコピーする。
2. [独自画像の再現コード](../tests/fixtures/ImageRenderedProbe.java) では `getData()` が要求どおりの寸法と原点を持つ独立したラスターを返すようにした。この場合も GIF では、6×5 の白黒模様を原点 (3, -3) に置くと標準画像型 1・5・6・10・13 で `ArrayIndexOutOfBoundsException` が発生した。原点 (-2, 2) の 2 タイル構成では型 1・5・6 で発生した。型 12 はいずれも成功した。各版で `ImageIO.write` と `ImageWriter.write` の両方で再現した。BMP ではラスターを正しく切り出した後に画素の差は観測されなかった。

2 の再現には上記クラスを `javac --release 8` でコンパイルし、引数 `diagnostic png bmp gif wbmp jpeg tiff` を指定する。Java 8 は末尾の `tiff` を省く。unjw では原点と格納位置を補正して画素を維持し、[比較テスト](../tests/compare-image-readers.sh) の `--rendered` では、表示領域を原点ゼロにコピーした画像を参照に使う。

## GIF のインターレース読み込み

[再現コード](../tests/fixtures/OpenJdkImageIssues.java) はメモリ上で GIF を書き出して読み直す。

### 高さ2〜4の画像で行が欠落する

幅1の各行に青成分で行番号を付け、`ImageIO.write` の既定設定で保存して `ImageIO.read` で読み直す。

| 高さ | 元の行順 | 読み込んだ行順 |
| --- | --- | --- |
| 1 | 1 | 1 |
| 2 | 12 | 11 |
| 3 | 123 | 112 |
| 4 | 1234 | 1421 |
| 5 | 12345 | 12345 |
| 6 | 123456 | 123456 |

[同一ファイルを交換するテスト](../tests/compare-image-gif-rows.sh)（[比較用の画像生成と検査](../tests/fixtures/ImageInterlacedGifProbe.java)）では unjw が元の行順を復元した。unjw は行を保持し、明示的な指定や画像メタデータがない場合に限って高さ2〜4の出力を順次形式にする。これにより OpenJDK での行欠落を避ける。

### 開始パスを1以上にすると出力先が更新されない

高さ16の画像を使い、色番号203で埋めた出力先に `setSourceProgressivePasses(first, 1)` で1パス分を読み込む。入力の色番号は1〜16なので、更新された行を区別できる。

| 開始パス | 0 | 1 | 2 | 3 |
| --- | ---: | ---: | ---: | ---: |
| 各パスの行数 | 2 | 2 | 4 | 8 |
| OpenJDK で更新された行数 | 2 | 0 | 0 | 0 |

unjw は開始パスが1以上の場合に全行を読み込む。指定したパスだけを読む処理と OpenJDK の挙動のどちらを採用するかは確認待ち。

## BMP の部分読み込みとバンド指定

### 既存の白い画素を黒で上書きできない

[再現コード](../tests/fixtures/OpenJdkImageIssues.java)で黒3画素の1ビット BMP を、白5画素の既存画像の位置 (1, 0) に読み込む。上書き後の色番号は `10001` になるはずだが、実際には `11111` のままになる。部分転送時に元の値とのビット OR を取るため、既に立っているビットを消せない。

unjw でも1・4ビットの部分転送でこの挙動を維持する。全行をそのまま読み込む場合は値を置き換える。[非ゼロの既存画像を使う比較](../tests/fixtures/ImageBmpRasterProbe.java)で両者を照合する。

### BMP のバンド指定に関する注意点

[バンド指定の診断](../tests/fixtures/ImageBmpBandsProbe.java)では、`TYPE_INT_RGB`、`TYPE_INT_BGR`、`TYPE_3BYTE_BGR` の書き込み時に、全成分を元の順序で指定する `setSourceBands(new int[]{0,1,2})` でも `IllegalArgumentException` が発生する。

1・4・8 ビットの独自パレット画像でも、唯一のバンドを `setSourceBands(new int[]{0})` で指定すると OpenJDK 8・11・17・21・25 はすべて `IllegalArgumentException` を返す。バンド指定を省くと同じ部分画像と間引き設定で保存できる。unjw はどちらでも色を保って保存できる。[比較スクリプト](../tests/compare-image-indexed.sh) の `--bmp-band` で各版の結果を並べて確認できる。

また、既存の3成分画像に一部を読み込む際、範囲外のバンド番号 3 を指定すると隣接する画素に影響する場合がある。unjw は全成分を指定した保存を許可する。24 ビット BMP の既存の `TYPE_3BYTE_BGR` への部分読込では、両方のバンド配列が指定されているとき、範囲外の番号を画素転送前に `IllegalArgumentException` で拒否する。

<a id="bmp-repeat"></a>

### OpenJDK 8 で BMP 全体の読込直後に部分読込すると画素がすべて色番号 0 になる

[ImageIndexedProbe](../tests/fixtures/ImageIndexedProbe.java) で、13×7 の非圧縮 BMP を `ImageReader.read(0)` で読み、同じ入力を設定したまま再度 `read(0, param)` を呼ぶ。左上 (1, 1) から 11×5 を指定し、縦横ともに 2 画素おき、間引き開始位置 (1, 0)、転送先 (2, 1) とする。

OpenJDK 8u514 では 1・4・8 ビットの 5 ファイルすべてで、出力画像 7×4 の色番号がすべて 0 になった。リーダーをリセットして新しい入力を設定すると正しく読み込める。OpenJDK 11・17・21・25 では入力を設定し直さなくても同じ画素になる。[比較スクリプト](../tests/compare-image-indexed.sh) に `--repeat` と Java 8 の実行ファイルを渡すと、OpenJDK 8 の同一入力での再読込と新しい入力での結果を比較できる。

unjw は Java 8 設定でも同一入力から正しい色番号を再読込する。通常の比較では新しい入力を設定した OpenJDK 8 の結果を期待値にする。

<a id="bmp-destination"></a>

### 24 ビット BMP の転送先によって例外や色ずれが発生する

**unjw は転送先の画像型に合わせて色を変換する。** 非圧縮の 24 ビット BMP を `ImageReadParam.setDestination` で指定した既存画像に読み込むときは、全体・部分読込ともにこの動作を維持する。部分読込では転送範囲外の画素を保持する。以下の OpenJDK の例外や色ずれは再現しない。

[`tools/low-load bash tests/probe-openjdk-issues.sh`](../tests/probe-openjdk-issues.sh) は[再現コード](../tests/fixtures/ImageBmpDestinationProbe.java)を引数なしで実行し、9×7 の非圧縮 BMP を同じ寸法の既存画像へ読み込む。部分読込では左上 (1, 1) から 4×3 を指定する。次の表はこの条件での OpenJDK の結果で、8・11・17・21・25 で例外の型と画素のハッシュが一致した。

| 転送先 | 全体 | 部分 |
| --- | --- | --- |
| `TYPE_3BYTE_BGR` | 正常 | 正常 |
| `TYPE_INT_RGB` など整数型、565・555 | `NullPointerException` | `ClassCastException` |
| `TYPE_USHORT_GRAY` | `NullPointerException` | `NullPointerException` |
| `TYPE_4BYTE_ABGR`、同 PRE | 3 バイト単位で書き込む | 3 バイト単位で書き込む |
| `TYPE_BYTE_GRAY`、`TYPE_BYTE_INDEXED` | `IndexOutOfBoundsException` | 書き込みが指定領域外に及ぶ |
| `TYPE_BYTE_BINARY` | `IndexOutOfBoundsException` | `ClassCastException` |

[`--bmp-destination` の回帰テスト](../tests/compare-image-readers.sh)では、OpenJDK で通常どおり復号した画素を `BufferedImage.setRGB` で転送した結果（再現コードの `converted`）を期待値とする。標準 13 型への全体・部分読込で、unjw が指定された画像を返すことと、転送範囲外を含む画素のハッシュを確認する。

### OpenJDK 8u514 で圧縮 BMP の復号中に配列の範囲外例外が発生する

[圧縮 BMP の再現コード](../tests/fixtures/ImageBmpRasterProbe.java) の `rle-diagnostic` は、幅37・高さ17の画像を反復列と非圧縮の画素列から構成する。入力の作成に BMP ライターは使わない。非圧縮部分は9画素と8画素の2列で、各列のデータ長が奇数バイトなら1バイトの詰め物を加える。

| 入力 | 8u514 の `ImageIO.read` | 11・17・21・25 |
| --- | --- | --- |
| RLE4、反復列と非圧縮列の混在 | `ArrayIndexOutOfBoundsException: 37` | 復号成功 |
| RLE8、移動命令なし | 復号成功 | 復号成功 |
| RLE8、移動命令 (3, 0) または (3, 2) あり | `ArrayIndexOutOfBoundsException: 629` | 復号成功 |

この差は上記の入力で観測したもの。RLE4・RLE8 のすべてのファイルで起きるわけではない。unjw は Java 8 設定でも 11 以降の正常な復号結果を採用する。反復列だけを使う対照ケースは 8u514 でも成功する。

## JPEG のバンド指定

### 2 成分を出力できるが、同じ JDK で読み戻せない

[再現コード](../tests/fixtures/ImageJpegBandsProbe.java) の `two-band-diagnostic` は `TYPE_INT_RGB` の部分画像から緑と青だけを選択する。OpenJDK 8u514・11・17・21・25 で `ImageWriter.write` は成功し、出力したバイト列を同じ JDK の `ImageIO.read` に渡すと `javax.imageio.IIOException` が発生した。unjw は現在、書込時に失敗する。

### RGB565 の緑が 5 ビットに収まらない場合に結果が変動する

OpenJDK 25 で上記コードの `encode(BufferedImage.TYPE_USHORT_565_RGB, new int[]{1, 2, 0})` に相当する入力を調査した。緑のサンプル値 32 を先頭の 5 ビットの位置に移すと、同じ入力でも復号後の赤が 46 と 116 に変動した。通常の比較と再現スクリプトではこの組み合わせを実行しない。緑が 0・1・15・23・31 の場合には全 6 順列を比較している。

## HijrahChronology の上限直後の 1 月

[HijrahCalendarProbe](../tests/fixtures/HijrahCalendarProbe.java) で OpenJDK 8・11・17・21・25 の `HijrahChronology.INSTANCE` を比較した。対応年は 1300～1600 年だが、`date(1601, 1, 1)` と `dateYearDay(1601, 1)` では、下限外の年で送出される `DateTimeException` と異なり `ArrayIndexOutOfBoundsException` が発生する。メッセージは 8 が `3613`、11 以降が `Index 3613 out of bounds for length 3613`。unjw は表の境界を越えて読み出すことなく、対象版の例外を生成する。

また、有効な日付 `HijrahDate.of(1445, 9, 1)` に対して `with(ChronoField.ERA, 1)` を呼ぶと、全 5 版で現在の元号 AH を指定しているにもかかわらず、年を -1444 とした `DateTimeException` が発生した。再現と比較には `bash tests/compare-runtime.sh --hijrah-calendar` を使う。

<a id="week-date-8"></a>

## OpenJDK 8 で区切りなしの週日付を読み戻せない

[CalendarWeekProbe](../tests/fixtures/CalendarWeekProbe.java) で `DateTimeFormatter.ofPattern("YYYYwwe", Locale.UK)` を使うと、2021 年 1 月 1 日は OpenJDK 8・11・17・21・25 のすべてで `2020535` になる。同じ書式で `LocalDate.parse("2020535", formatter)` を呼ぶと、8 は位置 0 で `DateTimeParseException` を送出し、11 以降の比較対象では元の日付に戻る。区切りを入れた `YYYY-'W'ww-e` では 8 でも読み戻せる。unjw は対象版に合わせる。比較には `bash tests/compare-runtime.sh --calendar-week` を使う。

<a id="null-calendar-type"></a>

## 独自の暦で種類が未定義だと文字による日付解析に失敗する

`Chronology.getCalendarType()` は対応する Unicode 暦種別がないときに `null` を返せる。[OpenJdkNullCalendarType](../tests/fixtures/OpenJdkNullCalendarType.java) と [ChronologyDefaultsProbe](../tests/fixtures/ChronologyDefaultsProbe.java) を組み合わせ、米国英語の `DateTimeFormatter.withChronology` で確認した。OpenJDK 8・11・17・21・25 のいずれも数値の月（`MM` の `02`）は解析できたが、`EEE` の `Mon`、`MMM` の `Feb`、`G` の `AD`、`a` の `AM` は `NullPointerException` を原因とする `DateTimeParseException` になった。原因例外には 8・11 ではメッセージが付かない。17 では `<parameter1>`、21・25 では `requestID` への参照を示す。unjw の文字による解析は全版で 21 以降と同じく `requestID` を示す原因例外を返す。数値だけの解析と書式化時の版別の動作は維持する。`bash tests/compare-runtime.sh --provider-parse` で比較する。

<a id="keytab-hole"></a>
## KeyTab の大きな削除済み領域

[KerberosKeyTabProbe](../tests/fixtures/KerberosKeyTabProbe.java) の `hole` は形式 0x0502 のファイルで、正常な鍵の間に長さ −33,000 とゼロ 33,000 バイトの削除済み領域を挿入する。OpenJDK 8u514 では `exists()` は真だが `getKeys()` は空だった。11・17・21・25 では対象の4件が版番号 300、300、4、1 の順で返った。Java 8 設定の unjw も新しい版に合わせてこの領域を読み飛ばす。[比較スクリプト](../tests/compare-keytab.sh) はこの入力だけ Java 8 の比較先をビルド用 JDK に切り替える。

## OpenJDK 8・11 で Matcher が検索領域の終端を越える

[再現コード](../tests/fixtures/RegexRegionPairProbe.java) で `猫猫😀` に対して `region(1, 3)` を指定すると、絵文字の上位サロゲートだけが領域に入る。`((?:猫|猫猫)+)(😀|x)` を検索したとき、8u514 と 11.0.33.1 は `regionEnd() == 3` にもかかわらず `find()` が成功して `end() == 4` となる。17.0.21.1、21.0.2、25.0.2 は一致しない。unjw は全設定で領域内の UTF-16 コード単位だけを照合し、後者に合わせる。

<a id="tomcat-jsp-attribute-namespace"></a>
## Tomcat の互換性メモ — JSPX の名前付き属性で名前空間が失われる

Tomcat 11.0.27 では、`xmlns:b="urn:second"` の下で動的属性を [直接指定](../tests/fixtures/scriptDynamic.jspx)すると URI は `urn:second` になる。[本文指定](../tests/fixtures/scriptNamedNamespace.jspx)の `<jsp:attribute name="b:body">named</jsp:attribute>` では URI が `null` になる。どちらもローカル名は `body`、値は `named` だった。

[Jakarta Pages 4.0 の jsp:attribute](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0) は QName を認めている。[DynamicAttributes.setDynamicAttribute](https://jakarta.ee/specifications/pages/4.0/apidocs/jakarta.servlet.jsp/jakarta/servlet/jsp/tagext/DynamicAttributes.html) に従い、unjw では両方とも接頭辞から解決した URI を渡す。`tests/compare-servlet.sh --jsp-script` で unjw の URI が欠落した場合は失敗とする。

<a id="tomcat-jsp-param"></a>

<a id="tomcat-script-free-alias"></a>

<a id="tomcat-missing-resource"></a>

## Tomcat の互換性メモ — 未設定の環境値と未解決の参照

[独立した三つの WAR](../tests/compare-servlet-unresolved.sh) で組み込み Tomcat 9.0.118・11.0.27 を比較した。String の setter に名前だけを指定した `@Resource` と、存在しない環境値を lookup で指定した場合は、いずれも初回アクセス時に NameNotFoundException で HTTP 500 となった。unjw は前者で [Jakarta EE 11 第 5.4 節](https://jakarta.ee/specifications/platform/11/jakarta-platform-spec-11.0) に従い初期値を維持する。後者は HTTP 500 となる。

未設定の DataSource でも両者が HTTP 500 となった。比較用の Tomcat では DBCP の BasicDataSourceFactory がクラスパスに存在しないため NamingException が発生した。DBCP 同梱時の動作はこの試験の対象外。unjw では設定された接続先がないため注入に失敗する。

<a id="tomcat-resource-lookup"></a>

## Tomcat の互換性メモ — 親クラスに指定した文字列の別名

Tomcat 11.0.27 で、`web.xml` に文字列の環境値 `title` を定義し、Servlet の親クラスの String フィールドに `@Resource(name="otherTitle", lookup="java:comp/env/title")` を指定した。Servlet の生成時に `otherTitle` の検索で `NameNotFoundException` が発生し、HTTP 500 になった。unjw は [別名の試験](../tests/fixtures/ServletResourceAlias.java) のとおり、同じ WAR 内の `title` を解決して注入する。

## Tomcat の互換性メモ — JSPX の接頭辞で ScriptFreeTLV の検査結果が変わる

[翻訳比較](../tests/compare-jsp-tlv.py)で Tomcat 11.0.27 の JspC と JSTL API 3.0.2 を使用した。`jsp` と `j` をともに `http://java.sun.com/JSP/Page` に束縛すると、式を禁止したページで `jsp:expression` は拒否されるが `j:expression` は受理される。禁止した `j:scriptlet` と `j:declaration` も受理された。これは JSP と JSTL の組み合わせでの観測で、OpenJDK 単体の問題ではない。

[Jakarta Pages 4.0](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0) は JSP 文書の要素を名前空間 URI で識別する。unjw の事前変換はどちらの接頭辞にも同じ禁止設定を適用する。`allowExpressions=true` の場合は両処理系とも `j:expression` を許可する。

<a id="tomcat-mapping-record"></a>

## Tomcat の互換性メモ — JSP からリクエストのマッピングを参照すると例外になる

Tomcat 11.0.27 と OpenJDK 25 で、`pageContext.request.httpServletMapping` を変数 `mapping` に保存し、`${not empty mapping.pattern}` を評価すると HTTP 500 になった。`jakarta.el.RecordELResolver` が非公開の `org.apache.catalina.core.ApplicationMapping$MappingImpl` のメンバーを呼び出す際に `IllegalAccessException` が発生した。

unjw は公開インターフェイス `HttpServletMapping` の getter を呼び出す。[比較スクリプト](../tests/fixtures/compare_servlet.py) は [検査ページ](../tests/fixtures/mappingGetters.jsp) を unjw だけに要求し、`pattern` と `servletName` が空でなく、`matchValue` と `mappingMatch` が null でないことを確認する。

## Tomcat の互換性メモ — jsp:attribute で渡した jsp:param の値が分割される

Tomcat 11.0.27 の Jasper は、`jsp:param` の通常の `value` 属性を URL エンコードする一方、`jsp:attribute` の本文で指定した値をそのままクエリーに連結した。次の JSP では、取り込み先の `result.jsp` で `request.getParameter("x")` と `request.getParameter("b")` を確認できる。元のリクエストに同名のパラメーターは含めない。

```jsp
<jsp:include page="/result.jsp">
  <jsp:param name="x"><jsp:attribute name="value">a&b=c</jsp:attribute></jsp:param>
</jsp:include>
```

| 指定方法 | Tomcat 11.0.27 の追加分 | 取り込み先の値 |
| --- | --- | --- |
| `<jsp:param name="x" value="a&b=c"/>` | `x=a%26b%3Dc` | `x` は `a&b=c`、`b` は `null` |
| 上記の本文形式 | `x=a&b=c` | `x` は `a`、`b` は `c` |

[Jakarta Server Pages 4.0 第5.6節・第5.7節](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0)では、パラメーターを転送先の URL に追加する場合、リクエストの文字エンコーディングを使い、名前と値の両方を `application/x-www-form-urlencoded` 形式にするよう定めている。`jsp:attribute` は属性値を指定する別の書式で、この規則の例外にはならない。unjw は両形式とも `a&b=c` を一つの値として渡す。Tomcat 側の不具合認定や修正状況は未確認。

## Tomcat の互換性メモ — 列挙定数と文字列の大小比較

[比較用 Servlet](../tests/fixtures/ServletComparisonProbe.java) の `first` は、定数名が `ZETA`、`toString()` が `display` の列挙定数。Tomcat EL 11.0.27 の `ELProcessor` は `first lt 'ZZZ'` で `ELException` を送出した。[Jakarta EL 6.0 第 1.9.1 節と第 1.25.2 節](https://jakarta.ee/specifications/expression-language/6.0/jakarta-expression-language-spec-6.0) に従い、unjw は `name()` で文字列に変換し、辞書順で比較して `true` を返す。[テスト](../tests/compare-jsp-comparison.sh) では左右を入れ替えた `'ZZZ' gt first` も確認する。等値判定では列挙型への変換が優先され、存在しない名前はエラーになる。

## Tomcat の互換性メモ — jsp:element の属性式で加算が文字列連結になる

Tomcat 11.0.27 で、Jasper が生成する Java ソースを確認した。次の例では属性式の周りに括弧がなく、開始タグを作る文字列に `first` と `second` が順に連結される。

```jsp
<% int first = 10; int second = 2; %>
<jsp:element name="div" total="<%= first + second %>"/>
```

| 直接指定した属性式 | Tomcat 11.0.27 | unjw のコア Wasm と WASI HTTP |
|---|---|---|
| `first + second` | `total="102"` | `total="12"` |
| さらに `difference="<%= first - second %>"` を追加 | String と int の減算としてコンパイルエラー | `total="12" difference="8"` |

[Jakarta Server Pages 4.0 第1.14.1節と第5.11節](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0) は実行時属性値を式の値として扱う。一方、`jsp:element` で直接指定する標準属性は `name` で、出力要素の属性を表す標準の形式は `jsp:attribute`。現在の [unjw の変換処理](../src/wasm/http/servlet/descriptor/pages/scripting/element.rs) は Java 式を括弧で囲んでから連結する。

## Tomcat の互換性メモ — JSPX の tagdependent 本文で XML 属性だけ EL が評価される

Tomcat 11.0.27 の JspC が生成した Java ソースで確認した。`t:run` は [TLD](../tests/fixtures/scriptRaw.tld) で `body-content` に `tagdependent` を指定したタグ。

```xml
<t:run mode="direct">${param.q}<item key="${param.q}"/></t:run>
```

JSPX では本文の `${param.q}` は文字列として出力される。一方、`item` の `key` 属性には `PageContextImpl.proprietaryEvaluate` の呼び出しが生成される。本文中の `jsp:expression` は開始タグと終了タグを含めて文字列になる。これは Jasper の翻訳結果に関する観測で、OpenJDK 単体の問題ではない。[Jakarta Server Pages 4.0 第2.2節](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0) は `tagdependent` の本文を EL 評価の対象から除外している。第6.3.9節と第6.3.10節では XML テンプレートの要素と属性もテンプレートコンテンツとして説明している。unjw では本文中の XML 属性にも第2.2節の例外を適用し、式を文字列のまま渡す。[比較用 JSPX](../tests/fixtures/scriptRaw.jspx) は同じ式をタグの外にも置き、本文外での評価を確認する。

<a id="rowset-composite-key"></a>

## CachedRowSet の挿入前の主キー検査で列名と Java クラス名を比較する

OpenJDK 25 の `CachedRowSetWriter.insertNewRow` は検索結果の先頭行を調べる。`isPKNameValid` は主キー列名と `getColumnClassName` の戻り値を比較するため、通常の列名では事前検査が働かない。また判定対象になっても複合主キー全体の一致を調べていない。

[再現用クラス](../tests/fixtures/RowSetCompositeKeyProbe.java) を H2 2.5.252 で実行した。OpenJDK 17・21・25 では列 A、B に対し、一方だけの一致による誤拒否は再現しなかった。既存行と同じ組のみが拒否された。unjw はこの事前照会を省略し、挿入時の一意性をデータベースに判定させる。

<a id="rowset-empty-resolver"></a>

## OpenJDK 8・11 で空の SyncResolver の参照が NullPointerException になる

[再現用クラス](../tests/fixtures/RowSetResolverProbe.java) は引数なしで生成した `SyncProviderException` から `getSyncResolver()` を取得する。競合がない状態で `getStatus()`、`getConflictValue(1)`、`getConflictValue("ID")` を呼ぶと、OpenJDK 8・11 ではいずれも `NullPointerException` になった。

OpenJDK 17・21・25 では `getStatus()` が `NO_ROW_CONFLICT`（3）を返し、列番号・列名による値の取得はどちらも `SQLException` になる。unjw は全版でこの挙動に統一する。[比較試験](../tests/compare-rowset-resolver.sh) は 8・11 の参照出力の該当 3 箇所だけを補正する。

## RowSet の競合解決時に更新件数を検査しない

OpenJDK 25 の `CachedRowSetWriter.updateResolvedConflictToDB` は、競合解決時にキーで更新し、`executeUpdate()` の戻り値を検査しない。解決を待つ間に同じキーの値が変わると上書きし得る。行が消えても 0 件の更新を検出できず、一意でないキーでは複数行を更新し得る。

unjw の[解決処理](../src/wasm/bytecode/rowset/connection/writer/resolve.rs)は検索時の全列を条件に含め、1 件だけの更新を要求する。[JDBC 試験](../tests/fixtures/RowSetJdbcHost.java)では別接続での変更と行の複製を扱う。[トランザクションの扱い](COMPATIBILITY.md#disconnected-row-sets)。

<a id="rowset-partial-key"></a>

## CachedRowSet.setKeyColumns が無効な列番号を拒否した後に不完全なキーを返す

OpenJDK 8・11・17・21・25 で、列数 3、設定済みキー `[3, 1]` のときに `setKeyColumns(new int[]{1, 4})` を呼ぶと、`SQLException` の後に `getKeyColumns()` が `[1, 0]` を返した。[API の列番号の条件](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql.rowset/javax/sql/rowset/CachedRowSet.html#setKeyColumns(int%5B%5D))を満たさない 0 が残る。配列の長さが列数を超える場合は変更前のキーが残る。

[再現用クラス](../tests/fixtures/RowSetKeysProbe.java) に引数 `invalid` を渡すと、例外の種類と直後の配列を表示する。OpenJDK 25 の実装では、長さを検査してから新しい配列をフィールドに設定し、各列番号を検査しながらコピーするため、失敗した位置以降は初期値のまま残る。

unjw は全対象版で列番号の検査を完了してから配列を更新し、例外時は元のキーを保持する。

<a id="rowset-insert-delete"></a>

## CachedRowSet の挿入行で deleteRow が ClassCastException を送出する

OpenJDK 21 で既存行から `moveToInsertRow()` に移り、`deleteRow()` を呼ぶと、内部の `InsertRow` を `Row` に変換しようとして `ClassCastException` が発生した。unjw は [JDBC の deleteRow](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/ResultSet.html#deleteRow()) に従い、既存の行を変更せず `SQLException` を送出する。[比較試験](../tests/compare-rowset-cancel.sh)は、この呼び出しに限り参照 JVM の例外名を補正し、unjw では `SQLException` を要求する。

<a id="rowset-cancel-timing"></a>

## CachedRowSet.cancelRowUpdates が updateRow の後だけ変更を取り消す

[JDBC の cancelRowUpdates](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/ResultSet.html#cancelRowUpdates()) は、`updateRow()` より前の変更を取り消し、呼び出し後は変更しないと定める。

[再現用クラス](../tests/fixtures/RowSetCancelProbe.java) に `timing` を渡すと、OpenJDK 8・11・17・21・25 のすべてで、初期値 10 を 20 に変更して取り消した直後も 20 が残り、列は更新済みだった。続いて 30 を設定し、`updateRow()` の後で取り消すと 10 に戻り、行と列の更新フラグが消えた。OpenJDK 25 の `CachedRowSetImpl` は行の更新フラグが立っているときだけ取り消す。

<a id="png-incompatible-trns"></a>

## PNG の透過色と出力先の色種別が合わないと再読込できない

OpenJDK 8・11・17・21・25 で、グレーまたは RGB の透過色（`tRNS`）がある PNG から `getImageMetadata(0)` を取得し、別の `TYPE_INT_ARGB` 画像とともに `IIOImage` に渡して PNG に保存した。RGB の透過色を `TYPE_BYTE_GRAY` に渡した場合も同様に、書き込みは成功するが、長さが `ff ff ff ff` の `tRNS` ヘッダーの直後に `IDAT` が続く。保存結果を同じ JDK の `ImageIO.read` に渡すと `IIOException: Error skipping PNG metadata` になった。

OpenJDK 25 の `PNGImageWriter.write_tRNS` は色種別を確認する前にチャンクの書き込みを始め、不一致の場合に長さと CRC を確定せずに戻る。グレーの透過色を RGB 画像に渡す場合は 3 成分に同じ値を使用するため、この問題は発生しない。

unjw は出力先の色種別に合わない透過色だけを省略し、画像自体のアルファ値を保持する。[再現用クラス](../tests/fixtures/ImagePngMetadataProbe.java) を引数 `incompatible` で実行すると、不正なチャンク長や不適合な `tRNS` がないことを確認し、再読込後の画素とアルファの有無を検査する。

<a id="png-text-limit"></a>

## PNG の圧縮テキストの展開上限が JDK の更新版によって異なる

[比較用画像](../tests/fixtures/ImagePngTextProbe.java) に、展開するとそれぞれ 262,145 バイトになる ASCII 本文を `zTXt` と圧縮 `iTXt` で格納した。比較した OpenJDK 8・11・17・25 では読み込み時も再保存後も各 262,144 文字、21.0.2+13 では各 262,145 文字になった。21 系の全更新版に共通する差とは限らない。

unjw は Java 21 設定を含め、全版で圧縮本文 1 件につき展開後 256 KiB までを使用する。比較スクリプトの `--png-text` では、Java 21 の参照 JVM だけに `limit-reference` を渡してこの差を補正する。unjw の出力には補正を行わない。テストクラスを引数なしで直接実行すると各 JVM の実際の長さとハッシュ値を確認できる。
