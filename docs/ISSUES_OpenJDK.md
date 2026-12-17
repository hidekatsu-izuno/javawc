# OpenJDK で再現した不具合と互換性上の注意点

javawc の開発中に見つけた現象を、OpenJDK 単体で再現した結果とともに記録する。ここに記載した項目はプロジェクト内での観測であり、OpenJDK 側での不具合認定や修正状況は未確認。javawc 側の残課題と判断待ちの項目は [PLAN.md](PLAN.md#todo-images) で管理する。

## 再現方法

リポジトリのルートで、JDK 11 以上の `javac` を使って実行する。引数を省略すると PATH 上の `java` を使う。複数の JDK を照合するには、各 `java` のパスを引数に並べる。

```sh
tools/low-load bash tests/probe-openjdk-issues.sh
```

[再現スクリプト](../tests/probe-openjdk-issues.sh) はバージョンと観測値を表示する。将来の JDK で修正された場合も差を読めるよう、問題のある出力を成功条件にはしていない。

| 対象 | 確認した OpenJDK |
| --- | --- |
| GIF・BMP・JPEG の 2 成分出力 | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| TIFF | 11.0.33.1、17.0.21.1、21.0.2、25.0.2 |
| XSLT | 8u514、11.0.33.1、17.0.21.1、21.0.2、25.0.2 |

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

OpenJDK 25 の XSLTC の `compiler/Text.java` は直近の親のリテラル結果要素だけを調べている。javawc でもスタイルシート内の空白について同じ扱いにした。入力 XML に適用する `xsl:strip-space` とは別の処理になる。

### 同じ Transformer を再利用すると先頭要素の照合結果が変わる

スタイルシートは各 group 内の最初の i を F、最後を L、指定属性に一致した要素を K、それ以外の i をハイフンで出力する。文書 A を変換した後に同じ Transformer で文書 B を変換すると、B の 2 番目の group の先頭要素が通常の i として処理される。同じ Templates から新しい Transformer を生成して B を変換すると、その要素は F になる。再利用の有無だけで B の結果が異なる。OpenJDK 25 の XSLTC では StepPattern が数値位置述語のイテレーターを変換器に保持する。javawc では親子の文書内位置だけを Transformer ごとに保持する。元の DOM は保持しない。[XSLT 1.0 §5.2](https://www.w3.org/TR/xslt-10/#patterns) では位置述語を対象ノードとその兄弟に対して評価する。

### 空要素を引数として渡すと真偽値が変わる

変数の本文で空要素 `<empty/>` を作成し、同じ値を名前付きテンプレートに渡す。変数を直接 boolean に変換すると true、渡した引数を変換すると false になる。引数の既定値を同じ空要素にした場合も false になる。[XSLT 1.0 §11.1](https://www.w3.org/TR/xslt-10/#section-Result-Tree-Fragments) では、結果ツリー断片に対して許可された演算はルートノードを 1 つ含むノード集合と同様に扱う。文字列値が空でもこの集合は空ではない。javawc では引数として受け取った断片の真偽値を文字列値から求め、copy-of 用に元の構造を保持する。

### 別の xsl:number の明示値が次の兄弟の採番に影響する

同じ親の下の 3 個の i 要素について、各回で `<xsl:number format="(001)"/>` と `<xsl:number value="position()+25" format="A"/>` を順に実行する。兄弟の順番と英字を独立に計算すると `(001)Z(002)AA(003)AB` になる。5 版とも 2 個目と 3 個目に直前の英字に対応する 26 と 27 が出た。Transformer の再利用や並べ替えは不要。OpenJDK 25 の XSLTC は count と from を省略した場合に同じ level の NodeCounter を共有する。setStartNode を呼んでも setValue で指定した値が残る。javawc でも同じ範囲で明示値を保持する。[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) の numbers を参照。

### key() の検索結果で count() が反復件数と一致しない

[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) で、属性 v が順に a、b、a の 3 要素に対し、検索値を含むノード集合を `key('k',r/find)` に渡す。検索値が b、a の場合も b、a、b の場合も、xsl:for-each は文書順に 1、2、3 の 3 要素を出力する。同じ式を count() に渡すと、入力に存在する i 要素の総数を超える 4 が返る。上記 5 版で再現した。OpenJDK 25 の KeyIndexIterator は複数回ヒットした場合にヒープを使う。getLast が reset 後に数えると、先頭の初期値も 1 件に含まれる。javawc では直接の count(key(...)) だけにこの差を反映する。反復時は文書順に重複を除いた結果を返す。

## TIFF の標準メタデータ

[再現コード](../tests/fixtures/OpenJdkTiffIssues.java) は `TIFFDirectory` と標準ツリー `javax_imageio_1.0` の変換だけを行う。

### インチ単位の画像位置が実寸の10倍になる

`ResolutionUnit`（296）をインチにして `XPosition`（286）と `YPosition`（287）にそれぞれ分数 1/2 を設定する。実寸は 12.7 mm だが、標準ツリーの `HorizontalPosition` と `VerticalPosition` はともに `127.0` になる。換算係数が 254 になっている。

**javawc の方針は OpenJDK 互換。** [位置の変換処理](../src/wasm/bytecode/desktop/tiff/directory/standard.rs)ではこの係数を維持する。対象は画像の位置情報に限られ、画素寸法や画素値は変わらない。

### NewSubfileType を標準ツリー経由で復元できない

`NewSubfileType`（254）を LONG 型の値 1 として設定すると、標準ツリーに `SubimageInterpretation=ReducedResolution` が出力される。同じツリーを空の TIFF メタデータへ `mergeTree` すると、SHORT 型で復元しようとして次の例外が発生する。

```text
java.lang.IllegalArgumentException: Illegal data type Short for tag "NewSubfileType"
```

javawc で LONG 型に補正するかは確認待ち。タグを保持したい場合は標準ツリーへの変換を避け、TIFF 固有のツリーを使う。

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

[同一ファイルを交換するテスト](../tests/fixtures/ImageInterlacedGifProbe.java)では javawc が元の行順を復元した。javawc は行を保持し、明示的な指定や画像メタデータがない場合に限って高さ2〜4の出力を順次形式にする。これにより OpenJDK での行欠落を避ける。

### 開始パスを1以上にすると出力先が更新されない

高さ16の画像を使い、色番号203で埋めた出力先に `setSourceProgressivePasses(first, 1)` で1パス分を読み込む。入力の色番号は1〜16なので、更新された行を区別できる。

| 開始パス | 0 | 1 | 2 | 3 |
| --- | ---: | ---: | ---: | ---: |
| 各パスの行数 | 2 | 2 | 4 | 8 |
| OpenJDK で更新された行数 | 2 | 0 | 0 | 0 |

javawc は開始パスが1以上の場合に全行を読み込む。指定したパスだけを読む処理と OpenJDK の挙動のどちらを採用するかは確認待ち。

## BMP の部分読み込みとバンド指定

### 既存の白い画素を黒で上書きできない

[再現コード](../tests/fixtures/OpenJdkImageIssues.java)で黒3画素の1ビット BMP を、白5画素の既存画像の位置 (1, 0) に読み込む。上書き後の色番号は `10001` になるはずだが、実際には `11111` のままになる。部分転送時に元の値とのビット OR を取るため、既に立っているビットを消せない。

javawc でも1・4ビットの部分転送でこの挙動を維持する。全行をそのまま読み込む場合は値を置き換える。[非ゼロの既存画像を使う比較](../tests/fixtures/ImageBmpRasterProbe.java)で両者を照合する。

### 24ビット BMP のバンド指定に関する注意点

[バンド指定の診断](../tests/fixtures/ImageBmpBandsProbe.java)では、`TYPE_INT_RGB`、`TYPE_INT_BGR`、`TYPE_3BYTE_BGR` の書き込み時に、全成分を元の順序で指定する `setSourceBands(new int[]{0,1,2})` でも `IllegalArgumentException` が発生する。

また、既存の3成分画像に一部を読み込む際、範囲外のバンド番号 3 を指定すると隣接する画素に影響する場合がある。これは無効な引数を渡す診断用の例であり、利用可能なバンドとして扱わない。どちらも javawc での再現方針は確認待ち。

### OpenJDK 8u514 で圧縮 BMP の復号中に配列の範囲外例外が発生する

[圧縮 BMP の再現コード](../tests/fixtures/ImageBmpRasterProbe.java) の `rle-diagnostic` は、幅37・高さ17の画像を反復列と非圧縮の画素列から構成する。入力の作成に BMP ライターは使わない。非圧縮部分は9画素と8画素の2列で、各列のデータ長が奇数バイトなら1バイトの詰め物を加える。

| 入力 | 8u514 の `ImageIO.read` | 11・17・21・25 |
| --- | --- | --- |
| RLE4、反復列と非圧縮列の混在 | `ArrayIndexOutOfBoundsException: 37` | 復号成功 |
| RLE8、移動命令なし | 復号成功 | 復号成功 |
| RLE8、移動命令 (3, 0) または (3, 2) あり | `ArrayIndexOutOfBoundsException: 629` | 復号成功 |

この差は上記の入力で観測したもの。RLE4・RLE8 のすべてのファイルで起きるわけではない。javawc は Java 8 設定でも 11 以降の正常な復号結果を採用する。反復列だけを使う対照ケースは 8u514 でも成功する。

## JPEG のバンド指定

### 2 成分を出力できるが、同じ JDK で読み戻せない

[再現コード](../tests/fixtures/ImageJpegBandsProbe.java) の `two-band-diagnostic` は `TYPE_INT_RGB` の部分画像から緑と青だけを選択する。OpenJDK 8u514・11・17・21・25 で `ImageWriter.write` は成功し、出力したバイト列を同じ JDK の `ImageIO.read` に渡すと `javax.imageio.IIOException` が発生した。javawc は現在、書込時に失敗する。

### RGB565 の緑が 5 ビットに収まらない場合に結果が変動する

OpenJDK 25 で上記コードの `encode(BufferedImage.TYPE_USHORT_565_RGB, new int[]{1, 2, 0})` に相当する入力を調査した。緑のサンプル値 32 を先頭の 5 ビットの位置に移すと、同じ入力でも復号後の赤が 46 と 116 に変動した。通常の比較と再現スクリプトではこの組み合わせを実行しない。緑が 0・1・15・23・31 の場合には全 6 順列を比較している。

## HijrahChronology の上限直後の 1 月

[HijrahCalendarProbe](../tests/fixtures/HijrahCalendarProbe.java) で OpenJDK 8・11・17・21・25 の `HijrahChronology.INSTANCE` を比較した。対応年は 1300～1600 年だが、`date(1601, 1, 1)` と `dateYearDay(1601, 1)` では、下限外の年で送出される `DateTimeException` と異なり `ArrayIndexOutOfBoundsException` が発生する。メッセージは 8 が `3613`、11 以降が `Index 3613 out of bounds for length 3613`。javawc は表の境界を越えて読み出すことなく、対象版の例外を生成する。

また、有効な日付 `HijrahDate.of(1445, 9, 1)` に対して `with(ChronoField.ERA, 1)` を呼ぶと、全 5 版で現在の元号 AH を指定しているにもかかわらず、年を -1444 とした `DateTimeException` が発生した。再現と比較には `bash tests/compare-runtime.sh --hijrah-calendar` を使う。

<a id="week-date-8"></a>

## OpenJDK 8 で区切りなしの週日付を読み戻せない

[CalendarWeekProbe](../tests/fixtures/CalendarWeekProbe.java) で `DateTimeFormatter.ofPattern("YYYYwwe", Locale.UK)` を使うと、2021 年 1 月 1 日は OpenJDK 8・11・17・21・25 のすべてで `2020535` になる。同じ書式で `LocalDate.parse("2020535", formatter)` を呼ぶと、8 は位置 0 で `DateTimeParseException` を送出し、11 以降の比較対象では元の日付に戻る。区切りを入れた `YYYY-'W'ww-e` では 8 でも読み戻せる。javawc は対象版に合わせる。比較には `bash tests/compare-runtime.sh --calendar-week` を使う。

<a id="null-calendar-type"></a>

## 独自の暦で種類が未定義だと文字による日付解析に失敗する

`Chronology.getCalendarType()` は対応する Unicode 暦種別がないときに `null` を返せる。[OpenJdkNullCalendarType](../tests/fixtures/OpenJdkNullCalendarType.java) と [ChronologyDefaultsProbe](../tests/fixtures/ChronologyDefaultsProbe.java) を組み合わせ、米国英語の `DateTimeFormatter.withChronology` で確認した。OpenJDK 8・11・17・21・25 のいずれも数値の月（`MM` の `02`）は解析できたが、`EEE` の `Mon`、`MMM` の `Feb`、`G` の `AD`、`a` の `AM` は `NullPointerException` を原因とする `DateTimeParseException` になった。原因例外には 8・11 ではメッセージが付かない。17 では `<parameter1>`、21・25 では `requestID` への参照を示す。`bash tests/compare-runtime.sh --provider-parse` で比較する。
