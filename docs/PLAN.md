# javawc のアーカイブコンパイラと標準ランタイムの計画

**✅ 完了** は、実装と動作確認を終えた項目の目印とする。分野別の[残課題一覧](#残課題一覧)から関連箇所へ移動できる。OpenJDK 単体で再現した不具合と互換性上の注意点は [ISSUES_OpenJDK.md](ISSUES_OpenJDK.md) に記録する。

## プロジェクト共通方針

### ライセンスと参照資料

- **ライセンス**　本プロジェクトのライセンスは `GPL-2.0-only WITH Classpath-exception-2.0` とする（[Cargo.toml](../Cargo.toml)・[LICENSE](../LICENSE)）。
- **参照資料の扱い**　`third_party/openjdk` と `third_party/tomcat` は互換性確認や Rust 再実装のための参照資料に限定し、直接リンクや Cargo パッケージへの同梱は行わない。通常のビルドおよび実行はホスト上の JDK インストールに依存しない。
- **出典と再現性の記録**　外部ライブラリや Unicode・ロケール等のデータを取り込む場合は、配布元・バージョン・変更箇所・ライセンスおよび例外指定を記録し、同じ入力から再生成できるようにする。

### 標準モジュール実装と対象範囲

- **標準モジュールの Rust 実装原則**　Java SE・Jakarta EE・`jdk.internal`・`jdk.unsupported` の標準モジュールは Java ソース同梱ではなく Rust ランタイム（および必要に応じた WasmGC ローワリング）として実装する。標準 API の本体を Java ファイルとして持ち込まない。例外はブラウザー表示モードのゲスト側ブリッジ（[View.java](../src/wasm/bytecode/link/browser/View.java)）に限定する。
- **対象・対象外モジュール**　`java.se`（各版のプレビュー API は原則対象外、正式化 API は対象）、Jakarta EE Core Profile 11 と追加 8 仕様、`jdk.unsupported`（3 パッケージ）を対象とする。`jdk.*`（`jdk.unsupported` と必要分の `jdk.internal` を除く）、`javafx.*`、`javax.swing` は移植対象外とする。
- **AWT と Applet の二本立て方針**
  - **ヘッドレス実行**: 通常実行（`javawc-cli run` を含む）はヘッドレス OpenJDK 互換を基準とし、`Applet` の生成は `HeadlessException` とする。[Java SE 25 の API 宣言集計](JAVA_SE_25.md)はヘッドレス向けを対象とし、ブラウザー表示専用実装やデスクトップ専用 API を含めない。
  - **ブラウザー表示モード**: `compile --main-class` / `--applet-class` と `serve --listen HOST:PORT` による WebSocket ベースのブラウザー実行では、`java.awt` の完全実装および `java.applet`（`AccessibleApplet` を含む）を対象とする。アクセシビリティを重視し、標準コンポーネントは HTML 要素に対応付け、独自描画のみ Canvas（PNG 等）を用いるハイブリッド方式とする。OS ネイティブ GUI は当面実装せず、`run` 時はヘッドレスとして起動する。
- **ランタイムクラス優先と既定無効機能**　対象 Java 版と機能設定でランタイムが提供するクラスは、アプリの JAR・WAR・外部クラスパス・分割 Wasm に同名クラスがあっても常にランタイム側を優先する（[クラス解決の共通原則](#runtime-class-priority)）。RMI と OpenTelemetry は既定で無効とし、明示的に有効化した場合のみ起動する。

### 互換性・セキュリティ・設定ファイル

- **JDK の版による受理範囲の違い**　同じ API と入力で、旧版ではエラーになり新版では正常に処理できる場合は、旧版向けの javawc でも新版の動作を採用できる。比較では旧版でのエラーと新版での成功を区別し、採用した動作の参照版を明記する。両方の版で成功して結果が異なる場合は、この方針の対象外とする。
- **仕様準拠と実装非移植**　Jakarta API の互換性は各 Jakarta 仕様と HTTP 規定を基準とし、Tomcat や Jersey の丸ごと移植は行わない（参照実装はテスト比較にのみ用いる）。ただし Spring Boot 等で広く使われる Tomcat の `META-INF/context.xml` は主要設定を特別対応する。
- **動的プロキシとハッシュ値**　動的プロキシの番号付けは OpenJDK 互換とする。ハッシュ値の計算方法は最新 JDK の方式に合わせる。
- **安全性優先の例外**　セキュリティ上のリスクがある旧仕様や秘密鍵の長期保持は、OpenJDK 互換より安全側を優先し、差異をドキュメントに明記する（例：`KeyTab` は鍵をメモリに保持せず取得ごとに再読込・解放前消去、SASL の `DIGEST-MD5` と `NTLM` は既定無効で明示有効化時のみ提供）。
- **`SecurityManager`・`AGENT_SANDBOX`・`jwc.config.json`**　独自のサンドボックス機能（`AGENT_SANDBOX`）は廃止する。Java 17 以前を含め全バージョンで `SecurityManager` は常に `null` を返す。`jwc.config.json` はセキュリティポリシーではなく、明示的な `--config` 指定時に CLI オプションの既定値を渡す設定ファイルに限定する（[cli_config.rs](../src/cli_config.rs)）。

### 依存クレート・パッケージング・AOT キャッシュ

- **依存の最小化と選定基準**　依存クレートは少ないほど良く、重複する役割のクレートは統一・削除する（例：`ring` の削除、`roxmltree` を `fastxml` へ統一）。古いクレートは最新版を使用する。基本は高速・安定な Pure Rust クレートを優先する一方、暗号・TLS（`javax.crypto`・`javax.net.ssl`・`java.xml.crypto`）はプラットフォームの OpenSSL を使う。文字コード表の二重持ちと非互換を避けるため、`third_party/encoding_rs` にパッチを当てて全依存で共有し、`encoding_rs` 互換より Java 互換を優先する。
- **単一ネイティブ実行ファイル化（`javawc-cli native`）**　JAR・WAR を AOT コンパイルしてランタイムと結合し 1 ファイル化する。未使用のランタイム処理は除去し、リフレクション等で実行時に名前参照されるクラスは `--keep-class` オプションで明示保持する。ホスト関数の依存関係別サブグループ化は全 API 実装後に最終工程として行う（[第57節](#57-全-api-実装後にホスト関数を依存関係ごとにサブグループ化する)）。
- **ライセンス分離用の分割出力（`--split-jar`）**　ライセンス上 1 バイナリに統合できないライブラリに対応するため、`--split-jar` で JAR 名または WAR 内の JAR 名を指定して別 Wasm モジュールへ分割出力できるようにする。
- **AOT キャッシュ**　既定では AOT 成果物をハッシュ付きファイルとしてディスクに保存・再利用し、メモリ常駐による肥大化を抑える。無効化にはディレクトリ名 `off` との衝突を避けるため実行時オプション `--no-aot-cache` を用いる。リソース変更時の AOT キャッシュ再利用は行わない。

### ローカル開発・ビルド・ドキュメント運用

- **負荷制御とディスク保護（[AGENTS.md](../AGENTS.md)）**　Linux・WSL ではビルド・テスト・比較実行を必ず `tools/low-load` 経由で実行し、並列数・CPU・I/O 負荷を制限する。共有の `target/debug/javawc-cli` を直接再利用し、実行ごとの CLI コピー、新しい Cargo プロファイル、別 target ディレクトリを増やさない。`low-load` がディスク空き容量不足を報告した場合はチェックを回避せず重いコマンドを停止する。
- **ビルド頻度と検証**　標準 API は関連する複数機能を並行実装し、ビルドは頻繁に回さず変更がまとまった段階で一括実行して実装を優先する。軽量な比較テストで動作を確認し、未検証の項目は完了扱いにしない。
- **ドキュメント記載ルール**　[README.md](../README.md) の API 一覧はパッケージ単位の宣言件数とランタイム固有の特別対応（備考）のみを記載し、Javadoc で自明な API 説明は省く。`JDK compatibility extensions` は `Java SE and Jakarta packages` の後ろに配置する。[COMPATIBILITY.md](COMPATIBILITY.md) には互換性がない場合（非互換・未対応・制限・OpenJDK や仕様との差異）のみを記載し、互換性があることを示す記述は書かない。`PLAN.md` では同じ課題を 1 行にまとめ、確認済みの項目に `✅` を付ける。

## 実装中 — `jdk.unsupported` の互換性

Java SE とは別に、OpenJDK 25 の `jdk.unsupported` が公開する 3 パッケージを対象とする。参照 JDK のクラスはリンクしない。

- ✅ `com.sun.nio.file` の列挙型 4 種と Linux の監視感度指定を `tests/compare-extended-watch.sh` で確認した。
- ✅ `sun.reflect.ReflectionFactory` の外部化用コンストラクタ、初期化子の検出、`readObjectNoData` の取得と呼び出し、例外作成、永続フィールドの複製を確認した。
- ✅ `tests/compare-serialization-defaults.sh` で既定の読み書きハンドル 2 件を OpenJDK 25 と比較した。8 種のプリミティブ型、参照型、永続フィールドの選択、ストリームのオーバーライド、非アクティブ時の例外と仮想 `ReflectionFactory.class` の公開宣言 14 件を確認した。対象はリンク済みのアプリケーションクラス。
- ✅ `newConstructorForSerialization` の 2 形式を `tests/compare-serialization-constructor.sh` で OpenJDK 21・25 と比較した。親コンストラクタの自動選択と引数付きの明示指定、子の初期化の省略、通常のコンストラクタとの分離を確認した。実行時定義クラスと `Object` 以外のプラットフォームクラスへの適用は未確認。
- ✅ 直列化用コンストラクターの選択をクラス別の表に変更し、上記の 2 形式を OpenJDK 21・25 で再比較した。`tests/compare-serialization-constructor.sh --rows` では 260 個の子クラスを逆順に調べ、計 520 回のインスタンス生成を OpenJDK 25 と比較した。`tests/compare-spring.sh nested-scan --measure-wasm` の変更前後で最大関数本体は 324,614 B から 137,922 B、全体は 162,021,134 B（327,067 関数）から 161,866,951 B（327,099 関数）に変化した。変更前の最大関数は明示指定の `newConstructorForSerialization`。Spring Boot の AOT 実行時間・最大 RSS は今回の計測に含まない。
- ✅ `tests/compare-jdk-unsupported.sh` でゲスト内のシグナル処理とハンドラー交換、`Unsafe` の代表的な定数と通常のアクセス制限を OpenJDK 21・25 と比較した。
- ✅ `tests/compare-unsafe.sh` で `theUnsafe` のリフレクション取得、配列・インスタンス・静的フィールドの読み書き、比較交換、加算、入れ替えを確認した。
- ✅ [UnsafeInitializeProbe](../tests/fixtures/UnsafeInitializeProbe.java) で、リンク済みクラスに対する `ensureClassInitialized` と `shouldBeInitialized` を OpenJDK 8・11・17・21 と比較した。親クラスの初期化、再入、失敗後の再試行、空クラス、配列、プリミティブ型を含む。Java 25 の仮想クラスの公開宣言も再確認した。
- ✅ `Unsafe.allocateInstance` のクラス初期化、コンストラクタの省略、仮想呼び出し、不正な割り当ての例外を確認した。配列・フィールド・割り当ての 3 試験は 8・11・17・21 ターゲットで OpenJDK 21、25 ターゲットで OpenJDK 25 と比較済み。
- ✅ `Unsafe.allocateInstance` の割り当て先を 64 クラス番号ごとに分割し、二分探索と `br_table` で選択するようにした。`tests/compare-unsafe.sh AllocatePages` で具象 165・抽象 28 クラスの初期化と割り当てを OpenJDK 25 と比較した。`Allocate` では初期化に失敗したクラスの再試行も含め、8・11・17・25 ターゲットを OpenJDK 25、21 ターゲットを OpenJDK 21 と比較した。Spring Boot の `nested-scan --measure-wasm` は 161,846,356 B、327,364 関数、最大関数本体 137,922 B。今回の計測には Spring Boot の AOT 実行を含めていない。
- ✅ `Unsafe` のゲスト領域の確保・再確保・解放、数値とアドレスの読み書き、配列と領域間のコピーを 5 ターゲットで比較した。`tests/compare-unsafe-foreign.sh` で Java 25 の `Arena` との双方向の読み書きも確認した。
- ✅ `LockSupport` と共有する待機許可、OS の負荷統計、直接バッファの解放とビューの拒否を 11・17・21・25 ターゲットで比較した。
- ✅ `tests/compare-foreign-archives.sh` で JAR・Spring Boot fat JAR・実行可能 WAR のアプリを OpenJDK 25 と比較した。デコーダーのクラスローダーによる `Unsafe` のクラス同一性と仮想リソースの取得、アプリ側の `Arena` の読み取りを、元アーカイブを移動した後の Wasm でも確認した。
- ✅ `tests/compare-unsafe-declarations.sh` で仮想 `Unsafe.class` の公開メソッド 87 件とフィールド 20 件を OpenJDK 25 の `javap -public` と照合した。
- ✅ `UnsafeNativeProbe` で非整列の読み書き、配列要素をまたぐ書き込み、ゲストアドレスでの比較交換と加算を 5 ターゲットで確認した。範囲外や解放後のアクセスは `tests/check-unsafe-guest-bounds.sh` で 8・25 のゲストのみ検証した。
- ✅ `tests/compare-signal-thread.sh` でシグナルの非同期配送、登録したオブジェクトの同一性、ハンドラーの交換、スレッド属性と未捕捉例外の処理を検証した。21・25 は同じ版の OpenJDK、8・11・17 は OpenJDK 25 と比較した。
- ホストからのシグナル配送、HotSpot の予約シグナル、スレッド間のメモリ順序、マップ済み領域の解放時期の検証が残る。

<a id="scope-script"></a>

## ✅ `javax.script` から Wasmtime で Wasm を実行する

[組み込みプロバイダー](../src/wasm/bytecode/script/wasm.rs) と [Wasmtime 側の実装](../src/runtime_cli/archive/script.rs) を追加した。Java アプリケーションの AOT コンパイル後、実行中の Java コードから別の Wasm コアモジュールを読み込める。[使用例](../README.md#run-wasm-from-java) を参照。

- [x] `ScriptEngineManager` は名前・拡張子 `wasm` と MIME 型 `application/wasm` を受け付ける。明示登録とアーカイブ内のプロバイダーを優先する。
- [x] `eval` と `Compilable.compile` は `String` と `Reader` の WAT を受け付ける。バイナリは `Invocable.invokeMethod(source, "compile")` または `"eval"` に `byte[]` か `InputStream` を渡す。ストリームは呼び出し元が閉じる。
- [x] `CompiledScript` はコンパイルしたモジュールを再利用する。評価のたびに新しいストアを生成し、成功時にそのエンジンのインスタンスを置き換えて `null` を返す。`invokeFunction` は現在の状態を引き継ぐ。`AutoCloseable.close()` は現在のインスタンスへの参照を外す。到達不能のハンドルは GC が解放し、再評価もできる。数値型は i32・i64・f32・f64 の順に Integer・Long・Float・Double と対応し、戻り値は0件なら `null`、複数なら `Object[]` とする。
- [x] 通常の Java 実行に計測コストを加えず、スクリプト間で燃料計測付きの Wasmtime エンジンを共有する。入力と変換後の Wasm は各 1 MiB まで。インスタンスごとにリニアメモリ 16 MiB、テーブル1個で 16,384 要素、開始関数と以後の呼び出しを合計して燃料 1,000 万単位までとする。コンパイラのメモリと全インスタンスの合計は対象外。`bindings` の不変数値グローバルだけを評価時の `ScriptContext` から取得する。ホスト関数と WASI は渡さない。検証・リンク・トラップの診断を `ScriptException` の原因に保持する。未定義の関数には `NoSuchMethodException` を返す。
- [x] [同一モジュールの比較](../tests/wasm_script.rs) は `cargo test --test wasm_script -- --ignored` で実行する。Wasmtime 単体と Java 8・11・17・21・25 向けの [Java アプリ](../tests/fixtures/WasmScriptProbe.java) で、状態の分離と再利用、数値型、複数戻り値、トラップ、実行制限、禁止されたインポートを検証した。既存の `tests/compare-script.sh` では5版の OpenJDK とアプリ提供エンジンの挙動を比較した。Java SE 25 の [標準 API 宣言数](JAVA_SE_25.md) は12型、119メソッド・コンストラクター、15フィールド。エンジン固有の動作はこの宣言数に含めない。

<a id="scope-jmx"></a>

## 実装中 — JMX の全機能と OpenTelemetry Java API の Rust 移植

**承認済みの方針**　RMI と OpenTelemetry はどちらも既定で無効とする。ランタイムの設定でそれぞれを明示的に有効にした場合に限り起動する。一方を有効にしても他方の設定は変えない。ローカル JMX はどの設定でも利用できる。

<a id="runtime-class-priority"></a>

**クラス解決の共通原則（実装方針）**　対象の Java バージョンと機能設定でランタイムが提供するクラスは、常にランタイム側を優先する。同じバイナリ名のクラスがアプリの JAR、WAR の `WEB-INF/classes`・`WEB-INF/lib`、外部クラスパス、分割した Wasm にあっても、アプリ側の定義を参照・初期化しない。ランタイムが提供しないクラスは通常のクラスローダーの探索順に従う。判定はクラス単位で行い、同じ JAR にあるアプリ固有のクラスまで除外しない。

コンパイル時の参照解決、最適化、分割モジュールのリンク、実行時の `Class.forName`・リフレクションで同じ定義を使用する。設定により提供元が変わるクラスは、無効時に必要なアプリ側の定義をビルド時に削除しない。設定を確定する前に片方の実装をインライン化せず、異なる提供元を前提に生成した AOT コードを誤って再利用しない。

| 機能 | 未設定・無効時 | 明示的に有効にした場合 |
| --- | --- | --- |
| RMI | 同一ランタイム内の登録と呼び出し、外部レジストリでの一覧取得とレジストリ参照の検索・登録・変更・解除、複数インターフェースを持つ外部サービスの呼び出しに対応。外部からの接続待ち受けとリモート JMX は未対応。 | 設定した接続先や待ち受け先で RMI と標準 JMX コネクターを利用できる。 |
| OpenTelemetry | **OFF** ではランタイムの OpenTelemetry Java API を解決対象から外し、WAR・JAR などに含まれるアプリ側の API を使う。ランタイムは Rust SDK の初期化、定期収集、外部送信を行わない。アプリ独自の計測はアプリの設定に従う。 | **ON** ではランタイム同梱の API を使い、WAR・JAR などに含まれる同名の OpenTelemetry API は参照しない。Rust 版 API・SDK で計測し、設定に従って OTLP で出力する。 |

JMX の登録状態と管理操作は `MBeanServer` が管理する。メモリ、GC、CPU、スレッドの計測元を JMX と OpenTelemetry で共有し、OpenTelemetry の有効時には指定した MBean 属性もメトリクスとして出力できるようにする。ローカルの属性取得・更新、操作呼び出し、通知配送は外部への送信状況に依存させない。

**✅ 管理情報の復元**　[メモリ使用量としきい値通知](../tests/fixtures/MemoryCompositeProbe.java) の `MemoryUsage.from` と `MemoryNotificationInfo.from` は、必要な項目の名前と型を検査し、追加の項目を許容する。通常のコンストラクターで検査する使用量の大小関係は復元時に再検査しない。通知内の使用量が null の場合、通知オブジェクトを復元して `getUsage()` は null を返す。通知の自動発行はこの変換の対象外とする。

[ロック情報](../tests/fixtures/LockCompositeProbe.java) と [モニター情報](../tests/fixtures/MonitorCompositeProbe.java) の復元でもこの検査を共有する。スタック情報の型名と属性が標準の形式に一致するとき、Java 11 以降はクラスローダー名とモジュール情報も復元する。`tools/low-load bash tests/compare-runtime.sh --memory-composite` の 3 件を OpenJDK 8・11・17・21・25 と比較し、全 15 ケースの出力が一致した。

[スレッド情報](../tests/fixtures/ThreadCompositeProbe.java) の `ThreadInfo.from` は Java 5、6、9 以降の属性構成を判別する。Java 5 形式のロック名はクラス名と 16 進数のハッシュ値に分ける。Java 8 設定でロック属性が一部だけなら旧形式を使い、11 以降は不完全な属性構成を拒否する。`toString()` は最大 8 フレームと、待機先、所有するモニターと同期オブジェクトを表示する。

**プラットフォーム管理オブジェクト**　[ローカル一覧](../tests/fixtures/PlatformManagementProbe.java) は実装済みのインターフェースを列挙し、管理オブジェクト本体を単体取得と共有する。Java 8 は変更不可、11 以降は独立した集合とリストを返す。[プラットフォームサーバーの属性](../tests/fixtures/JmxPlatformAttributesProbe.java) はクラスロード、コンパイル、ランタイム、OS、スレッドの基本型、文字列、ObjectName、入力引数とスレッド ID の配列を扱う。[メモリ使用量](../tests/fixtures/JmxMemoryUsageProbe.java) はヒープと非ヒープで型定義を共有し、読み取りごとに計測する。[システムプロパティ](../tests/fixtures/JmxSystemPropertiesProbe.java) は取得ごとに独立した表に変換する。[GC とメモリプール](../tests/fixtures/JmxPoolsProbe.java) はランタイムで稼働する管理オブジェクトを登録する。

**✅ ローカル管理の比較**　OpenJDK 8・11・17・21・25 で、スレッド情報の取得と復元、管理オブジェクトの列挙、ログ管理、プラットフォーム属性、メモリプールと GC、システムプロパティ、メモリ使用量、MBean サーバーの作成と解放を比較した。[クラスロードのプロキシ](../tests/fixtures/PlatformProxyProbe.java) と [メモリ管理のプロキシ](../tests/fixtures/JmxMemoryProxyProbe.java) を含めて各版 11 件の出力が一致した。ヒープの大きさや GC の回数は実行環境によって変わるので、型と各環境内の API 間の整合性を検査した。

**プラットフォーム MXBean プロキシ**　`newPlatformMXBeanProxy` はインターフェースのクラスローダーと接続先の型を検査し、通知対応の有無に応じて既存の JMX プロキシを生成する。メモリ使用量は受信した `CompositeData` から復元する。メモリと GC の通知情報とリスナーの登録・解除に対応した。しきい値超過や GC 完了に伴うイベントの自動発行、その他の複合型の変換、別プロセスとの通信はこの比較に含まない。

**✅ 接続先を指定した管理操作**　[単体と一覧取得](../tests/fixtures/PlatformConnectionProbe.java) は指定した `MBeanServerConnection` に問い合わせ、メモリマネージャーは GC の登録も検索して重複を除く。Java 8 での一覧取得は単一の管理対象も検索し、読み取り専用のリストを返す。11 以降は単一の対象を既知の名前で参照する。[ジェネリック型の復元](../tests/fixtures/PlatformMappingProbe.java) はメソッドの戻り値から文字列のリスト・マップ、列挙型、管理情報の配列などに変換する。

**✅ 接続先の検索と例外**　[接続を記録するプロキシ](../tests/fixtures/PlatformQueriesProbe.java) で検索パターンと重複排除を検査する。接続先が投げた `IOException` は呼び出し元にそのまま届く。[サーバーの宣言](../tests/fixtures/JmxServerSignaturesProbe.java) は `MBeanServerConnection` と `MBeanServer` でメソッドごとに検査例外を区別し、リフレクションとプロキシで共有する。接続先の指定、検索と例外宣言の 3 件を OpenJDK 8・11・17・21・25 と比較した。

**✅ 管理 API のジェネリック型**　管理ファクトリーなど 10 件、[JMX の検索・プロキシ・標準 MBean](../tests/fixtures/JmxGenericSignaturesProbe.java) 21 件、[Open MBean](../tests/fixtures/JmxOpenSignaturesProbe.java) 65 件の型情報を追加した。各版の OpenJDK のクラスファイルから読み出した `Signature` 属性と 96 件すべてが一致した。クラス、メソッド、コンストラクター、フィールドを対象とする。

**✅ プラットフォーム MXBean の型情報**　[属性](../tests/fixtures/JmxPlatformDescriptorProbe.java) と [操作・引数](../tests/fixtures/JmxOperationDescriptorProbe.java) の記述子で、Java の型を `originalType`、JMX で受け渡す型を `openType` として公開する。メモリ使用量、システムプロパティ、スレッド情報には値変換と共通の型定義を使う。`interfaceClassName` は実装しているインターフェースを返す。スレッドと OS の管理では環境固有の拡張が異なるため、比較では管理対象の種類を確認する。

[メモリプールのしきい値](../tests/fixtures/JmxPoolThresholdProbe.java) は機能の対応状況と属性の読み書き可否を区別する。しきい値を扱えないプールでも属性は読み書き可能と表示し、アクセス時に `UnsupportedOperationException` を原因とする `RuntimeMBeanException` を返す。型が違う値の設定は `InvalidAttributeValueException` で拒否する。ジェネリック型の取得 2 件、属性と操作の記述子 2 件、しきい値 1 件を OpenJDK 8・11・17・21・25 と比較した。

**✅ JMX の操作とスレッド情報**　[操作一覧と呼び出し](../tests/fixtures/JmxPlatformOperationsProbe.java) で同じ定義を使う。CPU 時間、デッドロック検出、ピーク値のリセット、[ログレベルの取得と変更](../tests/fixtures/JmxLoggingProxyProbe.java) を扱う。[スレッド情報の取得](../tests/fixtures/JmxThreadSnapshotProbe.java) はフレーム、ロック、モニターを含む `CompositeData` を返し、複数取得では存在しないスレッドの位置に null を残す。Java 8 は公開 `ThreadMXBean` にない深さ指定の操作も JMX で公開する。上記 5 件を OpenJDK 8・11・17・21・25 の同一プロセス内のサーバーと比較した。HotSpot 固有のスレッド別割り当て量と別プロセスへの通信は比較対象外。

**✅ 管理権限**　[ManagementPermission の比較](../tests/fixtures/ManagementPermissionProbe.java) では `monitor` と `control`、権限の包含関係、アクションの検査順、例外メッセージが OpenJDK 8・11・17・21・25 と一致した。共通処理を使う `LinkPermission` は Java 25 で再確認した。権限オブジェクトは `BasicPermission` を継承する。SecurityManager は引き続き全版で null を返す。

**バッファープールの計測方針を確認中**　直接バッファーの領域は WasmGC の配列で保持する。スライスを重複計上せず回収済みの配列を除くには、割り当て元の配列の生存を追跡する必要がある。管理 API を使用しないアプリを含め、どの範囲で追跡コストを許容するかを確認する。

**リモート JMX の接続先**　[`JMXServiceURL`](../tests/fixtures/JmxServiceURLProbe.java) は RMI の有効化に依存せず、接続先の解析、組み立て、比較をローカルで行う。文字列のコンストラクターは印字可能な ASCII に限定し、個別引数から組み立てる場合はパスの UTF-16 を保持する。プロトコルは小文字にし、ホストの大文字・小文字は表示時に保持する。IPv6 は括弧を外して保持し、表示時に角括弧を付ける。数値のスコープ ID を扱う。OpenJDK 8・11・17・21・25 と 3 種類のコンストラクター、各要素、文字列表現、等価性、ハッシュ値、例外メッセージと原因の型を照合した。インターフェース名の解決、オブジェクト直列化、組み込みコネクターによる接続は残課題とする。

**リモート JMX の認証と通知**　[`JMXPrincipal` と通知の比較試験](../tests/fixtures/JmxRemoteProbe.java) では、アプリが実装する `JMXAddressable` と `JMXAuthenticator`、接続通知、リスナー ID 付き通知、通知の一括取得結果、プロバイダーとサーバーの例外を扱う。`NotificationResult` は入出力時に空でない配列を浅くコピーする。OpenJDK 8・11・17・21・25 と出力が一致した。認証処理と通知をリモート接続経由で呼び出す処理は残課題とする。

**アプリ独自の JMX コネクター**　[`JMXConnectorProvider` と `JMXConnector`](../tests/fixtures/JmxConnectorProbe.java) のインターフェース呼び出し、`JMXConnectorServerMBean` と `MBeanServerForwarder` の型情報に対応する。`getMBeanServerConnection(Subject)` は Java 22 まで抽象メソッドとし、Java 23 以降は [既定実装](../tests/fixtures/JmxDelegationProbe.java) で null のときだけ引数なしのメソッドを呼び、非 null の場合は `UnsupportedOperationException` を送出する。

**JMX クライアントの探索**　[`JMXConnectorFactory`](../tests/fixtures/JmxConnectorFactoryProbe.java) は環境マップ、システムプロパティの順でパッケージ指定を読み、指定パッケージの `ClientProvider` を順に検索する。該当クラスがなければ `ServiceLoader` の登録順で試す。環境マップのコピー、接続時の元のマップの受け渡し、プロバイダー生成失敗時の原因、サービスが null を返した場合の Java 8 と後続版の差を OpenJDK 8・11・17・21・25 と照合した。型検査後のコンストラクター検索を `JMXConnectorProvider` 実装に限定し、無関係な SDK クラスと Servlet 依存の取り込みを防ぐ。指定したローダーとプロバイダーの定義ローダーが異なるときは、指定ローダーを親とする子ローダーを環境マップのコピーに設定する。

**JMX サーバーの探索と接続管理**　[`JMXConnectorServerFactory`](../tests/fixtures/JmxConnectorServerProbe.java) はクライアントと探索順を共有し、`ServerProvider` または `JMXConnectorServerProvider` のサービス登録からサーバーを生成する。`JMXConnectorServer` は重複を含めて接続 ID を登録順に保持し、開通・切断・障害の通知をサーバー間で共通の連番で送る。登録コールバックで初めて MBeanServer を受け取った場合は ObjectName を通知元にし、登録解除時に稼働中のサーバーを停止する。`SubjectDelegationPermission` は BasicPermission の名前照合を使い、非 null の actions を拒否する。接続 ID のスナップショット、通知元と連番、登録コールバックの直接呼び出し、2 段の MBeanServerForwarder、クライアントへの変換、例外メッセージを OpenJDK 8・11・17・21・25 と照合した。MBeanServer への登録・起動・属性取得・登録解除にも対応する。組み込み RMI 接続は残課題とする。

**標準 MBean の登録**　[比較試験](../tests/fixtures/JmxStandardProbe.java) では公開された `FooMBean` を実装する `Foo` とその派生クラスを扱う。ビルド時に管理インターフェースから属性と操作を抽出し、シグネチャに対応するメソッドを呼び出す。`DynamicMBean` の実装を優先し、通知・登録コールバックは元のオブジェクトに渡す。継承、オーバーロード、一括操作、例外の原因、通知元、タイマーとコネクターサーバーの登録を OpenJDK 8・11・17・21・25 と照合した。公開コンストラクターは登録対象の具象クラスから抽出し、親クラスのものや非公開のものを除外する。引数の名前と型をビルド時に生成し、未使用のコンストラクター本体を取り込まないことも確認する。[リフレクションの比較試験](../tests/fixtures/JmxReflectionProbe.java) では、`Constructor` と `Method` からコンストラクター・操作・属性の情報を生成する。引数の型と位置名、操作の戻り値、属性の読み書き可否と boolean 判定、アクセサーの不整合による `IntrospectionException` を検証する。MXBean の型変換は残課題とする。

**JMX の記述子**　[`Descriptor` と `DescriptorRead` の比較試験](../tests/fixtures/JmxDescriptorProbe.java) では、`ImmutableDescriptor` の文字列・名前と値の配列・Map からの生成、大文字小文字を区別しない検索、配列値のコピー、読み取り専用の更新規則を扱う。`MBeanInfo` と各機能の情報に記述子を指定でき、省略時には空の記述子を共有する。標準 MBean の自動登録時には `interfaceClassName`、`mxbean`、`immutableInfo` を生成する。[値と結合の比較試験](../tests/fixtures/JmxDescriptorValueProbe.java) では、入れ子の配列を含む等価性・ハッシュ・文字列化、`union` の競合判定、既存の記述子を再利用する条件を検証する。アノテーションからの抽出は残課題とする。可変記述子の対応範囲は次表に示す。

**JMX 通知フィルター**　`tests/compare-runtime.sh --jmx-notifications` でサーバーのリスナー、通知、[フィルター](../tests/fixtures/JmxNotificationFilterProbe.java) を OpenJDK 21・25 と比較した。NotificationFilterSupport は型名を前方一致で判定し、getEnabledTypes が返す Vector の変更を反映する。MBeanServerNotificationFilter は型名の完全一致と ObjectName の選択・除外を組み合わせ、対象名の一覧は複製して返す。RelationService の内部フィルターは参照先の索引を共有し、登録解除された名前が索引にある場合に限り通知を渡す。

**JMX サブパッケージの実装状況**　以下はソースと比較試験を追加した項目。ビルドと比較試験を再開し、確認できた範囲を各行に記載する。API 集計は検証後に更新する。

| パッケージと比較試験 | 追加した処理 | 主な残課題 |
|---|---|---|
| [modelmbean](../tests/fixtures/JmxModelProbe.java) | ModelMBean、ModelMBeanInfo、通知用インターフェース、PersistentMBean、関連例外、DescriptorSupport の更新・検証・複製・等価判定・XML 入出力、DescriptorAccess、属性・操作・コンストラクター・通知の情報クラス（既定値、記述子検証、複製、文字列化、リフレクションからの生成）。空の署名、XML の特殊文字、null、括弧付き文字列、7 種類のラッパー、独自クラス、変換失敗時の例外を OpenJDK 21・25 と比較済み。ModelMBeanInfoSupport の名前・種別による検索、空配列、記述子の列挙順、同名操作の一括更新、途中失敗時の更新範囲、複製後の共有と独立、例外 12 ケースを OpenJDK 21・25 と比較済み。RequiredModelMBean の既定情報と複製、管理対象の指定、MBeanServer への登録・解除と更新制限、既定通知と独自通知の組み合わせ、load・store の例外（MBeanException の原因は ServiceNotFoundException）を OpenJDK 21・25 と比較済み。一般通知と属性変更通知の配送順、AttributeChangeNotificationFilter の属性選択と変更、複数登録・解除、不正な呼び出し 10 件も両 JDK と比較済み。[通知ログ](../tests/fixtures/JmxModelLogProbe.java) は記述子からの設定継承、個別の出力先と無効化、追記、書き込み失敗時の通知配送を OpenJDK 21・25 と比較済み | 動的なメソッド探索で生成される Wasm のサイズ削減 |
| [monitor](../tests/fixtures/JmxMonitorProbe.java) | 監視対象一覧、Counter・Gauge・String の設定と閾値検証、標準 MBean 登録、周期実行と停止、対象ごとの派生ゲージ・時刻・差分計算、通知情報と発火、エラー通知の重複抑止、閾値の自動更新、複合属性パス（配列長・CompositeData・JavaBeans）。通知・複合属性・エラーからの復帰・次の閾値が Long.MAX_VALUE に一致するケースを OpenJDK 25 と比較済み | 次の閾値が long の範囲を超える場合の扱い |
| [openmbean](../tests/fixtures/JmxOpenProbe.java) | OpenType の許可クラス一覧（読み取り専用リストと独立した旧配列）、SimpleType の14定数と値検証、CompositeData、CompositeDataView、CompositeType と関連例外、CompositeDataSupport の配列／Map 入力・型検証・検索・読み取り専用ビュー・等価比較・ハッシュ・文字列表現、TabularType の索引検証・行型の互換性、TabularData と TabularDataSupport の複合キー・検索・一括登録時の事前検証・Map 操作・複製・等価比較、ArrayType の生成・多次元型の正規化・プリミティブ配列・複合型と表形式の配列検証、Open MBean 情報の5インターフェース、OpenMBeanConstructorInfoSupport と OpenMBeanOperationInfoSupport の引数・戻り値・記述子・比較、OpenMBeanInfoSupport の防御的コピーと順序・重複を無視した比較、OpenMBeanAttributeInfoSupport と OpenMBeanParameterInfoSupport の既定値・許容集合・上下限・記述子の検証と比較、記述子の文字列・多次元文字列配列の変換と例外の連鎖、[Date(String) と Date.parse](../tests/fixtures/LegacyDateParseProbe.java) を使った日付変換、[基本型・配列・複合データ・表・情報クラス5種類と関連例外4種類の標準直列化](../tests/fixtures/JmxOpenWireProbe.java)、旧形式の属性・引数・操作情報からの記述子の復元 | — |
| [relation](../tests/fixtures/JmxRelationProbe.java) | Role、RoleInfo、RoleUnresolved、RoleStatus、RoleList、RoleUnresolvedList、RoleResult、RelationType、RelationTypeSupport のロール検証・複製・検索と関連例外、RelationService の標準 MBean 登録・関係型の登録と変更制限・検索・削除、ロールの読み書き権限・参照数・参照先の登録と型の検証（MBeanServer.isInstanceOf）、RelationNotification の生成・検証とリストの複製、RelationSupport の生成・標準 MBean 登録・参照先集計・ロール単一／一括取得、基本関係の作成・検索・削除、関係型削除時の連動削除、作成・削除通知と sendRoleUpdateNotification、参照先ごとの索引と updateRoleMap、関係型とロールで絞り込む参照・関連検索、setRole・setRoles による検証・更新通知・索引反映と部分成功、MBeanServerNotification の購読による登録解除検知、即時処理と purgeRelations による保留分の処理、最小参照数に応じたロール更新・関係削除、外部の関係 MBean の登録・双方向検索・ロール操作の委譲・通知・登録解除。外部 MBean の登録失敗と 8 操作の例外変換を OpenJDK 21・25 と比較済み。通知の直列化は下記の相互読み取りテストで確認済み | — |
| [remote.rmi](../tests/fixtures/JmxRmiContractProbe.java) | 直接接続と切断、MBean 操作、スタブ転送、通知バッファー | プロセス間通信、認証と認可、URL 探索、クライアントの自動通知取得、JConsole との相互運用 |

**RequiredModelMBean の操作と属性**　`tests/compare-runtime.sh --jmx-model` に次の比較を追加した。OpenJDK 21・25 の出力と照合済み。

- [操作呼び出し](../tests/fixtures/JmxModelOperationProbe.java) では管理対象、記述子の `targetObject`、MBean 自身を呼び分ける。クラス名付きの操作、プリミティブ型と参照型の引数、対象やメソッドがない場合、呼び出し先が投げる例外を比較した。`currencyTimeLimit` の継承、負値での無効化、0 での無期限保持、正値での失効と再利用を、呼び出し回数に応じて変わる戻り値と記述子の更新で確認した。
- [属性](../tests/fixtures/JmxModelAttributeProbe.java) では記述子の値と既定値、getter・setter、キャッシュ、変更通知、部分的に失敗する一括読み書き、型の不一致、サーバー登録前後のクラス解決を比較した。

Java 25 向けの操作呼び出しの比較用 Wasm は 39,436,894 バイトだった。操作名や対象クラスを実行時に指定できるため、公開 static メソッドと、生成されるオブジェクトから呼び出せる公開メソッドが候補になる。通常の `Method.invoke` がある場合は探索範囲を制限しない。サイズ削減時にも記述子の変更、管理対象の差し替え、継承メソッドの呼び出しを維持する。

小規模な単一アーカイブではクラス名と定数プールを調べ、標準 MBean の候補がなければ呼び出し処理を省く。分割ビルド、128 クラスを超えるアーカイブ、反射による生成の可能性がある場合は処理を残す。Java 25 向けの [DynamicMBean のみのテスト](../tests/fixtures/JmxDynamicServerProbe.java) では、対応前 421,448 バイト、常に処理を含めた場合 459,193 バイト、候補判定と Attribute の文字列化を含む対応後 421,860 バイトだった。

**JMX タイマー**　[`Timer`・`TimerMBean`・`TimerNotification`](../src/wasm/bytecode/language/management/jmx/timer.rs) は `java.util.Timer` のスケジューラーと JMX の通知配信を共有する。登録した通知は停止後も保持し、再開時は `sendPastNotifications` に従って期限を過ぎた分を配信または消化する。固定間隔では前回配信の終了から待ち、固定レートでは当初の予定時刻を基準にする。OpenJDK 8・11・17・21・25 との [比較テスト](../tests/fixtures/JmxTimerProbe.java) は登録の全オーバーロード、日付のコピー、ID と型での削除、通知情報、指定回数の配送、期限切れの扱い、再開とリスナー内からの削除を扱う。`MBeanServer` 経由での登録、属性設定、起動、登録解除による停止にも対応する。

**JMX のクラス検索**　OpenJDK 8・11・17・21・25 との [比較テスト](../tests/fixtures/JmxLoadingProbe.java) では、各 `MBeanServer` のクラスローダーリポジトリと、登録済みサーバーを横断する `DefaultLoaderRepository` を区別する。ローカルサーバーはブートストラップ、システム、登録済みのクラスローダーを順に検索する。`PrivateClassLoader` は名前で取得できるが、リポジトリの検索には含めない。クラスの検索では静的初期化を実行しない。対象はランタイムとアーカイブ内で解決できるクラスで、登録時のローダー検索は元のオブジェクトを使う。

**比較済みの範囲**　OpenJDK 8・11・17・21・25 と [RMI の識別子と Lease](../tests/fixtures/RmiIdentityProbe.java)、[MBeanServerFactory とプラットフォームの Memory 属性](../tests/fixtures/JmxFactoryProbe.java) を照合した。OpenTelemetry Java 1.68.0 と [グローバル初期化、同名キーの分離、スコープの復元と別スレッドへの伝播](../tests/compare-otel.sh) を同じ5バージョンで比較した。これらは外部通信を開始しない。

**RMI の例外とローカル呼び出し**　[例外の比較](../tests/fixtures/RmiExceptionProbe.java) では、例外22型の継承関係、`detail` の変更と原因の取得、入れ子のメッセージ、`initCause` の可否を確認した。[インターフェースの比較](../tests/fixtures/RmiContractProbe.java) ではアプリ実装の Registry、RegistryHandler、DGC、Unreferenced、ソケットファクトリーを呼び出し、Operation の文字列を確認した。いずれも OpenJDK 8・11・17・21・25 で標準出力が一致した。

**✅ RMI の呼び出し元ホスト**　[ホスト情報の比較](../tests/compare-rmi-client-host.sh)で Java 8・25 設定を OpenJDK 25 と照合した。ローカル呼び出しで引数を復元してから応答を書き終えるまで、処理中のスレッドで `RemoteServer.getClientHost()` が `127.0.0.1` を返す。子スレッドには引き継がず、コールバックの正常終了時と例外時に呼び出し前の状態に戻す。外部 JRMP 接続の受け入れは未対応。

**✅ Skeleton のスタック境界**　[旧式の呼び出し](../tests/fixtures/RmiSkeletonProbe.java)で、実装が投げた例外と `getResultStream(false)` へ直接書いた例外の両方について、サーバーの `dispatch` とクライアントの `main` が各 1 回現れることを Java 8・25 設定で OpenJDK 25 と照合した。

**✅ RMI の RemoteCall と Skeleton**　[新旧両形式のスタブの比較](../tests/compare-rmi-skeleton.sh)で Java 8・11・17・21・25 設定を OpenJDK 25 と照合した。アーカイブ内の `_Skel` に操作番号とインターフェイスハッシュを渡し、long 値と配列、例外応答、ハッシュ不一致、公開解除、Skeleton 不在を確認した。Method 指定の呼び出しでも Skeleton があれば操作番号 -1 とメソッドハッシュを渡す。8 種類のプリミティブと文字列を混ぜた引数、void・long・double・配列の戻り値、未知のハッシュに対する Skeleton 側の例外を確認した。

**✅ アーカイブ内の RMI 生成済みスタブ**　[生成済みスタブの比較](../tests/compare-rmi-static-stub.sh)で Java 8・25 設定と `java.rmi.server.ignoreStubClasses` の真偽を組み合わせ、OpenJDK 25 と照合した。親クラスの `_Stub` の再利用、旧式の exportObject による生成済みスタブの強制、動的プロキシへの切り替え、公開解除、不正なスタブとコンストラクター例外を確認した。

**✅ RMI のメソッド識別子による呼び出し**　[RemoteRef.invoke の比較](../tests/compare-rmi-dispatch.sh)で Java 8・25 設定を OpenJDK 25 と照合した。公開時にインターフェイスのメソッド名と JVM 記述子からハッシュ表を作り、解除時に破棄する。オーバーロード、継承、同じ型の別メソッドへの呼び分け、未公開メソッドと未知の識別子の拒否、解除後の呼び出しを確認した。

**✅ RMI の公開前検証**　[UnicastRemoteObject の比較](../tests/compare-rmi-unicast.sh)で Java 8・25 設定を OpenJDK 25 と照合した。通常・継承・default・static メソッドに例外宣言がない場合と RemoteException のサブクラスしか許可しない場合について、ExportException の原因とメッセージ、失敗後の未公開状態を確認した。IOException、Exception、Throwable を許可する宣言は公開できる。

**✅ RMI の引数と戻り値**　Java 8・11・25 設定の値渡しと Java 11・25 設定の受信フィルターを OpenJDK 25 と照合した。[値渡しの比較](../tests/compare-rmi-value.sh)では、引数間の共有参照、循環参照、戻り値の独立性、公開済みオブジェクトのスタブへの置換、例外の原因を検証する。[受信フィルターの比較](../tests/compare-rmi-call-filter.sh)では、公開時に指定したフィルターが引数の配列を拒否し、戻り値には適用されないことを確認する。直接渡したスタブと配列に含まれるスタブの両方について、フィルターで拒否した際の原因が InvalidClassException となることを確認した。

**✅ RMI の入れ子のリモート参照**　[コールバックの比較](../tests/fixtures/RmiValueProbe.java)で、循環するオブジェクトのフィールドと配列に含まれる公開済みの実装・スタブ、戻り値のスタブ、再入呼び出し、公開解除後の無効化、未公開オブジェクトの値渡しを確認した。呼び出しごとの参照表を使うため、フィルターで観測する内部クラスやバイト数には JRMP との差がある。

**✅ RMI のサーバー側スタック抑制**　[例外転送の比較](../tests/compare-rmi-value.sh)で Java 8・25 設定の `sun.rmi.server.suppressStackTraces` 有効・無効を OpenJDK 25 と照合した。初回公開時の設定を使い、原因の連鎖をたどってスタックを消去する。抑制例外のスタックは維持し、クライアント側のフレームは最上位に一度だけ追加する。[スタブ選択](../tests/compare-rmi-static-stub.sh)では、公開後に `java.rmi.server.ignoreStubClasses` を変更しても別のオーバーロードが初回の設定を使うことを Java 25 設定で確認した。

**✅ RMI のサーバー例外の受け渡し**　[例外と値渡しの比較](../tests/fixtures/RmiValueProbe.java)と[スタブの解除](../tests/compare-rmi-revocation.sh)を Java 8・25 設定で OpenJDK 25 と照合した。例外と原因、共有フィールドを直列化し、クライアントのスタックを最上位の例外だけに追加する。サービス実装と動的プロキシのフレームの順序、直列化に失敗した場合と `readResolve` が例外以外を返した場合の `UnmarshalException` を確認した。

**✅ RMI のスタブの無効化**　[解除と再公開の比較](../tests/compare-rmi-revocation.sh)で、Java 8・11・17・21・25 の各設定について OpenJDK 25 と照合した。継承した複数のリモートインターフェイス、例外の伝播、呼び出し中の解除、再公開後の旧スタブへの `NoSuchObjectException` を確認した。公開ごとに独立した `RemoteRef` を生成する。

**✅ 外部 RMI レジストリの一覧取得**　[外部レジストリ比較](../tests/compare-rmi-external-list.sh)では別プロセスの OpenJDK 25 がループバックで待ち受け、Java 8・25 設定の `Registry.list()`、`Naming.list()`、名前を省略した `Naming.lookup()` からの一覧取得を検証した。空の一覧、NUL・補助文字・日本語を含む登録名、7 万文字の登録名に対応。JRMP の SingleOpProtocol を使用し、応答の上限は 16 MiB・10 万件。

**✅ JRMP による外部サービスの基本呼び出し**　[別プロセスの OpenJDK 25 との比較](../tests/compare-rmi-external-call.sh)で Java 8・25 設定を検証した。クライアント JAR に実装を含めず、`Registry.lookup` と `Naming.lookup` で単一のリモートインターフェースを持つ動的プロキシを取得した。プリミティブ値、文字列、null、void、呼び出し回数、再取得時の等価性とハッシュの一致を確認した。

**✅ 外部 RMI プロキシの複数インターフェース**　[OpenJDK 25 上のサービスとの比較](../tests/compare-rmi-external-call.sh)で Java 8・25 設定を確認した。2 つのインターフェースを異なる順で宣言するサービスに対し、宣言順、両方の固有メソッドと共通メソッド、再検索時のクラス再利用と参照の等価性を検証した。Wasmtime で必要な組み合わせを実行時に生成し、別の Wasm からもハンドラー内部の `RemoteRef` を識別できるようにした。外部プロキシのインターフェース数は最大 256。

**✅ JRMP の値渡しと外部サービス例外**　[外部呼び出し比較](../tests/compare-rmi-external-call.sh)で Java 8・25 設定を OpenJDK 25 と照合した。配列とアプリ独自の直列化クラスを往復させ、引数間の共有、循環参照、変更の分離を確認した。独自の検査例外のフィールド・原因・スタック、`ServerException` と `ServerError` の原因、直列化できない引数の `MarshalException` とサーバー呼び出し回数も確認した。受信には通常の `ObjectInputStream` を使い、ローカル呼び出し専用の参照表は使用しない。

**✅ 独自の RemoteRef を持つスタブの直列化**　[相互読み込みの比較](../tests/compare-rmi-reference.sh)で Java 8・25 設定と OpenJDK 25 の出力バイト列が一致した。`getRefClass` が空文字列を返す場合に、スタブ内の参照と同じストリームに直接書いた参照が、双方向の読み込みで同一オブジェクトに復元されることを確認した。

**✅ 外部 RMI サービス参照の転送**　[外部サービスの比較](../tests/compare-rmi-external-call.sh)で Java 8・25 設定を OpenJDK 25 と照合した。別サービスのプロキシを引数・フィールド・配列で共有し、サーバーからの折り返し呼び出しと、戻り値に含まれるプロキシからの再呼び出しを確認した。javawc 内で公開した実装への外部からの着信は未対応。

**✅ 標準 TCP 接続の JRMP クライアント側分散 GC**　[リース更新と解放の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定を OpenJDK 25 と照合した。重複取得した参照はリースを共有し、`dirty` で取得・更新する。800 ミリ秒のリースで 3.6 秒後も両方の参照を使用できた。60 秒のリースでは最後の参照を GC した後、20 秒以内にサーバーが `Unreferenced` 通知を受けた。

**✅ JRMP レジストリのループバック待ち受け**　[OpenJDK クライアントからの比較](../tests/compare-rmi-registry-host.sh)で Java 8・25 設定を照合した。固定ポートの再利用と重複公開の拒否、OS が割り当てたポートへの接続、登録名一覧、レジストリ参照の検索、削除済みの名前の `NotBoundException` を確認した。アプリケーションサービスへの着信は未対応。

**✅ JRMP レジストリの外部からの登録変更**　[OpenJDK クライアントとの比較](../tests/compare-rmi-registry-host.sh)で Java 8・25 設定を照合した。レジストリ参照の `bind`・`rebind`・`unbind`、重複と削除済みの例外、標準 TLS ファクトリー付き参照の往復、javawc 内の登録表への反映を確認した。

**✅ JRMP レジストリの受領確認**　[分散 GC の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定の TCP と相互認証付き TLS 1.2・1.3 を OpenJDK 25 と照合した。同じサービスを 2 回取得し、リースを共有する場合も各 `lookup` の応答 UID を元のレジストリへ返す。リース解放と登録解除後に、サービス本体と戻り値の子オブジェクトの両方がサーバー側で回収されることを弱参照で確認した。

**✅ JRMP 応答に含まれる参照の登録と受領確認**　[分散 GC の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定と TCP・相互認証付き TLS 1.2・1.3 を OpenJDK 25 と照合した。サービス応答の復元が完了した時点で配列内の参照を登録し、送信元へ応答 UID 付きの `DGCAck` を送る。重複参照の同一性、更新後の呼び出し、参照を一度も呼び出さずに解放した場合の `Unreferenced` 通知とサーバー側の弱参照のクリアを確認した。

**✅ 独自ソケットファクトリー経由の JRMP リース**　[分散 GC の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定を OpenJDK 25 と照合した。通知されたホストと実際の待受先を変え、`lookup` 中の接続、JRMP StreamProtocol による更新と解放、戻り値の参照の回収を確認した。接続ごとに VMID を分ける。

**✅ 独自ファクトリーのリース再取得**　[再接続の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定を OpenJDK 25 と照合した。初回接続を切断し、更新失敗後に同じスタブを呼び出すとファクトリー経由でリースを再取得する。4 秒のリースで再呼び出しから 5.5 秒後にも本体と子オブジェクトが利用できた。呼び出しがない間の再接続は未対応。

**✅ TLS 経由の JRMP クライアント側分散 GC**　[リース更新と解放の比較](../tests/compare-rmi-lease.sh)で Java 8・25 設定の TCP と相互認証必須の TLS 1.2・1.3 を OpenJDK 25 と照合した。標準の `SslRMIClientSocketFactory` が作成したソケットで初回の要求を送り、登録時の OpenSSL コンテキストと検証設定を引き継いで更新・解放する。サーバー側の分散 GC は未対応。

**✅ 外部レジストリでのレジストリ参照の操作**　[JRMP の比較](../tests/compare-rmi-external-list.sh)で Java 8・25 設定を OpenJDK 25 と照合した。`Registry` と `Naming` を通じて別のレジストリの参照を登録・検索・再登録・解除し、取得した参照から一覧を読み取った。未登録と重複登録の例外型・メッセージも確認した。

**✅ 外部レジストリへのサービス参照の登録**　[サービス登録の比較](../tests/compare-rmi-external-call.sh)で Java 8・25 設定を OpenJDK 25 と照合した。`Registry` と `Naming` の両方で、外部サービスの動的プロキシを別名で登録・再登録し、検索後に呼び出した。戻り値から取り出した参照、重複登録時の例外、複数インターフェースの宣言順も検証した。ローカル公開した実装の外部登録は未対応。

**✅ 外部 RMI サービスの生成済みスタブ**　[静的スタブの比較](../tests/compare-rmi-external-stub.sh)で Java 8・25 設定を OpenJDK 25 と照合した。サービス実装を含まないクライアント JAR で `_Stub` を復元し、`RemoteRef.invoke` による呼び出し、別名での登録と再登録、等価性とハッシュを確認した。スタブが存在しない場合と `serialVersionUID` 不一致時の `UnmarshalException` も確認した。受信対象は `RemoteStub` を直接継承し、永続化フィールドがない形式。

**✅ 同一ランタイム内の RMI 登録と検索**　[レジストリ](../tests/compare-rmi-registry.sh) と [UnicastRemoteObject](../tests/compare-rmi-unicast.sh) を Java 8・11・17・21・25 向けに変換し、OpenJDK 25 と比較した。通常解除は呼び出しのないオブジェクトで検証し、呼び出し直後には強制解除を使う。`Naming` と `LocateRegistry` はポートごとに登録を共有する。レジストリ実装への直接登録では元のオブジェクトを保持し、クライアント経由では公開済みの実装をスタブに置き換える。アーカイブ外のスタブクラスのロードは未対応。

**✅ UDP とネットワーク API の比較**　Java 25 で [DatagramSocket のループバック通信](../tests/compare-datagram-socket.sh)、[IDN と ResponseCache](../tests/compare-net-cache-idn.sh)、[URLPermission](../tests/compare-url-permission.sh) を照合した。URLConnection からの ResponseCache の自動使用は未対応。

**✅ ファイルのユーザー拡張属性**　[Linux の比較](../tests/compare-copy-user-attributes.sh)で `COPY_ATTRIBUTES` とマウントをまたぐ移動を検証した。WASI のファイル記述子から取得できる `user.*` が対象。

**✅ java.text の追加比較**　[ChoiceFormat の配列操作](../tests/compare-choice-arrays.sh)は Java 8・11・17・21・25 の全設定で照合した。Java 25 で [ListFormat](../tests/compare-list-format.sh) の組み込み書式と独自パターン、[MessageFormat](../tests/compare-message-lists.sh) のリスト書式 1,157 ロケール、[AttributedString](../tests/compare-attributed-string.sh) の属性とコピー、[TextAttribute と Bidi](../tests/compare-bidi-attributes.sh)、[CollationElementIterator](../tests/compare-collation-elements.sh) の移動と位置を確認した。

**✅ ソケット実装の継承**　[SocketImpl と DatagramSocketImpl](../tests/compare-socket-impl.sh) の protected フィールド、既定メソッド、サブクラス呼び出しを Java 25 で照合した。アプリ提供のファクトリーを標準のソケット生成に反映する処理は未対応。

**✅ 双方向テキストの基本処理**　[Java 8・11・17・21・25 向けの比較](../tests/compare-bidi.sh)で、混在する左右の文字方向、UTF-16 のラン境界、行の切り出し、並べ替えを OpenJDK 25 と照合した。

**RMI の参照とスタブ**　[RemoteObject と RemoteStub](../tests/fixtures/RmiReferenceProbe.java) は、アプリが渡した RemoteRef に同一性の比較・ハッシュ計算・文字列化を委譲する。明示的なスタブには `toStub` で自身を返し、未公開オブジェクトには `NoSuchObjectException` を送出する。[Java SE 25 宣言集計](JAVA_SE_25.md#javarmi) で `java.rmi` は 52/55 型、171/193 メソッド・コンストラクター、14/14 フィールドに一致した。仮想クラスファイルの52型で、公開・保護メソッドの `throws` 宣言52件を `javap` で照合した。RMI 7本と JMX 4本を OpenJDK 8・11・17・21・25 と比較し、全55件で標準出力が一致した。外部 JVM への公開と JRMP 通信は残る。

**RMI の動的スタブ**　[`RemoteObjectInvocationHandler`](../tests/fixtures/RmiInvocationProbe.java) を使うプロキシも `toStub` で自身を返す。`equals`・`hashCode`・`toString` はローカルで処理する。リモートメソッドでは名前と JVM 記述子を `writeUTF` 形式にして SHA-1 から識別子を計算し、プロキシ・メソッド・引数と共にアプリ提供の `RemoteRef.invoke` へ渡す。検査例外の判定には、複数のインターフェースの宣言を統合したプロキシ側の `throws` を使う。ハンドラー自身は通信を開始しない。動的スタブと明示的スタブの比較を `tests/compare-runtime.sh --rmi-invoke` にまとめた。OpenJDK 8・11・17・21・25 との比較は全10件で標準出力が一致した。

**RMI のログ**　[`LogStream`](../tests/fixtures/RmiLogStreamProbe.java) は同名のストリームを共有し、生成時に既定の出力先を取得する。行の途中で出力先を切り替えると、改行時の出力先に行全体を送る。レベル解析、バイト列の保持、範囲外になるまでの部分書き込み、出力失敗後の `checkError()` と次行への復帰を比較した。時刻は実行ごとに変わるため、接頭辞の有無とログ名・スレッド名以降の内容を検査した。

**RMI サーバーのローカル処理**　[`RemoteServer`](../tests/fixtures/RmiServerProbe.java) は両方の保護コンストラクターに対応する。呼び出し外では `getClientHost()` が `ServerNotActiveException` を送出する。初回のログ操作で [`java.rmi.server.logCalls`](../tests/fixtures/RmiServerLogPropertyProbe.java) を読み、`setLog` と `getLog` で出力を設定・取得する。CR・LF・CRLF ごとに JUL の `sun.rmi.server.call` へ記録する。日時書式はランタイム固有で、比較対象はレコードの内容・出力先・改行の扱いとした。`RMISecurityManager` の生成はシステムへの登録を伴わず、全バージョンで `System.getSecurityManager()` は `null` を返す。

**RMI のクラス解決**　[`RMIClassLoader`](../tests/fixtures/RmiClassLoaderProbe.java) はコードベースの URL を検証し、指定ローダー、スレッドのコンテキストローダーの順に初期化せずにクラスを検索する。SecurityManager がない環境の OpenJDK と同様、コードベースからのダウンロードは行わない。[プロバイダー](../tests/fixtures/RmiProviderProbe.java) は `java.rmi.server.RMIClassLoaderSpi` の指定を優先し、未指定ならサービス登録を確認する。[LoaderHandler](../tests/fixtures/RmiContractProbe.java) のアプリ実装は OpenJDK 8・11・17・21・25 と照合した。[ローダーの比較](../tests/compare-rmi-loader.sh) は、標準のクラス解決、サービス登録、`default` 指定、クラス名指定の4通りで同じ5バージョンと一致した。さらに Java 25 では、子 URLClassLoader に定義したプロキシのクラス注釈が検索 URL の順序とパーセント表記を保持することを確認した。実行時に作成したローダーへのプロキシ定義は追加の Wasm コンパイルを伴う。

**RMI プロキシの事前生成**　`loadProxyClass` に渡す `String[]` が同じ基本ブロックで完全に初期化されたリテラルで、ローダーがローカル変数または `null` のとき、最大32個のインターフェース名を既存のプロキシ生成候補に登録する。呼び出しは残し、実際のローダー、可視性、プロバイダーの選択を実行時に行う。動的な名前には既存の生成経路を使う。

[比較テスト](../tests/compare-rmi-loader.sh) の Java 25 向け JAR（子 URLClassLoader の比較を追加する前）で `Runnable` を指定した場合、Wasm は 37,240,389 → 37,254,753 バイト。開発用の同一 CLI と AOT キャッシュを使い、`builtin` の起動から終了までを交互に計測した。各1回の予備実行後の3回は、変更前 18.729・18.994・21.639 秒、変更後 1.707・1.710・1.475 秒で、すべて OpenJDK と出力が一致した。初回の Wasm コンパイル時間は含まない。実行中のプロキシ生成を避ける効果であり、生成済みプロキシへの個々の呼び出しの計測ではない。

**RMI のソケットファクトリー**　[既定の TCP 接続とアプリ指定のファクトリー](../tests/fixtures/RmiSocketFactoryProbe.java) を分け、作成時に通信せず、明示的なソケット作成時に既存の TCP 実装を呼ぶ。ファクトリーの二重設定時の例外、`RMIFailureHandler` の変更・解除と双方向通信を OpenJDK 8・11・17・21・25 と比較した。[アプリ実装の ServerRef](../tests/fixtures/RmiReferenceProbe.java) で `getClientHost` と `exportObject` の呼び出しも確認した。JRMP による公開は未対応。

**✅ RMI の SSL ソケット**　[`javax.rmi.ssl` の比較](../tests/compare-ssl-rmi.sh) で `SslRMIClientSocketFactory` と `SslRMIServerSocketFactory` を既存の RMI インターフェース経由で使用した。明示的に作成したローカル接続、暗号スイート、プロトコル、クライアント認証の設定、設定配列のコピー、不正な設定への例外は OpenJDK 8・11・17・21・25 と一致した。[クライアントファクトリーの直列化](../tests/fixtures/SslRmiWireProbe.java) は Java 8・25 で双方向に読み書きし、等価性と共有参照を確認した。[相互認証テスト](../tests/compare-ssl-rmi-handshake.sh) は同じ5バージョンの TLS 1.2・1.3 で OpenJDK と javawc のクライアント・サーバーを入れ替え、javawc 同士でも通信した。相手の証明書の主体名、暗号スイート、双方向のデータ転送、クライアント証明書がない場合の拒否を確認した。

**✅ 外部 RMI レジストリのソケットファクトリー**　[レジストリ比較](../tests/compare-rmi-external-list.sh)で Java 8・25 設定を OpenJDK 25 と照合した。個別の `RMIClientSocketFactory` と共通の `RMISocketFactory` の優先順位、接続時期、接続先の変更、5 操作、接続拒否と I/O 失敗の例外型・原因を確認した。[TLS レジストリ比較](../tests/compare-rmi-tls-registry.sh)では `SslRMIClientSocketFactory` 経由で TLS 1.2・1.3 のクライアント証明書認証を要求する OpenJDK レジストリに接続した。対象はランタイムの TCP・TLS ソケット。javawc 側の JRMP 待ち受けは未対応。

**✅ JRMP の TLS サービス参照**　[相互認証を使う外部呼び出し比較](../tests/compare-rmi-tls-registry.sh)で Java 8・25 設定と TLS 1.2・1.3 の組み合わせを OpenJDK 25 と照合した。平文のレジストリから取得した TLS レジストリとサービスにそれぞれ接続し、`UnicastRef2` に含まれる `SslRMIClientSocketFactory` を復元した。サービス参照を引数と戻り値で往復させ、別名で再登録した後の呼び出しも確認した。

**✅ 動的 RMI プロキシの独自クライアントソケットファクトリー**　[独自ファクトリーの比較](../tests/compare-rmi-service-factory.sh)で Java 8・25 設定を OpenJDK 25 と照合した。クライアント JAR 内の直列化可能な `RMIClientSocketFactory` を復元し、設定値とフィールド間の共有、`createSocket` による接続、`equals` による比較、引数・戻り値での往復、別名登録後の呼び出しを確認した。クラスがない場合は `UnmarshalException` になる。

**✅ 独自ファクトリー付きの静的スタブとレジストリ参照**　[外部サービスとレジストリの比較](../tests/compare-rmi-service-factory.sh)で Java 8・25 設定を OpenJDK 25 と照合した。生成済みスタブとレジストリ参照から独自のソケットファクトリーを復元し、静的スタブを再登録して呼び出した。別レジストリの一覧・登録・検索・再登録・解除に加え、取得したレジストリ参照とクライアントで作った参照を再登録して接続できることを確認した。

**✅ TLS レジストリ参照の外部登録**　[レジストリ間の比較](../tests/compare-rmi-tls-registry.sh)で Java 8・25 設定と TLS 1.2・1.3 を OpenJDK 25 と照合した。`LocateRegistry.getRegistry` で作成した参照と、検索で取得した参照の両方で標準の `SslRMIClientSocketFactory` を保持する。平文レジストリの同じ名前で TLS・平文・TLS の順に接続先を切り替え、TLS レジストリ内で再登録した参照からもサービスを呼び出した。

**RMI の直列化**　[`MarshalledObject`](../tests/fixtures/RmiMarshalledProbe.java) は構築時のデータを保持し、`get()` ごとに復元する。循環参照、共有参照、例外の原因、UID・ObjID・VMID・Lease を含むデータを OpenJDK と双方向で読み書きする。Java 11 以降の比較では、外側の入力ストリームを閉じた後も[復元時のフィルター](../tests/fixtures/RmiMarshalledFilterProbe.java) が適用されることを確認する。リモートからのクラス取得と公開済みオブジェクトのスタブへの置換は未対応。

**JMX の直列化**　[相互読み取りテスト](../tests/fixtures/JmxWireProbe.java) は `ObjectName` のプロパティ順・正規名・パターンと、`Notification` の通知元として共有した `Attribute`、ユーザーデータから通知への循環参照を確認した。RelationNotification は更新・削除、通知元の共有、ロール値の防御的コピー、不正な通知元の拒否を含む。標準の直列化形式で Java 8・11・17・21 向けは OpenJDK 21、25 向けは OpenJDK 25 と双方向に交換した。

`tools/low-load bash tests/compare-runtime.sh --jmx-open-wire` で OpenJDK 21・25 と双方向にストリームを交換した。OpenType、SimpleType、ArrayType、CompositeType、CompositeDataSupport、TabularType、TabularDataSupport を対象に、単純型の定数との参照同一性、プリミティブ多次元配列の型名、複合型のキー一覧、表の復元後の検索・削除・再登録を確認した。読み取り専用リストは共通の形式で保存し、復元時に元のリストに応じて `RandomAccess` を付ける。

[情報クラスの直列化](../src/wasm/bytecode/language/management/jmx/metadata.rs) は、MBeanInfo と MBeanFeatureInfo の通常フィールドに続く記述子を扱う。ImmutableDescriptor はフィールド名と値の配列、アプリ独自の Descriptor はオブジェクトとして交換する。OpenMBeanInfoSupport、属性・引数・操作・コンストラクターの各 Support クラスで、共有した引数の参照、既定値・上下限・許容値、通知型を確認した。OpenDataException、InvalidKeyException、InvalidOpenTypeException、KeyAlreadyExistsException は原因の共有、抑制例外の順序、メッセージを比較した。Java 8・11・17 向けの Wasm も OpenJDK 21 と双方向で比較した。Java 8 向けでも配列の型名を生成できるよう、次元数分の `[` を Wasm の配列命令で直接生成する。

`--jmx-open-wire` では[参照 JVM 用の生成プログラム](../tests/fixtures/JmxLegacyInfoWriter.java)で空の記述子と、MBeanFeatureInfo の記述子を格納する領域自体がない旧形式を作る。後者は現行 JDK の出力から専用の書き込みフラグと記述子のブロックを除いたデータを使う。属性・引数・操作情報の `readResolve` で型、既定値、許容値、上下限、戻り値の型を復元し、同じ引数や属性を参照していた箇所が復元後も同じオブジェクトを指すことを比較した。Java 8・11・17・21 向けは OpenJDK 21、25 向けは OpenJDK 25 を参照した。

[直列化比較](../tests/compare-runtime.sh) の `--rmi-wire` は14件、`--jmx-wire` は10件で OpenJDK 8・11・17・21・25 と一致した。フィルターの比較は Java 11 以上の4バージョンで実施した。

**JMX 通知テストの Wasm サイズ**　[通知テスト](../tests/fixtures/JmxNotificationProbe.java) の例外表示で使う `Class.getSimpleName()` から、隠しメンバークラス専用の `getDeclaringClass()` を条件付きで除外した。同じ Java 8 の JAR から生成した Wasm は Java 17 向けで 33,400,001 → 439,300 バイト、21 向けで 34,266,054 → 460,533 バイト、25 向けで 36,542,003 → 478,432 バイトになり、各 JVM と出力が一致した。[比較スクリプト](../tests/compare-runtime.sh) の `--jmx` でこの呼び出しの再混入を検出する。

**トレース伝播**　[非記録の Tracer](../tests/fixtures/otel/TelemetryTracerProbe.java) は親の明示指定、親なし、最初の `startSpan()` 時の暗黙の親に対応する。[W3C ヘッダーの比較](../tests/fixtures/otel/TelemetryTraceProbe.java) では、`traceparent` のバージョン・不正な ID・フラグ、`tracestate` の順序・重複・32件上限・作成済みの状態の保持を検証する。[伝播の設定](../tests/fixtures/otel/TelemetryPropagationProbe.java) では既定の no-op と `OpenTelemetry.propagating` を分けて検証する。SDK での記録・送信は引き続き対象に含める。

**Baggage と複数の伝播処理**　[Baggage の値とメタデータ](../tests/fixtures/otel/TelemetryBaggageProbe.java) は Span と別のキーで Context に保持する。[W3C Baggage](../tests/fixtures/otel/TelemetryBaggageWireProbe.java) は UTF-8 のパーセント符号化、重複キー、複数行、64件と8,192バイトの境界を扱う。[複合プロパゲーター](../tests/fixtures/otel/TelemetryCompositeProbe.java) は指定順に実行し、抽出した Context を次の処理に渡す。アプリ独自の処理を重複して登録した場合の実行順も検証した。

**計測無効時の API**　[Metrics](../tests/fixtures/otel/TelemetryMetricsProbe.java) は同期・非同期の計器を生成し、コールバックを保持・実行せずに登録解除を受け付ける。[Logs](../tests/fixtures/otel/TelemetryLogsProbe.java) は重大度とログレコードの組み立てに対応する。計測有効時の収集、コールバックの実行と解除、OTLP 出力は未実装。

**共通属性**　[Attributes の比較](../tests/fixtures/otel/TelemetryAttributesProbe.java) では、同名の別型キーによる上書き、型付き検索、列挙順、ビルダーの再利用、削除、配列との変更の共有を確認する。Span、メトリクス、ログに同じ属性を渡せる。

**構造化ログと属性**　[Value と KeyValue の比較](../tests/fixtures/otel/TelemetryValueProbe.java) では、ログ本文、Span とログの属性に構造化データを渡す。文字列、真偽値、整数、浮動小数点数、バイト列、配列、キーと値の組、空値に対応した。可変長引数とバイト列はコピーし、`of(List)` は元の変更を反映する読み取り専用ビューを返す。入れ子の JSON 表現では重複キーと入力順を維持する。

**コンテキストの伝播**　[関数ラッパーの比較](../tests/fixtures/otel/TelemetryFunctionProbe.java) では既存の `Runnable` に加え、`Callable`、`Supplier`、`Function`、`BiFunction`、`Consumer`、`BiConsumer` に対応する。呼び出し元のコンテキストの復元、別スレッドへの伝播、戻り値と例外の引き渡しを確認する。

[OpenTelemetry の比較テスト](../tests/compare-otel.sh) はアプリの JAR に OpenTelemetry のクラスを含めずに実行し、12本とも上記5バージョンで 1.68.0 の標準出力と一致した（計60件）。この比較では `--enable-opentelemetry` で同梱 API を選択する。不正な引数や壊れたパーセント表記に対する標準エラーへの警告は未対応。

**✅ [ランタイム優先のクラス解決](#runtime-class-priority)を比較済み**　[クラス解決の比較](../tests/compare-runtime-priority.sh)で OpenJDK 8・11・17・21・25 と、JAR、WAR の `WEB-INF/classes`・`WEB-INF/lib`、外部 JAR、後二者の分割 Wasm の計 30 通りを照合した。`Objects`・`ObjectName`・Servlet の `Cookie` は直接呼び出しと反射呼び出しでランタイム版を使い、同じパッケージのアプリ固有クラスも利用できた。`CatalogFeatures` のアプリ版は Java 8 でのみ初期化された。[WAR 配備の比較](../tests/compare-runtime-priority-servlet.sh)ではランタイム版が優先されるクラスの `@WebServlet` を無視し、OpenTelemetry 無効時にはアプリ版の `ContextKey` の注釈を検査することを確認した。

**✅ OpenTelemetry API の提供元を切り替えて比較済み**　アーカイブ変換時の既定は OFF。`--enable-opentelemetry` の指定時は同梱したクラスを優先し、`--disable-opentelemetry` で設定ファイルの指定を解除できる。[比較用 WAR](../tests/compare-otel-provider.sh) の `WEB-INF/lib/provider.jar` に識別用の `ContextKey` と、同じパッケージのアプリ固有クラス `Companion` を含めた。Java 25 で直接呼び出しと反射呼び出しの両方を実行し、アプリ側の初期化は OFF で 1 回、ON で 0 回になった。どちらも `Companion` とローカル JMX の Memory MBean を利用できた。JAR・WAR の直接実行、変換済み Wasm、依存 JAR の分割、設定ファイルの上書き、同じ AOT キャッシュでの OFF → ON → ON → OFF の再利用も確認した。現在の実装は変換時に提供元を固定する。同一 Wasm の起動時切り替えの要否は確認中。Rust SDK の起動や OTLP への送信は未実装。

- [ ] Java 8・11・17・21・25 の各仕様に合わせて `java.lang.management` と `javax.management` およびそのサブパッケージを Rust で実装する。既存の [DynamicMBean の登録と操作](../src/wasm/bytecode/language/management/jmx/registry.rs) を拡張し、Standard MBean、MXBean、プラットフォーム MXBean の自動登録、Open MBean、Model MBean、クエリー、通知、クラスの読み込み、Monitor、Timer のサーバー登録、Relation に対応する。
- [ ] OpenTelemetry Java API（`opentelemetry-api`、`opentelemetry-context`、`opentelemetry-common`）を Rust で実装してランタイムに同梱する。Trace、Metrics、Logs、Baggage、伝播を扱う。Java スレッドごとの `Context` と `Scope`、`GlobalOpenTelemetry` の初期化、非同期計測のコールバックと解除を参照実装と比較する。
- [ ] `java.rmi` モジュール全体（`javax.rmi.ssl` を含む）を移植対象と [Java SE の API 集計](../tests/JavaSeDeclarations.java) に戻した。リモート呼び出しで扱う他の JMX 型にも直列化の相互運用を広げ、JRMP、リモート参照、分散 GC、外部 RMI Registry、JNDI、TLS 経由のリモート呼び出しに対応する。
- [ ] `javax.management.remote` と `javax.management.remote.rmi` のクライアントとサーバーを実装する。OpenJDK と javawc の役割を入れ替え、認証・認可、デシリアライズフィルター、属性の読み書き、操作呼び出し、通知、切断を検証する。JConsole からの接続も確認する。
- [ ] 未設定、RMI のみ、OpenTelemetry のみ、両方有効の4通りで同じアプリを実行する。各構成でローカル JMX が動作し、ランタイムが無効な機能の専用スレッドや通信を開始しないこと、有効な機能が設定どおり動作することを確認する。同じ WAR に識別可能な OpenTelemetry API を入れ、ON ではアプリ側の静的初期化が一度も走らず、OFF ではアプリ側の実装が呼ばれることを、直接呼び出しとリフレクションの両方で検証する。設定の切り替え順を逆にして AOT キャッシュ再利用時も確認する。[残課題一覧](#todo-jmx)。

## 残課題一覧

同じ課題は一つの行で管理する。課題名から代表的な設計・比較結果へ、本文の「残課題」から一覧の該当行へ移動できる。

「実装」は実装とその動作確認、「検証」は既存実装の比較や計測、「実装・検証」は両方の作業が残る課題を示す。採否を検討中の最適化候補は各節で扱う。

### Java と Wasm の連携

| 課題 | 残作業 | 対象と確認内容 |
| --- | --- | --- |
| <a id="todo-jmx"></a>[JMX、RMI と OpenTelemetry](#scope-jmx) | 実装・検証 | JMX の全機能と OpenTelemetry Java API を移植する。同一 Wasm の起動時の提供元選択、RMI と OpenTelemetry の個別設定、既定での無効化、OpenJDK との相互接続を検証する。 |
| <a id="todo-foreign"></a>[外部メモリと関数呼び出し](#scope-foreign) | 実装・検証 | 仮想アドレスとホストポインターの扱い、外部関数呼び出し。 |
| <a id="todo-instrument"></a>[Instrumentation](#scope-instrument) | 実装 | VM エージェントの取り付けと実行中のクラス再定義。 |
| <a id="todo-proxy"></a>[動的プロキシと組み込み型](#scope-proxy) | 実装 | 生成フィールドの旧版での書き換え（方針確認中）、クラスファイル未登録のレシーバーの一般呼び出し、変更可能な静的状態の共有、例外メッセージの差異。 |
| <a id="todo-templates"></a>[文字列テンプレート](#scope-templates) | 仕様確認 | 独自の `Processor.Linkage` は Java 21 の sealed 制約と矛盾するため方針確認中。 |

### 並列実行と同期

| 課題 | 残作業 | 対象と確認内容 |
| --- | --- | --- |
| <a id="todo-workers"></a>[ゲスト Java の並列実行](#scope-workers) | 検証 | 協調実行と区別し、複数 CPU 上での VarHandle のメモリ順序、非同期コールバック、AtomicMarkableReference と AtomicStampedReference の同時更新を検証する。 |
| <a id="todo-pool"></a>[ForkJoinPool と同期処理](#scope-pool) | 実装・検証 | 高負荷時の待機、自動スケジューリングにおける JDK との差、ワーカー競合時のタスク選択、Phaser の待機補償、CyclicBarrier の物理スレッド間の競合とタイミング。 |
| <a id="todo-exchange"></a>[Exchanger](#scope-exchange) | 実装 | 競合時に交換先を複数スロットに分散する。 |
| <a id="todo-streams"></a>[並列ストリーム](#scope-streams) | 実装・検証 | 分割・実行・結合を通して検証する。対象はリソース検索、乱数、正規表現の変更検出、順序付きの絞り込みと分割、プリミティブ走査器、reduce・集約、toConcurrentMap・teeing。並列モードの保持だけでは完了としない。 |
| <a id="todo-arrays"></a>[配列の並列処理](#scope-arrays) | 実装・検証 | 数値配列の並列ソートを複数 CPU で測定し、切替サイズを検証する。[ゲスト Java の複数 CPU 同時実行](#todo-workers)が可能になった段階で、参照配列の `parallelSort`、`parallelSetAll`、`parallelPrefix` の分割効果と安定性・実行順・丸め・例外後の部分更新を再検証する。 |
| <a id="todo-map"></a>[ConcurrentHashMap](#scope-map) | 実装 | 可視性と並行更新を扱う。一括操作をしきい値に応じて分割し、並列に処理した結果を結合する。直列化の保存形式を決定し、OpenJDK と双方向に読み書きできるようにする。 |

### Web アプリとデータ処理

| 課題 | 残作業 | 対象と確認内容 |
| --- | --- | --- |
| <a id="todo-sessions"></a>[HTTP セッションの永続化と複製](#scope-sessions) | 実装 | 単一配備のメモリ内セッションを自動退避・復元し、再起動後に復元する。プロセス間・サーバー間の複製と CDI の SessionScoped の状態を扱う。 |
| <a id="todo-cdi"></a>[CDI の依存解決とライフサイクル](#scope-cdi) | 実装・検証 | リソース注入、管理 Bean のライフサイクル、Bean 探索、会話スコープ、プロキシ、イベント、ビルド時拡張、具象クラスへのデコレーター適用、抽象デコレーターのサブクラス生成。初期化失敗時の破棄と通常スコープのプロキシを検証する。 |
| <a id="todo-servlet-auth"></a>[Servlet の認証と実行主体](#scope-servlet-auth) | 実装 | クライアント証明書による認証と `@RunAs` による実行主体の切り替え。 |
| <a id="todo-push"></a>[サーバープッシュ](#scope-push) | 仕様確認 | Servlet からの送信を対象に含めるか確認中。HTTP クライアントの受信は維持する。 |
| <a id="todo-validation"></a>[Jakarta Validation 3.1](#scope-validation) | 実装・検証 | 検証実装の選択と設定、複数のグループ順序、型変数の解決、メッセージ内の EL、CDI の実行時検証の互換性、REST の実行時検証設定と例外マッピングを扱う。 |
| <a id="todo-jsp"></a>[JSP の事前変換](#scope-jsp) | 実装・検証 | 一般の EL 式、カスタムタグ、[JSTL 3.0](#scope-jstl) の残りのタグと関数の事前解決と描画、EL やタグをまたぐスクリプトレット、`jsp:param` などに残る `jsp:attribute` の対応、依存関係による差分再生成と JSP API の互換性（第48節）。動的登録は事前変換済みページへの対応付けに限り、リクエスト中に翻訳しない。 |
| <a id="todo-lifecycle"></a>[Servlet のライフサイクル](#scope-lifecycle) | 検証 | Servlet 5.0 記述子を使う動的登録リスナーで、3つの取得操作の制限を記述子とコンテナのどちらに合わせるか決める。 |
| <a id="todo-rowset"></a>[RowSet](#scope-rowset) | 実装 | データベースへの変更の書き戻しと競合処理。挿入前の主キー検査の方針を確認中。 |
| <a id="todo-xsd"></a>[XSD](#scope-xsd) | 実装 | 参照先の自動取得の許可範囲を決定する。[別文書への xs:ID 出力と XMLEventReader の部分木](ISSUES_OpenJDK.md#validation-dom-stax) は OpenJDK 5 世代で例外を再現し、互換方針を確認中。 |
| <a id="todo-kerberos"></a>[Kerberos と SASL](#scope-kerberos) | 実装 | KDC と SASL の GSSAPI。DIGEST-MD5 と NTLM は既定で無効にし、明示的に有効化した方式だけを提供する。`jdk.sasl.disabledMechanisms` の禁止を優先する。 |
| <a id="todo-jgss"></a>[JGSS](#scope-jgss) | 実装 | 資格情報の取得、認証確立、暗号化通信。 |

### 日時、文字列、数値

| 課題 | 残作業 | 対象と確認内容 |
| --- | --- | --- |
| <a id="todo-locale"></a>[地域別の日時表現](#scope-locale) | 実装 | 時間帯名は圧縮表の収録方法を確認後、表示と解析を実装する。 |
| <a id="todo-charset"></a>[文字コード変換](#scope-charset) | 実装・検証 | Java 8 の X11 用 `x-COMPOUND_TEXT` の対応方針を確認する。第49節に登録済み文字セットの逐次変換と保持メモリの検証結果を記載。 |
| <a id="todo-bundles"></a>[ResourceBundle](#scope-bundles) | 実装 | JDK 内部のバンドルの対象範囲と、各版での公開範囲・検索失敗時の原因を確認して実装する。 |

### ファイル、設定、画像

| 課題 | 残作業 | 対象と確認内容 |
| --- | --- | --- |
| <a id="todo-java-home"></a>[利用者ごとの `java.home` とランタイム標準設定](#scope-java-home) | 設計・実装・検証 | JDK 付属設定をランタイムで共有し、利用者別の上書き、ゲストへの公開範囲、既存の保存先との互換性を検証する。 |
| <a id="todo-zipfs"></a>[ファイルシステムのプロバイダー](#scope-zipfs) | 実装 | ZipFS の更新と書き込み用オプション、ZIP 固有の属性ビューの残り。 |
| <a id="todo-watch"></a>[ファイル監視](#scope-watch) | 実装・検証 | Linux 以外のホストでの監視と、各プラットフォームの修飾子・通知動作の検証。 |
| <a id="todo-images"></a>[画像コーデック](#scope-images) | 実装 | PNG の残りの出力型（16 ビット RGB・RGBA の高精度保持時のメモリ上限は方針確認待ち）と ICC プロファイル付き JPEG の色変換と成分数不一致時の例外、JPEG の読込パス指定と GIF の開始パスが 1 以上の場合の扱い（方針確認待ち）、PNG の一部バンド読込時の版別例外（方針確認待ち）、BMP の書込時の全バンド指定・部分読込時の範囲外指定（方針確認待ち）と BMP の数値指定 4 の埋め込み ICC 色変換、JPEG の 2 成分出力と 565 の緑を 5 ビットの位置に移す際の範囲外値（方針確認待ち）、TIFF の成分数を減らす書込（方針確認待ち）、高ビット深度のカラー画像の書込バンド選択、TIFF のアプリ独自タグセットを復元するかの判断、画像ファイルの読込・保存時のメタデータとパレットの保持（TIFF の標準ツリー変換は比較済み）、BigTIFF の扱い、高さ2〜4のインターレース GIF の互換性、独自 SampleModel・ColorModel の組み合わせ。 |

<a id="scope-java-home"></a>
## 利用者ごとの `java.home` とランタイム標準設定（設計案）

[残課題](#todo-java-home)　ホストに JDK がない環境でも、アプリと javawc のバージョンが同じなら同じ JDK 標準設定で動くようにする。変更したいファイルだけを利用者の `java.home` 配下に置く。初回起動でファイルを展開しない。更新時に未変更の設定が古いまま残ることも防げる。

### 配置と見え方

- CLI の既定の保存先は Linux・WSL では `$XDG_CONFIG_HOME/javawc`、未設定または相対パスなら `$HOME/.config/javawc`。macOS は `~/Library/Application Support/javawc`、Windows は `%APPDATA%\javawc` を候補とする。起動ユーザーの絶対パスを確定できない場合や、ホストの設定ディレクトリを渡されない組み込み実行では同梱値だけを使う。カレントディレクトリやシステム共通の場所を探さない。
- Java に見せる既定の `java.home` は固定のゲスト絶対パス（案 `/home/javawc/.config/javawc`）。`~` を含む文字列やホストのユーザー名を返さない。ホスト側の保存先とは設定ファイルの相対名で対応付ける。`user.home`、作業ディレクトリ、一時ディレクトリは独立に扱う。
- 例として Java 17 のログ設定だけを変更する場合、Linux の既定では `~/.config/javawc/conf/logging.properties` を置く。他の設定は同梱値を使う。利用者間で設定を共有しない。同じ利用者の複数アプリで既定値を変えたい場合は、起動ごとに別の設定ルートを指定できるようにする。
- `-Djava.home=/app/jdk` を指定した場合は、既定の利用者ディレクトリを探索せず、明示的に公開したゲスト側の `/app/jdk` を上書き元にする。空のディレクトリを指定すれば同梱設定だけで起動できる。既存の `--dir HOST::GUEST` は読み書き可能なので、設定だけを渡す目的でホストのホーム全体を公開しない。`jwc.config.json` は従来どおり `--config` で渡す CLI 引数の既定値に限定し、`java.home` から自動実行しない。

### 設定の解決

| 用途 | Java 8 の相対パス | Java 11・17・21・25 の相対パス |
| --- | --- | --- |
| ログ、ネットワーク | `lib/logging.properties`、`lib/net.properties` | `conf/logging.properties`、`conf/net.properties` |
| XML 処理 | `lib/jaxp.properties` | `conf/jaxp.properties` |
| セキュリティプロパティ | `lib/security/java.security` | `conf/security/java.security` |
| Kerberos の任意設定 | `lib/security/krb5.conf` | `conf/security/krb5.conf` |
| TLS の信頼ストア | `lib/security/jssecacerts`、`lib/security/cacerts` | 同左 |

1. 各 API が規定するプログラムからの指定、システムプロパティ、専用ファイル指定の優先順位を維持する。例として `java.security.krb5.conf` の明示指定を先に調べる。明示パスが読めない場合に別の信頼ストアや設定へ黙って切り替えない。失敗時の例外・既定動作は API ごとに比較する。
2. API が標準ファイルを参照するときだけ、対象版の相対パスにある利用者ファイル、同梱ファイルの順に選ぶ。ファイル単位で差し替え、一律のキー単位マージは行わない。`java.security.properties` の追加と置換など API 固有の規則は選択後に適用する。不在、空ファイル、不正な内容、権限拒否を区別する。任意ファイルが配布版に存在しない場合は不在を表現し、架空の KDC や認証情報を補わない。
3. Java バージョンと相対パスをキーにした読み取り専用の索引をランタイムで共有する。共通内容は一度だけ保持し、必要なファイルだけを展開・解析する。生成元、配布条件、対象版、更新手順を記録する。アプリの Wasm、JAR、WAR に既定値や利用者の設定を埋め込まない。通常のビルドと実行で `JAVA_HOME` やインストール済み JDK に依存しない。
4. [プロパティ取得](../src/runtime_cli/archive/language.rs)と初期プロパティ一覧で同じ値を返す。設定ルートは起動時に確定し、`System.setProperty` や `clearProperty` でホスト側の参照権限が変わらないようにする。解析結果は実行環境ごとに保持し、各 API の初期化・再読込時期に従う。再起動を伴わない複数配備でも上書き値を混在させない。

### 公開範囲と移行

- 既定のホスト側ディレクトリを丸ごと WASI にマウントしない。ランタイムが認識する相対名だけを起点ディレクトリの権限内で開く。絶対パス、親参照、シンボリックリンク等による範囲外の参照を防ぐ。利用者の秘密鍵、キータブ、パスワードファイルや任意のファイルを自動取得しない。機密情報を含む設定の利用は明示指定に限定する。
- 標準 API 内部の設定取得と、アプリからの `File`・`Files` による直接参照を区別する。公開可能な同梱ファイルは読み取り専用の仮想ファイルとして列挙・読取・属性取得をそろえる。ホストの上書きファイルの中身をゲストに直接見せるには明示的な公開を必要とする。内部の有効値と公開ファイルが異なる場合は診断で出所だけを示す。JRT の `/modules` と `/packages` はアプリの仮想リソースに限定したままにする。
- [Preferences](../src/runtime_cli/archive/filesystem/preferences.rs) の `.systemPrefs` は書き込みを伴う。既定の `java.home` を追加するだけで従来の保存先が変わらないようにする。既存の `java.util.prefs.userRoot`・`systemRoot` と公開済みの保存先を尊重し、同梱領域へ書き込まない。
- [Kerberos](../src/runtime_cli/archive/kerberos/keytab.rs) は専用プロパティが未指定で `java.home` にも設定がない場合、ゲストに公開済みの `/etc/krb5.conf` を優先し、未公開なら OS のシステムファイル `/etc/krb5.conf` をホストから直接読めるようにする。現状はゲスト経由のみ。ホストの `/etc` 全体や、設定で参照された別ファイルへのアクセス権は付与しない。キータブは引き続きゲストの権限内で解決する。
- [MIME 判定](../src/runtime_cli/archive/filesystem/path/mime.rs) では、OS のシステムファイル `/etc/mime.types` を引き続きホストから読み取る。WASI で公開された `user.home/.mime.types` を優先し、システム定義にない拡張子は同梱表で補う。`/etc` をゲストに公開する必要はない。[地域の時刻設定](../src/runtime_cli/timezone.rs) と同様、JDK 付属設定の移行対象から外す。

### 実装順と受入条件

1. 設定名ごとに現在の取得経路、対象版、配布元、公開可否を棚卸しする。最初にプロパティと読み取り専用の設定取得を実装し、ログ・ネットワーク・XML から接続する。セキュリティ、TLS、Kerberos は信頼元の変更、更新方法、読取失敗を個別に検証してから接続する。
2. Java 8・11・17・21・25 で設定なし、単独の差し替え、削除後の復帰、専用プロパティとの競合、空・破損・権限拒否を比較する。CLI・設定ファイル・組み込み実行での優先順位、複数アプリの分離、直接読取、外部リンク拒否、Preferences の保存先も検証する。
3. JDK 未導入、ホームなし、読み取り専用ホームでも起動でき、通常起動では設定ディレクトリを作らないことを確認する。ホストのファイルアクセスを記録し、未使用の設定を読まないことを確かめる。同梱前後のランタイム容量、アプリ Wasm 容量、初回起動時間、初回参照と再参照のコストを測る。

## Java 25 の比較テスト

- ✅ [TLS 設定の比較](../tests/compare-ssl-config.sh) でクライアントとサーバーの暗号スイートの有無、HTTPS のエンドポイント識別設定、`HttpClient` の `SSLParameters` のコピーを照合した。
- ✅ `ImageStreamCodecProbe` でストリーム経由の PNG の書き込み・読み戻し、ピクセル値、入力のクローズを照合した。`ImageMetadataProbe` で標準ツリーと独自フォーマットの取得を照合した。

- ✅ `AccessibilityProbe` でロール、状態、関連とプロパティ通知を照合した。表示名の翻訳は英語と日本語に限定する。
- ✅ `ImageStreamProbe`、`ImageFileProbe`、`ImageSpiProbe`、`ImageEventProbe` でメモリとファイルの入出力、プロバイダーの登録・解除・順序、読み書きのイベントを照合した。
- ✅ [ImageSpiProbe](../tests/fixtures/ImageSpiProbe.java) を OpenJDK 8・11・17・21・25 と比較した。登録された SPI の複数の優先条件、逆順への変更と解除、循環、順序解決後のフィルター、再登録時の条件削除を確認した。組み込みの InputStream 用 SPI とアプリの SPI の優先順位を入れ替え、ImageIO が実際に選んだストリームから読み取る値も照合した。
- ✅ [組み込み画像コーデックとの競合](../tests/fixtures/ImageCodecOrderProbe.java) を `bash tests/compare-image-plugins.sh` で OpenJDK 8・11・17・21・25 と比較した。組み込み Reader・Writer を形式ごとに独立した SPI として登録し、PNG に対してアプリ優先、組み込み優先、登録解除、再登録を検証した。名前・拡張子・MIME・入力の識別・出力型による検索順と実際に読み書きした値が一致した。順序を指定していない SPI 同士の列挙順は保証しない。
- <a id="scope-images"></a>✅ `ImageMetadataNodeProbe` と `ImageMetadataFormatProbe` で DOM ノードと標準・独自フォーマットの宣言を照合した。[残課題「画像コーデック」](#todo-images)。

- ✅ `BeanContextProbe` と `BeanContextTransferProbe` で子の追加・移動・削除、サービス取得と解放、通知を照合した。`BeanContextResourceProbe` で JAR 内のバイナリ取得、`BeanContextPersistenceProbe` でリスナー用コレクションと空の子リストの読み書きを照合した。
- ✅ `RowSetProbe` の行挿入、列名検索、更新、`populate` 後の独立した読み取りと `LoginProbe` のログインモジュール制御を照合した。
- ✅ `tests/compare-script.sh` でスコープとアプリ提供エンジン、`tests/compare-renderable.sh` でパラメーターと画像生成を照合した。Wasmtime のスクリプトエンジンは上記の計画に含める。
- ✅ `InstructionProbe`、`OpcodeProbe`、`CodeModelProbe`、`InstructionMemberProbe` で命令生成、型、オペコード、分岐、例外範囲、メンバー参照を照合した。実装を含む検証用クラスは `.bin` として JAR に格納し、仮想 `.class` との混同を避ける。

- ✅ `ZipBulkProbe` で ZIP ストリームの一括読み取りと例外の継承関係を照合した。
- ✅ `SubjectProbe`、`AuthCallbackProbe`、`X500OverridesProbe`、`LegacyCertificateProbe` で主体の切り替え、コールバック、X.500 名、旧証明書 API の一部を照合した。
- <a id="scope-kerberos"></a>✅ `KerberosProbe` と `SaslProbe` でメモリ上のチケットと鍵、EXTERNAL・PLAIN クライアント、CRAM-MD5 のクライアントとサーバーを照合した。[SaslDisabledProbe](../tests/fixtures/SaslDisabledProbe.java) では OpenJDK 8・11・17・21・25 と初回利用時の禁止リスト、設定変更後の扱い、次候補の選択を確認した。[残課題「Kerberos と SASL」](#todo-kerberos)。
  - **キータブの取得**　[比較用スクリプト](../tests/compare-keytab.sh)はダミー鍵だけを使う。明示したファイル、`java.security.krb5.conf` の `[libdefaults]` にある `default_keytab_name` の候補、`user.home/krb5.keytab` の順に対応する。設定に候補があれば最初に存在するものを選び、全候補が存在しないときは最後のパスを使う。WASI で公開済みの範囲に限定する。対象の主体と鍵種別を検査し、版番号の降順で返す。[OpenJDK 8 の削除済み領域の読み飛ばし](ISSUES_OpenJDK.md#keytab-hole)は Java 8 設定でも 11 以降に合わせる。
  - **鍵を保存しない方針**　[Java 25 の getKeys](https://docs.oracle.com/en/java/javase/25/docs/api/java.security.jgss/javax/security/auth/kerberos/KeyTab.html#getKeys(javax.security.auth.kerberos.KerberosPrincipal)) は更新途中の読み取り失敗時に前回の鍵を返すことを推奨する。javawc は失効した鍵の再利用と漏えい時の影響を抑えるため、設定と既定パスだけを保持する。各取得時に再読込し、破損やアクセス失敗時は正常に読めた先頭部分も破棄して空配列を返す。読み取り用の Rust バッファーは解放前に消去する。アプリが受け取った鍵は使用後に `destroy()` で破棄する。更新側は同一ディレクトリーに新しいファイルを書き終えてから置換する。Java 8・11・17・21・25 設定で既定パス、設定指定、鍵種別の選別、削除済み領域、更新時の処理の計25件が通過した。破棄後の取得拒否、破損、再作成、削除の検査は javawc 固有の方針に従う。
  - **他実装との比較**　[MIT Kerberos の FILE](https://github.com/krb5/krb5/blob/master/src/lib/krb5/keytab/kt_file.c#L285-L407) と [Heimdal の FILE](https://github.com/heimdal/heimdal/blob/master/lib/krb5/keytab_file.c#L363-L434) は検索時にファイルを読む。[Heimdal は鍵の解放前に内容を消去する](https://github.com/heimdal/heimdal/blob/master/lib/krb5/keyblock.c#L61-L71)。[Apache Kerby](https://github.com/apache/directory-kerby/blob/trunk/kerby-kerb/kerb-util/src/main/java/org/apache/kerby/kerberos/kerb/keytab/Keytab.java#L145-L182)、[gokrb5 v8.4.4](https://github.com/jcmturner/gokrb5/blob/v8.4.4/keytab/keytab.go#L54-L118)、[Kerberos.NET](https://github.com/dotnet/Kerberos.NET/blob/develop/Kerberos.NET/Crypto/KeyTable.cs#L16-L77) は読み込んだ鍵の集合をオブジェクトが保持し、再読込は利用側が行う。調べた API の範囲では、更新失敗時に前回の成功結果を自動で返す方式は確認できなかった。
- <a id="scope-rowset"></a>✅ `RowBaseProbe`、`RowMetaProbe`、`RowSerialProbe` でプロパティ、パラメーター、メタデータ、シリアル化用ラッパーの一部を照合した。[残課題「RowSet」](#todo-rowset)。
- ✅ [WebRowSet XML](../tests/compare-rowset-xml.sh) は Java 8・11・17・21・25 で `Reader` と `InputStream` からの復元、`Writer` と `OutputStream` への出力、`ResultSet` からの出力を照合した。複合キー、列定義、挿入・変更・削除、null、空文字、エスケープ、数値・小数・日付・時刻を検証。比較した 8・11・17 では `updateValue`、21・25 では `updateRow` で更新を表す。読み込みは両方の形式を扱う。元と同じ値を指定した更新を含め、列名と列番号の両方で `columnUpdated()` を検証した。SQL 型マップのキーとクラス名を保存し、読み込み時はブートストラップローダーで解決する。アプリ側だけにあるクラスの拒否も確認した。
- ✅ [JoinRowSet](../tests/compare-rowset-join.sh) は同じ 5 バージョンで `addRowSet` の 5 オーバーロード、列名・列番号の設定と解除、複合キー、重複キー、空の結果、結合後の列順・行順・表名を照合した。右側の行を Java のキーでまとめ、両側を逆順に走査して結果の先頭への反復挿入を避ける。対応する結合種別は OpenJDK と同じ内部結合。
- ✅ [CachedRowSet の接続利用](../tests/compare-rowset-connection.sh) は Java 8・11・17・21・25 で JDBC プロキシを使い、パラメーター、クエリー設定、検索・更新、コミット・ロールバックと借用接続の維持を比較した。[変更前の行の取得と復元](../tests/fixtures/RowSetProbe.java)では `getOriginal()`、`getOriginalRow()`、`restoreOriginal()`、削除後の `setOriginalRow()` を照合した。外部データベースへの変更の書き戻しは引き続き実装対象。
- ✅ 同じ 5 バージョンの比較で、登録済みの JDBC ドライバーを使って `JdbcRowSet` を実行し、カーソルの移動、列名指定の取得、`JoinRowSet.addRowSet(Joinable)`、結合後のカーソル位置と接続の終了を照合した。結合には残りの行と数値の結合キーを複製する。列番号を同時に渡すオーバーロードは OpenJDK と同様に `ClassCastException` を投げる。`populate()` で列定義を複製し、取得元の列名を変えても複製先に影響しないことを Java 25 で確認した。

- <a id="scope-xpath"></a>✅ `javax.xml.xpath` の `fastxml` による式のコンパイル、名前空間、DOM ノードの同一性、`InputSource`、型指定と自動判定を `XPathProbe` と `XPathTypedProbe` で照合した。[リゾルバーの比較](../tests/fixtures/XPathBindingsProbe.java)では OpenJDK 8・11・17・21・25 で独自変数、名前空間付き拡張関数、述語・短絡評価、別の文書のノード集合、関数内からの別の式の評価、例外とセキュア処理を照合した。コンパイル時のリゾルバーを保持し、値は評価時に取得する。拡張関数に直接渡す Java の数値は元の型を保つ。セキュア処理時のアプリ登録関数は 8・11・17・21 で拒否し、25 で許可する。
- ✅ `javax.xml.datatype` の日時・期間、`GregorianCalendar` への変換、小数秒の精度を `tests/compare-xml-jgss.sh` の 3 本の比較アプリで照合した。独自プロバイダーの探索と任意精度の演算には制限がある。

- ✅ `javax.xml.catalog` の公開 ID、システム ID、URI の照合、書き換え、委譲、未解決時の処理を `tests/compare-xml-catalog.sh` で照合した。ファイル参照にはゲストのディレクトリ権限を適用する。
- <a id="scope-jgss"></a>✅ `org.ietf.jgss` の OID、チャネルバインディング、名前の入出力、認証前の設定を `JgssProbe` で照合した。[受信トークンの比較](../tests/fixtures/JgssTokenProbe.java) では、配列の部分範囲とストリームで不正な先頭タグ、長さ、OID と未対応方式の診断、認証未成立の状態を OpenJDK 8・11・17・21・25 で確認した。[残課題「JGSS」](#todo-jgss)。

- ✅ `java.security.interfaces` の RSA、DSA、EC、EdEC、XEC の鍵情報とデフォルトメソッドを `tests/compare-security-interfaces.sh` で OpenJDK と照合した。
- <a id="scope-foreign"></a>✅ `MemoryLayout` と `ValueLayout` の `VarHandle` 経由の読み書き、更新、境界・スコープの例外を `ForeignVarHandleProbe` で照合した。[残課題「外部メモリと関数呼び出し」](#todo-foreign)。

## 現行方針

標準 API は関連する複数の機能を並行して実装し、比較用のアプリも併せて用意する。各担当は途中で個別にビルドを起動せず、変更がまとまった段階で共通の CLI をビルドする。その CLI で対象範囲の軽量な比較テストをまとめて実行し、宣言件数もまとめて更新する。実装済みで未検証の項目は、動作を確認するまで完了扱いにしない。

javawc のコンパイラは JAR・WAR 内のクラスファイルを入力とする。旧ソースコンパイラで得た実験結果は設計資料として残している。以下のソースコンパイルやソース版の実装への記述は、その時点での試作を指す。

アプリケーションの入力はビルド済みの JAR または WAR とする。既存の Java ビルドで生成される `.class`、リソース、マニフェスト、Web 配備情報を読み込み、アーカイブ一式を一つの WasmGC 最適化単位として扱う。Spring Boot の実行可能 JAR では `BOOT-INF/classes`、`BOOT-INF/lib`、起動クラスを認識する。実行可能 WAR では `WEB-INF/lib-provided` を含む組み込み起動と、外部コンテナに配備する場合の依存関係を区別する。入れ子の JAR は起点と検索順を保持し、クラスとリソースの検索に使う。リリース依存のクラスとリソースは、各 JAR のマニフェストに従って選ぶ。[Spring Boot のアーカイブ仕様](https://docs.spring.io/spring-boot/specification/executable-jar/nested-jars.html) · [JAR ファイル仕様](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html)

**Java 標準の Annotation Processing はアプリケーションのビルド時に完了する。** `javax.annotation.processing`（JSR 269）のプロセッサーは Java ソースのコンパイル時に実行する。Wasm への変換時と配備後の実行時にはプロセッサーを起動しない。詳細は第27節に記載する。

通常 JAR の起動では、マニフェストの `Class-Path` にあるローカルアーカイブを再帰的にたどる。末尾にスラッシュが付いたローカルディレクトリの通常ファイルも、同じ検索順でクラスとリソースに加える。ディレクトリ走査では同じ検索ルート内のシンボリックリンクを別名のままたどる。依存 JAR のマニフェストを後続の項目より先に調べ、重複と循環を除きながら検索順を保つ。依存 JAR でもマルチリリースの対象を選ぶ。[マニフェストの依存解決](../src/java/binary_archive/class_path.rs) · [JAR の比較](../tests/fixtures/ManifestClassPathProbe.java) · [ディレクトリの比較](../tests/fixtures/ManifestDirectoryClassPathProbe.java)

**✅ 起動エージェントから独自ローダーへの JAR 追加を比較済み**　[追加テスト](../tests/compare-system-loader-append.sh) で OpenJDK 11・17・21・25 の `appendToSystemClassLoaderSearch` と、独自ローダーの非公開メソッド `appendToClassPathForInstrumentation` への委譲を確認した。実行時にマウントした JAR のリソースを検索・列挙・読み取りできる。独自ローダーが追加 JAR のクラスを実行時に Wasm に変換し、初期化・メソッド呼び出し・クローズ後のクラス同一性を保つことも同じ 4 版で確認した。

**✅ 起動エージェントから既定ローダーへ追加した JAR を比較済み**　[検索テスト](../tests/compare-agent-search.sh) で OpenJDK 11・17・21・25 の通常 JAR を比較した。システムとブートストラップの検索先に別々の JAR を追加し、ローダーの可視範囲、重複 URL の除外、クラスの同一性、初期化とメソッド実行を確認した。Spring Boot Loader 4.2.0 の JAR・WAR は OpenJDK 17・21・25 で親子ローダーのリソース列挙順と追加クラスの共有を確認した。OpenJDK 25 では入れ子のアプリケーションに同名クラスを配置し、親の追加 JAR 側のメソッドが実行されることも確認した。

**✅ 追加前後の同名クラスの検索を比較済み**　[同名クラスのテスト](../tests/compare-agent-shadow.sh) で OpenJDK 11・17・21・25 と比較した。追加前に読み込んだクラスを維持し、追加後の初回検索では `loadClass`、`Class.forName`、クラスリテラルからブートストラップ側を選ぶ。別メソッドから検索先を追加する場合も、静的・仮想メソッド、引数の評価順、静的・インスタンスフィールドの読み書き、生成とコンストラクター、`getClass()` の同一性が一致した。検索先を追加しない[ロード済みクラス一覧のテスト](../tests/compare-agent-classes.sh)も OpenJDK 25 と再比較した。

**✅ 同名クラスの型検査と配列を比較済み**　[同名クラスのテスト](../tests/compare-agent-shadow.sh) を拡張し、OpenJDK 11・25 と比較した。親ローダー側で生成したインスタンスの型検査、同じ名前で定義ローダーが異なるオブジェクトと配列のキャスト拒否、配列への格納と拒否、一次元・二次元の配列のクラス同一性が一致した。通常 JAR の [ReflectArrayProbe](../tests/fixtures/ReflectArrayProbe.java) も OpenJDK 25 と一致した。

**✅ 親ローダーが別の継承関係を提供する場合を比較済み**　[継承テスト](../tests/compare-agent-hierarchy.sh) で OpenJDK 11・17・21・25 と比較した。起動エージェントが追加した同名クラスの親とインターフェースが配備物と異なる場合、実際の定義を使ってアプリ側の子と孫を再リンクする。定義ローダー、親の同一性、継承したフィールドとメソッド、`super` 呼び出し、消えたメンバーとインターフェースの例外、配列の代入検査が一致した。検証時に解決されたインターフェースと追加後に初めて解決したインターフェースを区別し、デフォルトメソッドの実行結果も確認した。

**✅ システムローダーに追加した JAR のパッケージ封印を比較済み**　[封印テスト](../tests/compare-agent-packages.sh) で OpenJDK 11・17・21・25 と比較した。配備物と追加 JAR のどちらから先に読み込んでも、最初のパッケージ属性を保持し、異なる場所からの封印済みパッケージへの追加と既存パッケージの後からの封印を拒否する。配備物のクラス名が追加 JAR にも存在する場合の選択、パッケージ別のマニフェスト属性、定義ローダーのパッケージ同一性、例外メッセージも確認した。

**✅ 独自システムクラスローダーを比較済み**　`-Djava.system.class.loader=CLASS` をアーカイブ入力に指定し、[通常 JAR](../tests/compare-system-loader.sh) の直接実行と元の JAR を移動した後の Wasm 実行を OpenJDK 8・11・17・21・25 と比較した。コンストラクターの親、初期化中の再入、メインクラスの検索、コンテキストローダー、リソース列挙と読み取りを確認。[Spring Boot Loader 4.2.0](../tests/compare-system-loader-boot.sh) は OpenJDK 17・21・25 で実行可能 JAR と WAR の親子関係とリソースの可視範囲を比較した。変換後のローダー変更や同名の別のメインクラス定義への置き換えは未対応。

**✅ マニフェストの選択と解析を比較済み** [比較テスト](../tests/compare-manifest-selection.sh) で OpenJDK 8・11・17・21・25 の起動クラス、パッケージ属性、`JarFile.getManifest()` を照合。大文字小文字だけが異なる名前の混在時、8・11 は標準の綴りを優先し、17 以降は ZIP 中央ディレクトリで最後に現れる項目を使う。同名項目の再出現、末尾改行の欠落、CR のみの改行、不正な見出し・セクションと長すぎる行も確認した。Java 25 の Spring Boot では JAR と WAR のパッケージ属性、ホーム設定、推移的なクラスパス、モジュールへのアクセス指定を比較した。

**✅ ClassLoader の相対パス検索と ZIP 項目の混在を比較済み** `bash tests/compare-runtime.sh --manifest-directory` で OpenJDK 8・11・17・21・25 と一致。外部ディレクトリで `.`、`..`、連続する区切りを解決し、依存 JAR にも同じ綴りの ZIP 項目があればクラスパス順で列挙する。元のディレクトリと依存 JAR を移動後、URL の列挙・読み出し、`Class.getResource` と `ClassLoader.getSystemResourceAsStream` を確認。

**✅ URLClassLoader のパッケージ属性と封印を比較済み** [比較テスト](../tests/compare-loader-package.sh) で Java 8・11・17・21・25 の JAR 本体、JAR 直下、子ディレクトリを起点にクラスの読み込み順を変え、封印、マニフェストの属性、CodeSource、Class-Path の参照範囲を照合した。既定ハンドラーの JAR 直下は Java 8 ではディレクトリ、11 以降では JAR として扱う。

**✅ ディレクトリからのクラス定義と CodeSource を比較済み** [比較テスト](../tests/compare-loader-directory-class.sh) で Java 8・11・17・21・25 の埋め込みディレクトリ、空白を含む子ディレクトリ、JAR のマニフェスト経由のクラス定義を照合した。元の配備物を移動した状態で、定義元 URL、ローダーごとのクラス識別、静的初期化と再検索を確認した。

**✅ URLClassLoader のサブディレクトリ検索を比較済み** [比較テスト](../tests/compare-loader-root.sh) で Java 8・11・17・21・25 の検索件数と読み出し結果を照合した。空白の表記やパーセントエスケープ、フラグメントが異なる URL でも検索範囲を維持し、親ディレクトリのファイルを返さない。

**✅ ディレクトリ由来の URLConnection を比較済み** [比較テスト](../tests/compare-loader-file-connection.sh) で Java 8・11・17・21・25 のマニフェスト由来のファイル、末尾スラッシュの有無が異なるディレクトリ、実行時の file URL を確認した。コンパイル後に元の配備先を移動し、サイズ、更新時刻、MIME 型、接続後の設定変更、接続ごとの読み取り位置が一致した。URL 文字列からの再取得、空の相対パス、親ディレクトリ、日本語や空白、% と # を含むファイル名、クエリ、フラグメント、配備先外の参照と欠落ファイルを比較した。組み込みリソースの URL 表記は引き続き jar:javawc: を使う。

**✅ URLClassLoader のファイル所有とクローズを比較済み** [比較テスト](../tests/compare-loader-file-close.sh) で Java 8・11・17・21・25 のマニフェスト由来の埋め込みファイルと実行時の file URL を検証した。ローダー経由のストリームは close 後の読み取りで IOException になり、URL から直接開いたストリームとシステムローダー経由のストリームは引き続き読める。mark、reset、available も照合した。

**✅ 不正なマニフェスト依存を持つ JAR の除外を比較済み。** [通常 JAR](../tests/compare-loader-manifest.sh) では未知のプロトコルを含む依存 JAR とその参照先を除外し、後続の兄弟 JAR を検索する動作を OpenJDK 8・11・17・21・25 と比較した。起動 JAR 自体の不正な `Class-Path` はコンパイル時に診断する。OpenJDK 25 と Spring Boot 4.2.0 では `!/` を欠く `jar:` URL を持つ外部 JAR の除外を [PropertiesLauncher](../tests/compare-boot-manifest.sh) と [JarLauncher・WarLauncher](../tests/compare-boot.sh) の `--manifest-only` で確認した。

**✅ URLClassLoader のマニフェスト依存先を比較済み** [比較テスト](../tests/compare-loader-manifest.sh) で Java 8・11・17・21・25 の検索順、循環と重複の除外、空白を含む JAR 名、ディレクトリ、addURL と getURLs、推移的な依存先のクラス初期化を確認した。コンパイル時に解決したローカルの Class-Path を起点ごとに記録し、配備ディレクトリを移動してから Wasm だけで実行した。

**✅ マニフェスト由来のディレクトリを基点にした URLClassLoader の検索を比較済み** `bash tests/compare-runtime.sh --manifest-directory` で元のディレクトリと依存 JAR を移動し、Java 8・11・17・21・25 の各プロファイルで OpenJDK と一致。[比較プログラム](../tests/fixtures/ManifestDirectoryResourcesProbe.java) で相対 URL から作った検索元、正規化後に検索元の外に出る名前、先頭の `/`、ディレクトリと JAR が混在する場合の列挙順と読み出し内容を確認。

**✅ JAR 内ディレクトリを基点にした URLClassLoader の検索を比較済み** `bash tests/compare-runtime.sh --url-loader-factory` を OpenJDK 8・11・17・21・25 と javawc-cli で実行し、各 2 件が一致。[比較プログラム](../tests/fixtures/UrlLoaderPathProbe.java) で `./`・`../`・先頭の `/`、日本語・空白・`#`・`%20` を含む名前、ストリームの読み取り、異なる検索元から同一項目に到達する列挙を確認。Java 25 では `--jar-relative-resources` も一致。

**✅ クラスパス内のリンクを比較済み** `bash tests/compare-runtime.sh --manifest-directory-links` でリンク経由のクラス、相対・絶対リンクで同じディレクトリを指す別名、リンクを連鎖したリソース、リンク切れを含む名前一覧を OpenJDK 8・11・17・21・25 と比較した。配備元を移動した後の Wasm では、探索ルート外のファイルと祖先への循環を展開しないことも確認した。`tests/compare-boot-directory.sh` に依存 JAR とリソースの別名を加え、Spring Boot Loader 4.2.0 と OpenJDK 25 で全 9 ケースが一致した。

**✅ 起動パスと依存 JAR のリンク解決を比較済み** 起動用 JAR は実体の場所を基準に `Class-Path` をたどる。依存 JAR のマニフェストではリンクの場所を基準にする。`bash tests/compare-runtime.sh --manifest-symlinks` で循環参照、`inspect --resolve-class-path` の順序、元の配備先を移動した後の Wasm の動作を Java 8・11・17・21・25 で確認した。

**✅ 任意の依存クラスの検索を OpenJDK 21・25 と比較済み。** [比較スクリプト](../tests/compare-optional-plugins.sh) で通常 JAR、Spring Boot fat JAR、実行可能 WAR の 3 形式を比較した。依存 JAR 間で同名のリソースを置き、欠落したクラスの例外、クラスローダーの一致、初期化とインスタンス生成の順序、依存順に応じたリソースの選択を確認した。コンパイル後に入力アーカイブと外部依存を移動してから Wasm を実行する。

**✅ 実行時の追加定義を OpenJDK 21・25 と比較済み。** `bash tests/compare-optional-plugins.sh --defined` で [同じ名前の再検索](../tests/fixtures/boot/DefinedPluginProbe.java) を確認した。最初の `ClassNotFoundException` の後、リソースを `Lookup.defineClass()` で定義すると、次の `Class.forName()` で初期化され、コンストラクターを呼び出せる。

**✅ クエリ付きのマニフェスト依存を OpenJDK 21・25 と比較済み。** ローカルの `Class-Path` にあるクエリをファイル名に含める処理を通常 JAR と Spring Boot の外部依存で共有。`tests/compare-runtime.sh --manifest-queries` で推移的な依存、空白とプラス記号、同じベース名の JAR 間のリソース検索順を照合する。

**✅ フラグメント付きのマニフェスト依存を比較済み** [比較プログラム](../tests/fixtures/ManifestFragmentProbe.java) を `bash tests/compare-runtime.sh --manifest-fragments` で実行した。Java 8・11 では該当 JAR をスキップする。17・21・25 ではクラスを読み込めるが、リソースの `URL.openStream()` は `MalformedURLException` になり、`ClassLoader.getResourceAsStream()` は null を返す。重複 URL とディレクトリも同じテストで確認した。

**✅ 比較済み** マニフェストの `Class-Path` で参照したディレクトリを、ルートと空ディレクトリも含めてリソースとして登録する。[ディレクトリの比較](../tests/fixtures/ManifestDirectoryResourcesProbe.java) は `bash tests/compare-runtime.sh --manifest-directory` で Java 8・11・17・21・25 と照合した。依存 JAR とディレクトリを混在させ、重複・循環参照も加えた。コンパイル後に元の依存先を移動しても、末尾のスラッシュの有無、一覧、同名ファイルの列挙順、依存クラスの実行結果が一致した。

**✅ 比較済み** ディレクトリのストリームを開くたびに `Locale.getDefault()` を読み、対象リリースの [Rust の照合処理](../src/java/collation.rs) で一覧を並べる。Java 8・11・17・21・25 で米国英語からスウェーデン語に切り替え、同一 URL の再オープン、`ClassLoader` と `Class` 経由の読み取り、開いたままのストリームを確認した。改行を含むファイル名も一つの名前として扱う。一覧の文字コードは UTF-8 としている。

**✅ 実装・計測済み** 同一の子要素一覧は Wasm 内の格納領域を共有し、各 URL と開いたストリームは独立させた。120 個の連番ファイルを含むディレクトリを使った Java 25 の比較では、Wasm は 2,192,588 B から 2,188,964 B に縮小した。末尾のスラッシュの有無にかかわらず出力は OpenJDK と一致した。

Java 25 を基準とし、Java 8・11・17・21 も対象にする。クラスファイルのバージョン、定数プール、属性、スタックマップ、例外テーブルを読み、検証済みの JVM 命令を WasmGC に下げる。クラスの同一性には定義ローダーを含め、委譲、リンク時エラー、初期化の順序、`invokedynamic`、反射によるアクセスを保つ。ライブラリをまたぐインライン化や到達不能コードの除去は、その前提が実行時にも成立する箇所に適用する。Spring のプロキシなど実行時に生成・取得されるクラスにも、検証と実行を行う汎用経路を用意する。JVM 互換モードはクラスファイルの型名を保持する。Servlet の `javax.servlet` 移行は配備時の設定として扱う。[JVMS §4 クラスファイル形式](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html) · [JVMS §5 ロード・リンク・初期化](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html)

標準 SDK の全実装はランタイムが提供する設計とする。標準ライブラリはヘッドレス OpenJDK を互換性の基準とし、公開 API のクラス名、メソッド記述子、Java から観測できる動作をリリースごとに揃える。数値・文字列・コレクションなどの処理は Rust で実装し、アプリと同じ Wasm 側に組み込める処理はそこで実行する。ファイル、ネットワーク、WASI HTTP 0.2、Servlet コンテナなどの外部機能は、Wasmtime を組み込んだ Rust ランタイムから提供する。JNI ライブラリのバイナリ互換性は、ホストの OS・CPU と JNI 呼び出し境界を含めて個別に検証する。検証には OpenJDK との差分テストと、同じ JAR・WAR を Wasmtime 上で動かす試験を用いる。[JNI 仕様](https://docs.oracle.com/en/java/javase/25/docs/specs/jni/)

`java.se` が集約する標準モジュールを互換性の対象とする。

**✅ プレビュー API の集計を更新** 各リリースでプレビュー扱いの API は原則として移植・互換性保証の対象外とする。正式化された API は対象に戻す。`java.lang.foreign` は Java 21 ではプレビュー、Java 22 以降は正式 API のため Java 25 では実装対象に含める。関連する `FileChannel.map` のオーバーロードも対象とする。[宣言の集計](../tests/JavaSeDeclarations.java) では JDK のプレビュー注釈を型・メソッド・フィールドごとに確認する。言語機能のプレビュー設定、既存の実験的な実装とモジュール記述子は変更しない。

**✅ ヒープ上のバイト列を Java 25 で比較済み** [比較テスト](../tests/compare-foreign-segment.sh)で `MemorySegment.ofArray(byte[])`、スライス、読み取り専用ビュー、重なるコピー、`asOverlappingSlice`、`Scope` の同一性と等価性、`mismatch`、`JAVA_BYTE` による読み書き、`ByteBuffer` との共有、範囲外の例外を確認した。`--profiles` で Java 8・11・17・21 では対象クラスを公開しないことを確認できる。

**✅ プリミティブ値レイアウトとバッファ共有を Java 25 で比較済み** [レイアウトの比較](../tests/fixtures/ForeignLayoutProbe.java)で 8 種類のプリミティブ型についてバイト順、整列条件、オフセット・インデックス指定の読み書き、配列への取り出しを確認した。[範囲指定](../tests/fixtures/ForeignRangeProbe.java)の `mismatch` と `asSlice`、[ヒープ上の ByteBuffer](../tests/fixtures/ForeignBufferProbe.java) の位置・残量と読み取り専用ビューにも対応した。両プローブでは範囲外・整列違反・読み取り専用・スコープ終了・別スレッドからのアクセスなどの例外メッセージも比較した。ヒープ配列の識別子は同じ配列の `toString()` と照合してから正規化する。例外の型と判定順を比較した。[残課題「外部メモリと関数呼び出し」](#todo-foreign)。

**✅ アリーナの寿命を Java 25 で比較済み** [比較テスト](../tests/fixtures/ForeignArenaProbe.java)で `Arena.ofConfined`、`ofShared`、`ofAuto`、`global` の動作を検査した。直接領域は WasmGC 配列と仮想アドレスで実装する。クローズ時に共有スコープを無効化し、参照がなくなった領域の回収は WasmGC に委ねる。スライスとバッファのほか、直接バッファから派生した型付きビューのアクセスと転送にもスコープ検査が及ぶ。

**✅ 自動アリーナの回収処理を OpenJDK 25 と比較済み** `Arena.ofAuto()` のスコープに対して、最初の解放処理を登録するときに共通の `Cleaner` を使う。[回収の比較](../tests/fixtures/ForeignAutoCleanupProbe.java)では、派生バッファを保持している間の生存、自分のアリーナで確保した領域を含む `reinterpret` のコールバックの逆順実行、途中の実行時例外後の継続、グローバルアリーナの除外を確認した。実行時期は GC に依存する。コールバック自身がアリーナを強参照すると回収されない。

**✅ 直接バッファと共有メモリを Java 25 で比較済み** [バッファの比較](../tests/fixtures/ForeignBufferProbe.java)で `ByteBuffer.allocateDirect`、スライス、読み取り専用ビューから `MemorySegment` へ変換したときの共有と相対アドレス、別スレッドやクローズ後のアクセス拒否を確認した。[HTTP の比較](../tests/compare-http-arena-buffers.sh)で共有アリーナ上の直接バッファを送信元とし、同期送信後の変更が次の非同期送信に反映されることを確認した。

**✅ SegmentAllocator のプリミティブ値と配列を Java 25 で比較済み** [比較テスト](../tests/fixtures/ForeignAllocateFromProbe.java)で `allocateFrom` の 14 オーバーロードを検証した。独自アロケーターから受け取った領域の長さと整列条件も検査する。

**✅ 終端付き文字列の読み書きを Java 25 で比較済み** [文字列の比較](../tests/fixtures/ForeignStringProbe.java)で `MemorySegment.getString`、`setString` と `SegmentAllocator.allocateFrom` の 9 文字コードを確認した。終端不足の例外と書き込み済みの内容、埋め込み NUL、不正なオフセットと未対応の文字コードも比較した。[HTTP の比較](../tests/compare-http-arena-buffers.sh)では UTF-8 の終端を除いた読み取り専用ビューを送信する。

**✅ 名前付きレイアウトを OpenJDK 25 と比較済み** [8 種の値レイアウト](../tests/fixtures/ForeignValueNameProbe.java)で名前・整列・バイト順・等価性と `scale` の境界値を確認した。[パディング](../tests/fixtures/ForeignPaddingProbe.java)と[配列レイアウト](../tests/fixtures/ForeignSequenceProbe.java)では、名前の変更、入れ子の配列の `flatten` と `reshape`、空の配列や不正な次元を検証した。[アーカイブの比較](../tests/fixtures/ForeignArchiveProbe.java)では、通常の JAR と Spring Boot の実行可能 JAR・WAR で名前付きレイアウトからリソースの長さとレコード位置を求めた。

**✅ 構造体・共用体とパスを OpenJDK 25 と比較済み** [グループの比較](../tests/fixtures/ForeignGroupProbe.java)では、メンバー一覧の不変性、パディング、整列、サイズの桁あふれ、個数指定の確保を検証した。[パスの比較](../tests/fixtures/ForeignPathProbe.java)では `PathElement` の全 6 ファクトリと、入れ子の配列・構造体・共用体での `byteOffset` と `select` を確認した。[`VarHandle` の比較](../tests/fixtures/ForeignVarHandleProbe.java)では `dereferenceElement()` を境にパスを分割し、仮想アドレスをたどる。参照前後の配列添字、ビッグエンディアンのアドレス、2 段の参照を通した `getAndAdd`、不正な参照元と閉じた領域の例外を照合した。[残課題「外部メモリと関数呼び出し」](#todo-foreign)。

**✅ レイアウトのメソッドハンドルを OpenJDK 25 と比較済み** [ハンドルの比較](../tests/fixtures/ForeignHandlesProbe.java)で `scaleHandle`、`byteOffsetHandle`、`sliceHandle` の型と呼び出し結果を照合した。正負のステップ、入れ子の添字、経路配列の変更、桁あふれ、整列と境界の検査順、引数の束縛と型変換を検証した。動的な添字の上限はオフセットで 125 個、スライスで 124 個となることも確認した。[アーカイブの比較](../tests/fixtures/ForeignArchiveProbe.java)では JAR、Spring Boot JAR・WAR、マルチリリース JAR の同梱データをハンドルで読み、各フィールドの位置と値を確認した。

**✅ 関数記述子を OpenJDK 25 と比較済み** [FunctionDescriptor の比較](../tests/fixtures/ForeignDescriptorProbe.java)では引数の挿入・追加、戻り値の変更と削除、レイアウトの不変性、パディングの拒否を確認した。`toMethodType()` は構造体・共用体・配列を `MemorySegment` に変換し、引数が 255 スロットを超えた場合は変換時に例外を送出する。[アーカイブの比較](../tests/fixtures/ForeignArchiveProbe.java)では変換した型で `findVirtual` を実行し、Java メソッドの `invokeExact` とインターフェース経由での呼び出しを照合した。[残課題「外部メモリと関数呼び出し」](#todo-foreign)。

**✅ マルチリリース JAR と Java バージョンの切り替えを比較済み** [比較スクリプト](../tests/compare-foreign-archives.sh)の `--multi-release` で同じバイナリリソースを [Java 8 用の実装](../tests/fixtures/foreign-base/ForeignArchiveProbe.java)と [Java 25 用の実装](../tests/fixtures/ForeignArchiveProbe.java)から読み取った。OpenJDK 8・11・17・21 ではストリーム、25 ではレイアウトを使う。各 JVM での実行結果が、元の JAR を移動した後の Wasm 実行結果と一致した。

**✅ 領域の切り出しと一括コピーを Java 25 で比較済み** [割り当ての比較](../tests/fixtures/ForeignSlicingProbe.java)で `slicingAllocator` と `prefixAllocator` の整列、領域の共有、失敗時の位置を確認した。後者は元のセグメント自体を返し、繰り返し呼び出した際の参照同一性も確認した。[配列の比較](../tests/fixtures/ForeignArrayCopyProbe.java)では 7 種のプリミティブ配列とセグメントの双方向コピーを確認した。`boolean[]` は OpenJDK 25 と同様に拒否する。[レイアウト指定のコピー](../tests/fixtures/ForeignLayoutCopyProbe.java)では同じ領域の開始位置・要素幅・件数・バイト順を変えた 3,072 通りの結果を集計して比較した。

**✅ アドレスレイアウトを OpenJDK 25 と比較済み** [アドレスの比較](../tests/fixtures/ForeignAddressProbe.java) で `MemorySegment.NULL`、`ofAddress`、`ADDRESS`、`ADDRESS_UNALIGNED`、両バイト順、添字・オフセットを指定した読み書き、`allocateFrom`、参照先のサイズと整列を検証した。アドレスを保存したスコープが WasmGC 配列への参照を保持する。アドレスから得たビューはグローバルスコープを返すが、javawc はアクセス時に元のアリーナの寿命も確認する。

**✅ メモリ領域の再解釈を OpenJDK 25 と比較済み** [再解釈の比較](../tests/fixtures/ForeignReinterpretProbe.java)で `MemorySegment.reinterpret` の 3 形式、読み取り専用ビュー、アリーナの切り替え、明示的なクローズ時のコールバック順序と抑制例外を確認した。[アーカイブ比較](../tests/fixtures/ForeignArchiveProbe.java)と[非同期 HTTP 送信](../tests/fixtures/HttpArenaBuffersProbe.java)では、借用したバッファだけを無効化し、元のバッファを引き続き使えることを確認した。

**✅ レイアウト単位の走査を OpenJDK 25 と比較済み** [要素の比較](../tests/fixtures/ForeignElementsProbe.java)で `MemorySegment.spliterator` と `elements` の分割、サイズ推定、変更の共有、コールバック失敗時の走査位置と整列制約を検証した。[アーカイブの比較](../tests/fixtures/ForeignArchiveProbe.java)では構造体ごとのストリーム集計を個別のレコード読み取りと照合した。[HTTP の比較](../tests/fixtures/HttpArenaBuffersProbe.java)では UTF-8 の文字がバッファ境界をまたぐ 4 バイト単位のビューで非同期送信を検証した。

**✅ 未マップ領域の例外を OpenJDK 25 と比較済み** [未マップ領域の比較](../tests/fixtures/ForeignUnmappedProbe.java)で `isMapped` と `isLoaded`、`load`、`unload`、`force` の挙動を確認した。閉じたアリーナを含む 9 ケースで後者 4 メソッドの例外型とメッセージが一致した。

**✅ ファイルマッピングを OpenJDK 25 と比較済み** [比較テスト](../tests/compare-foreign-mapping.sh)で `FileChannel.map(mode, position, size, arena)` の読み取り専用、共有書き込み、プライベートの各モードを確認した。出力 73 行と最終ファイルの全バイトが一致した。明示的なクローズと自動アリーナの回収でファイル領域を解放する。自動アリーナではマッピング後に登録したコールバックから解放前に内容を読めることも確認した。1 領域の上限は `Integer.MAX_VALUE` バイト。

**✅ 型付きビューの変換を OpenJDK 25 と比較済み** [バッファの比較](../tests/fixtures/ForeignBufferProbe.java)で、ヒープと直接バッファから作った char、short、int、long、float、double ビューを `MemorySegment.ofBuffer` に渡した。マップされたバッファの型付きビューでは領域とスコープを共有し、`isMapped()` は false を返す。

**✅ プリミティブ配列の直接共有を OpenJDK 25 と比較済み** [配列の比較](../tests/fixtures/ForeignPrimitiveProbe.java)と[バッファの比較](../tests/fixtures/ForeignBufferProbe.java)で、byte、char、short、int、float、long、double の各配列と `MemorySegment` の間で変更が反映されることを確認した。スライスの整列、バイト順、NaN のビット保持、文字列の読み書きも検証した。同じ配列内のコピーは方向、開始位置、長さ、バイト順を変えた 960 通りで照合した。`asByteBuffer` はバイト以外の配列を使う領域に対して OpenJDK と同じく `UnsupportedOperationException` を送出する。

**仮想アドレスの扱い** 通常のアドレス読み込みでは保存元のスコープに登録した領域を参照する。`reinterpret` で数値から領域を復元できるのは、明示的に閉じるアリーナとグローバルアリーナの有効な割り当てに限る。[残課題「外部メモリと関数呼び出し」](#todo-foreign)。

**✅ バイナリリソースの読み取りを 3 形式で比較済み** [アーカイブ比較](../tests/compare-foreign-archives.sh)に Spring Boot ローダー JAR を渡し、通常 JAR、実行可能 fat JAR、実行可能 WAR を OpenJDK 25 と比較した。後者 2 形式では、別の JAR に格納したデコーダーとデータを読み込む。変換元のアーカイブを移動した上で Wasmtime を起動し、クラス初期化、インターフェース呼び出し、整列制約のないビッグエンディアンの整数読み取り、元バッファへの書き込み、範囲外例外を確認した。さらにアリーナへのコピー、読み書きと解放後のアクセス拒否を比較した。

**[Applet と AWT のブラウザー表示](#applet-と-swing-および-awt-の対象範囲)** は、`java.awt` の完全実装および `java.applet`（`AccessibleApplet` を含む）を WebSocket 経由の HTML＋Canvas ハイブリッド方式で提供する方針で進める。Swing およびブラウザー表示専用・デスクトップ操作を伴う AWT はヘッドレス向けの API 件数と未対応宣言の一覧から除外し、ヘッドレス実行時の `java.desktop` の動作はヘッドレス OpenJDK と比較する。標準 API の `javax.xml` などはパッケージ名を保持する。DOM の解析には fastxml を用い、Jakarta Servlet と Jakarta EE Core Profile 11 はランタイム提供の対象とする。JSON Processing の構文解析・出力には sonic-rs を用い、既定の移行設定では、提供する全 Jakarta API と配備物内の追加の `jakarta.*` 型を `javax.*` からも参照できるようにする。[Java SE のモジュール構成](https://docs.oracle.com/en/java/javase/25/docs/api/java.se/module-summary.html)

**✅ ZIP ストリームの文字変換エラーとコメントの書き込み時点を比較済み** `bash tests/compare-zip-stream-charset.sh` で OpenJDK 8・11・17・21・25 と照合した。入力名の不正なバイト列、Java 25 の `ZipException` と原因例外、出力時に文字コードで表せない名前・コメント、孤立サロゲート、`closeEntry()` 後に変更したコメントを `finish()` で書き込む動作を検査した。`bash tests/compare-jar-output.sh 8 25` で JAR 出力と生成した実行可能 JAR の起動も確認した。

**✅ ZipFile の文字コード指定を実装・比較済み** `bash tests/compare-zip-charset.sh` で OpenJDK 8・11・17・21・25 と `Charset` を取る 3 種類のコンストラクターを比較した。ISO-8859-1 と Shift_JIS の各 ZIP に UTF-8 のエントリを混在させ、名前・コメント・内容、ディレクトリ検索、Java 8・11 の検索名のエンコード、null と不正なモードの例外を検査した。

**✅ 重複エントリを含むルート JAR の入力全体の一時コピーを削除。** [メモリ測定](../tests/measure-duplicate-class.sh) で同じ JAR に 64 MiB のプレフィックスを追加した際のピーク RSS 増加は、開発ビルドの単回測定で 60,876 KiB から 972 KiB に減少した。

**✅ ルート仮想 JAR の生成時にメモリ使用量を削減。** 4 MiB を超えると自動削除される一時ファイルに切り替え、通常のデータを 256 KiB 単位で取り込む。[測定スクリプト](../tests/measure-duplicate-class.sh) の `--payload` で 64 MiB の反復データを含む JAR を変換したところ、開発ビルドの単回測定でピーク RSS は通常版が 203,284 から 156,424 KiB、重複版が 205,092 から 158,028 KiB に減少した。[重複・署名付き JAR](../tests/compare-duplicate-class.sh)、[48 MiB のエントリの部分読み取り](../tests/measure-jar-range.sh)、[Spring Boot JAR と WAR](../tests/compare-boot-versions.sh) を OpenJDK 25 と比較済み。

**✅ ネストした ZIP の書き換えと読み出しのメモリ使用量を削減。** 展開した入力と書き換え結果はそれぞれ 4 MiB を超えると一時ファイルに移す。親 ZIP 内の範囲を直接読み込む。[Spring Boot 比較](../tests/compare-boot-versions.sh) の `--payload` でライブラリに 48 MiB のリソースを追加したところ、開発ビルドの単回測定でコンパイル時のピーク RSS は JAR が 315,968 から 261,800 KiB、WAR が 316,400 から 261,192 KiB に減少した。OpenJDK 25 と URL・JarFile 経由の CRC32 を照合した。依存 JAR の索引作成と連続したバイト列の取得には引き続き全体のバッファを使う。

**✅ 分割出力と ClassLoader のネストした JAR のコピーを削減。** 索引作成時に読み込んだ依存 JAR のバイト列を物理エントリ単位で再利用し、外側の署名を検証してから仮想化する。分割先をパスで特定できない場合は 64 KiB ずつ SHA-256 を計算する。[Spring Boot 比較](../tests/compare-boot-versions.sh) の `--split-payload` で 48 MiB のリソースを追加したとき、開発ビルドの単回測定でコンパイル時のピーク RSS は JAR が 263,384 から 216,152 KiB、WAR が 262,800 から 217,612 KiB に減少した。分割先のブロック数はそれぞれ 400 と 401 で変わらず、OpenJDK 25 と出力が一致した。`--signed` でネストした JAR のコメントだけを変更した場合の拒否も確認した。

**✅ [署名付き依存 JAR の重複クラス](../tests/compare-duplicate-class.sh) を OpenJDK 25 と比較済み。** `--signed` で同じ署名対象のクラスを2件列挙し、証明書の取得と各実装の呼び出しを確認した。先に格納したクラスだけを変更した場合に、javawc が実装の組み込みを拒否することも確認した。

**✅ [Spring Boot 内の重複エントリの選択](../tests/compare-resource-order.sh) を OpenJDK 17・21・25 と比較済み。** Spring Boot Loader 4.2.0 のネスト JAR と通常 JAR の両方で、同名クラスのメソッド実行、圧縮されたリソースの読み込み、ディレクトリの末尾スラッシュの有無、列挙順と件数を確認した。変換後は元のアーカイブを移動して Wasm を実行した。 JarURLConnection から取得した JarFile の名前検索、圧縮方式、同名の全項目を列挙した直後と列挙終了後の読み取りも照合した。ネスト JAR では保存した JarEntry は元の位置から、コピーは名前を再検索して読み取る。

**✅ [同名クラスを含む JAR の仮想化](../tests/compare-duplicate-class.sh) を OpenJDK 8・11・17・21・25 と比較済み。** アプリ本体と外部依存の両方で、通常のロードは最後のクラスを選択し、列挙では各宣言を保持する。元の JAR を移動してから、別々のローダーで各仮想クラスを定義し、それぞれのメソッドの実行結果を照合した。

**✅ [ZIP・JAR 内の同名エントリ](../tests/compare-duplicate-jar.sh) を OpenJDK 8・11・17・21・25 と比較済み。** `ZipFile`、`JarFile` と埋め込み JAR の `JarURLConnection` で `size()`、列挙順、メタデータ、ストリーム、名前検索を照合した。クラスパス上の2つの JAR に同じ名前を置き、リソースの探索順も確認した。

**✅ ZIP・JAR のストリーム列挙を実装・比較済み** `bash tests/compare-archive-streams.sh` で OpenJDK 8・11・17・21・25 と `ZipFile.stream()`、`JarFile.stream()` の順序とクローズ時の動作を比較した。11 以降では `JarFile.versionedStream()` の論理名、実際の格納名、内容、重複排除も比較した。解決できない論理名は Java 11 では null 要素になり、17 以降では除外される。

**✅ 読み取り時の圧縮と書き込み時の展開を実装・比較済み** `bash tests/compare-zip-filters.sh` で OpenJDK 8・11・17・21・25 と `DeflaterInputStream`、`InflaterOutputStream` の圧縮データを相互に交換し、元のデータとの一致を確認した。分割入出力、空入力、skip、EOF、辞書不足、データ破損、外部から渡した圧縮器と展開器の再利用、終了処理の例外も比較した。

**✅ ZIP チェックサムとストリームを実装・比較済み** `bash tests/compare-runtime.sh --checksums` で OpenJDK 8・11・17・21・25 と `Adler32`、`CRC32`、`CheckedInputStream`、`CheckedOutputStream` の結果を照合した。部分読み込み、EOF、skip、書き込み失敗時を含む。11 以降では `CRC32C`、独自 `Checksum` の既定メソッド、スライス・読み取り専用・ダイレクトバッファの位置と更新範囲も比較し、8 では `CRC32C` を公開しないことを確認した。

**✅ ZIP の FileTime 入出力を実装・比較済み** `bash tests/compare-zip-times.sh` を OpenJDK 8・11・17・21・25 ごとに実行し、同一 JAR で作成した ZIP を両方向に交換して `ZipInputStream` と `ZipFile` で比較した。更新・アクセス・作成日時の取得と設定、手動の拡張データ、1980 年より前の日時、2038 年以降の Java 8 の符号なし Unix 秒と Java 11 以降の NTFS 形式を UTC で確認した。

**✅ ZIP のローカル日時を実装・比較済み** `bash tests/compare-zip-times.sh --local` で OpenJDK 11・17・21・25 と ZIP を相互に読み込んだ。`ZipEntry.setTimeLocal` と `getTimeLocal`、ニューヨークの夏時間開始時の欠落と終了時の重複、東京への既定タイムゾーン変更、1979・1980・2107・2108 年の境界を確認した。Java 8 では両メソッドを公開しない。

**✅ ZIP・JAR エントリのコピーを実装・比較済み** `bash tests/compare-runtime.sh --zip-entry` で OpenJDK 8・11・17・21・25 と各ターゲットの Wasm を照合した。`ZipEntry` と `JarEntry` のコピーコンストラクターでの拡張データ共有、`clone()` での配列複製と派生型の保持、Java 25 の中央ディレクトリヘッダー長の境界値と設定失敗時の状態を確認した。

**✅ `java.util.jar.JarOutputStream` を実装・比較済み** [出力処理](../src/wasm/bytecode/zip_reader/archive_output/jar_output.rs) は Manifest 付きと通常のコンストラクター、最初のエントリの JAR 識別子と既存の拡張フィールドの保持に対応。`bash tests/compare-jar-output.sh 8 11 17 21 25` で各設定の出力を OpenJDK 25 の JarFile、ZipInputStream、JarInputStream で読み、参照 JVM の出力と照合した。さらに javawc 上で生成した実行可能 JAR を OpenJDK と javawc で起動し、内包したリソースの読み取りを確認した。仮想クラスの仕様に合わせ、再配布するクラスの実体は .bin リソースとして入力した。

### Jakarta EE 11 の追加実装対象

Core Profile に加えて次の 8 仕様を対象とする。既存の `javax.*` 読み替え設定を適用し、旧パッケージでコンパイルされた WAR も比較する。

- <a id="scope-validation"></a>[Jakarta Validation 3.1](https://jakarta.ee/specifications/bean-validation/3.1/) は `ValidatorFactory` と `Validator` をランタイムから提供する。配備時に制約と検証対象を索引化する。標準制約、コンテナ要素、`@Valid`、グループ、違反パスの照合から始め、アプリ独自の `ConstraintValidator`、EL によるメッセージ補間、実行可能要素の検証に広げる。参照 JVM では Hibernate Validator を使う。
  - ✅ [Validation SPI](../tests/compare-validation-spi.sh) は 3/3 型・14/14 メソッドの宣言が一致した。カスタムリゾルバー、直接指定、サービス定義による選択を OpenJDK と比較した。[プロパティの読み取りとカスケードの制御](../tests/fixtures/ValidationTraversalProbe.java) は Hibernate Validator と比較した。プログラムから渡すマッピングストリームの組み込み検証器への適用は未対応。
  - ✅ [標準制約の宣言](../src/wasm/bytecode/annotation/jakarta/validation.rs) は 22 種類と繰り返し指定のコンテナ、`Pattern.Flag` をランタイムに登録した。[制約の比較](../tests/fixtures/ValidationConstraintProbe.java) は Jakarta Validation API 3.1.1 を参照し、Java 17・21・25 で要素の型と既定値、適用対象、保持期間、繰り返し指定、`@Valid`、`@GroupSequence`、`@ConvertGroup` を照合した。ゲストの JAR に API クラスを同梱しない。
  - ✅ [独自制約の比較](../tests/fixtures/ValidationCustomProbe.java) は Java 17・21・25 でアプリ実装の `ConstraintValidator` の直接呼び出し、既定の `initialize`、`@SupportedValidationTarget`、`@OverridesAttribute`、`@ValidateOnExecution` を照合した。[独自制約の自動実行](../tests/fixtures/ValidationLinkedProbe.java) では宣言型からの検証器選択、属性の既定値、`initialize`、検証コンテキスト、時計の取得、既定違反の抑止と複数のメッセージの追加を同じ 3 版で照合した。
  - ✅ [組み込み検証器](../src/wasm/bytecode/bean_validation.rs) は外部プロバイダー登録がないときに `Validation.buildDefaultValidatorFactory()` から取得する。ビルド時にフィールドと getter の制約を収集し、`validate`、`validateProperty`、`validateValue` でグループと継承関係を照合する。[Hibernate Validator 9.1.6.Final との比較](../tests/compare-validation-beans.sh) で標準制約 22 種類の代表例、違反値、プロパティパス、英語メッセージ、引数エラーを Java 17・21・25 で照合した。[関連 Bean の比較](../tests/fixtures/ValidationCascadeProbe.java) は単一 Bean への `@Valid`、経路ごとの循環検出、`@ConvertGroup`、単独指定の `@GroupSequence` を対象とする。
  - ✅ [コンテナ要素](../tests/fixtures/ValidationContainerProbe.java) は Java 17・21・25 で Hibernate Validator 9.1.6.Final と比較した。型引数の制約、入れ子のリスト、マップのキーと値、集合、配列の関連 Bean、`Optional` とプリミティブ用の 3 種、明示的な値の取り出しと抑止を含む。パスの各ノードで種類、添字、キー、コンテナ型、型引数の位置を照合した。
  - ✅ [違反例外](../tests/fixtures/ValidationViolationProbe.java) は Java 17・21・25 で `ConstraintViolationException` の両コンストラクター、入力の反復順で作るメッセージ、集合のコピー、空集合と null の違いを照合した。
  - ✅ [合成制約](../tests/fixtures/ValidationCompositionProbe.java) の属性上書き・単一違反報告、[クラス制約と独自の違反パス](../tests/fixtures/ValidationPathProbe.java)、[既定グループ順序の再定義](../tests/fixtures/ValidationDefaultSequenceProbe.java) を Hibernate Validator 9.1.6.Final と Java 17・21・25 で比較した。
  - ✅ [文字列の数値制約](../tests/fixtures/ValidationNumericTextProbe.java) は `CharSequence` の境界値・符号・桁数を `BigDecimal` で判定する。[違反の重複排除](../tests/fixtures/ValidationViolationProbe.java) と [違反からの制約情報の取得](../tests/fixtures/ValidationDescriptorProbe.java) も Java 17・21・25 で比較した。標準制約は Rust 側で判定するためプロバイダー固有の検証器クラス一覧は比較対象外。
  - ✅ [Bean とプロパティの制約情報](../tests/fixtures/ValidationBeanInfoProbe.java) は Java 17・21・25 で継承、フィールドと getter の統合、型引数の階層、カスケード、グループ変換を照合した。検証対象のインスタンスや getter の実行は不要。独自の違反メッセージでは実行時に指定したテンプレート内の単純な属性参照も展開する。
  - ✅ [基本メッセージバンドル](../tests/fixtures/ValidationMessagesProbe.java) はアプリ直下の `ValidationMessages.properties` と宣言時のテンプレートをビルド時に照合する。Java 17・21・25 で日本語、Unicode エスケープ、標準キーの上書き、キーの入れ子、属性値、未知のキー、元のテンプレートの保持を比較した。
  - ✅ [制約の検索](../tests/fixtures/ValidationFinderProbe.java) は宣言箇所、継承範囲、グループ継承、既定順序の再定義、検索条件の上書きを Java 17・21・25 で照合した。親子の同名フィールドに同一制約を宣言したときの `LOCAL_ELEMENT` は Hibernate Validator 9.1.6.Final の9回の実行で0件が7回、1件が2回だった。このケースのみ方針確認中。診断時は比較プログラムに引数を一つ渡す。
  - ✅ [実行可能要素の制約情報](../tests/fixtures/ValidationExecutableInfoProbe.java) はコンストラクター、getter、オーバーロード、引数、戻り値、コンテナ要素を対象に、引数名の記録の有無を変えて Java 17・21・25 で比較した。[引数名と検証器の生成](../tests/fixtures/ValidationProviderProbe.java) は検証器の新規生成と生成失敗時の原因例外も比較した。[型情報](../tests/fixtures/ValidationGenericProbe.java) はリフレクションで照合した。
  - ✅ [メソッドとコンストラクターの明示的な検証](../tests/fixtures/ValidationExecutableProbe.java) は `Validator.forExecutables()` の4メソッドで引数、引数全体、戻り値を検証する。Java 17・21・25 で `-parameters` の有無を変え、オーバーロード、グループ順序、関連 Bean、型引数、引数番号を指定した違反、ルートと末端の Bean、元の引数・戻り値を比較した。検証時に対象のメソッドやコンストラクターは呼び出さない。
  - [グループ順序の混在](../tests/fixtures/ValidationMixedGroupsProbe.java) は一部のステップが重なる複数の順序を要求すると参照実装でも結果が揺れる。評価順の方針を確認中。
  - ✅ [引数の型検査](../tests/fixtures/ValidationArgumentProbe.java) はプリミティブ型の拡大変換と、個々の制約が受け取るラッパー型を区別する。[継承したメソッド](../tests/fixtures/ValidationOverrideProbe.java) は同じ引数型の宣言をまとめ、引数名と戻り値の制約を検証とメタデータの両方で引き継ぐ。Java 17・21・25 で比較した。
  - ✅ [不正なオーバーライド](../tests/fixtures/ValidationOverrideErrorProbe.java) では通常のメソッドとジェネリックなメソッドで引数制約の追加・変更と同一制約の再宣言を区別し、並列インターフェースの競合、戻り値のカスケード重複を検出する。[複数の検証対象](../tests/fixtures/ValidationTargetProbe.java) は明示指定、引数なし、戻り値なし、曖昧な宣言の例外を比較した。[検証器からの例外](../tests/fixtures/ValidationCallbackProbe.java) は初期化失敗後の再試行と原因例外も照合した。いずれも Java 17・21・25 で一致した。
  - ✅ [メールアドレス](../tests/fixtures/ValidationEmailProbe.java) は `@Email` の共通判定を一つにまとめ、個々の制約の追加パターンと分離した。Java 17・21・25 で国際化ドメイン名、`IDN.toASCII` 適用後の長さ、IPv4・IPv6 のリテラルを照合した。角括弧内の IPv4 は参照実装と同じく 255 を超える 3 桁の成分も受け付ける。
  - ✅ [ロケール別メッセージ](../tests/fixtures/ValidationLocaleProbe.java) はファクトリー作成時の既定ロケールで基本・言語・地域別のプロパティを選択する。Java 17・21・25 で、動的なテンプレートのキー解決、未定義キーの保持、制約の属性値の展開、作成後の既定ロケール変更を比較した。
  - ✅ [文字体系別の候補選択](../tests/fixtures/ValidationScriptProbe.java) は既存の `ResourceBundle` と同じ候補を使い、地域・文字体系・両者の組み合わせの順に設定を重ねる。17 種類の言語タグを Java 17・21・25 と比較した。地域を省略する 2 例は別 JVM で照合し、[前の地域が残るキャッシュの挙動](ISSUES_OpenJDK.md#bundle-script-parent) は再現しない。
  - 判断保留。同じ制約と型で引数全体と戻り値を検証すると、Hibernate Validator 9.1.6.Final では先に検証した対象で結果が変わるケースがある。
  - ✅ [独自の値抽出器](../tests/fixtures/ValidationExtractorProbe.java) はサービス登録と [ValidatorContext ごとの登録](../tests/fixtures/ValidationContextProbe.java) に対応。サービス実装は抽象クラスを経てインターフェースから継承した型情報も解決する。抽出ごとに制約を評価し、添字・キー・ノード名を違反パスに反映する。[暗黙・明示の展開](../tests/fixtures/ValidationUnwrapProbe.java) は `@UnwrapByDefault` と `Unwrapping.Unwrap`・`Skip` を扱う。
  - ✅ [ClockProvider](../tests/fixtures/ValidationClockProbe.java) は検証器ごとに設定を保持し、時刻制約と独自の制約から同じ時計を参照する。固定時計で Java 17・21・25 と比較した。
  - ✅ [検証メッセージの式](../tests/fixtures/ValidationInterpolationProbe.java) はリテラルとリソースの解決後にビルド時に分解する。制約属性、検証値、null 判定、整数比較による分岐、エスケープを Java 17・21・25 と比較した。検証値に含まれる式は再評価しない。
  - ✅ [ジェネリックなメソッドのオーバーライド](../tests/fixtures/ValidationBridgeProbe.java) は javac のブリッジメソッドから転送先を特定する。型消去前後の引数型で同じ制約を検索でき、同名の別のオーバーロードと区別する。Java 17・21・25 で `-parameters` の有無を比較した。
  - ✅ [ブリッジを生成しない継承](../tests/fixtures/ValidationInheritedProbe.java) は宣言元の型消去後の引数型・戻り値型を維持する。型変数に上限がない場合は `Object`、`T extends CharSequence` は `CharSequence` として扱う。Java 17・21・25 で制約情報、引数検査、違反パスを比較した。
  - ✅ [検証メッセージの書式指定](../tests/fixtures/ValidationFormatProbe.java) は `formatter.format` の書式文字列と引数をビルド時に解析し、ファクトリー作成時のロケールで `String.format` を呼び出す。Java 17・21・25 で米国・ドイツの桁区切りと小数点、ゼロ埋め、属性値、null、引数不足での原文保持を照合した。
  - ✅ [検証値のプロパティ参照](../tests/fixtures/ValidationPropertyProbe.java) は公開 getter をビルド時に解決し、検証時にはオーバーライドを反映する。Java 17・21・25 で親の getter、`isReady`、`getURL`、整数、ネストした参照、途中と末尾の null、再検証時の呼び出し回数を比較した。
  - 判断保留。[親クラスへ転送するブリッジ](../tests/fixtures/ValidationForwardProbe.java) は Hibernate Validator 9.1.6.Final で戻り値の制約が 2 件にまとまる。別 JVM で起動引数を 0・1・2・3・17 として検証前に `System.identityHashCode` を呼ぶ回数を変えると、Java 17 では引数の `getElementClass()` が `String` と `Object` の間で変わった。Java 21・25 は全て `Object`。型の選択が決まるまで通常の比較対象から外す。
  - ✅ [検証メッセージの複合式](../tests/fixtures/ValidationExpressionProbe.java) は getter の結果を型付きで比較や書式引数に渡す。文字列の `empty`、真偽値・整数・文字列の判定、論理積・論理和の短絡評価、入れ子の三項演算子に対応する。整数の加減算・乗算・単項負号・剰余を展開し、整数の定数部分はリンク時に計算する。Java 17・21・25 で桁あふれ、負数、null を含むメッセージと getter の実行順を比較した。
  - ✅ [除算と剰余](../tests/fixtures/ValidationArithmeticProbe.java) は `/` と `div` を倍精度で計算し、`%` と `mod` はオペランドに応じて整数と浮動小数点を使い分ける。整数のゼロ除算では該当式の原文を保持する。Java 17・21・25 で NaN、無限大、符号付きゼロ、動的な除数、指数表記を比較した。
  - ✅ [式の計算結果](../tests/fixtures/ValidationCalculationProbe.java) を条件の比較や `formatter.format` の引数に渡す。Java 17・21・25 で計算順序、短絡評価、getter の呼び出し順を比較した。
  - ✅ EL の [実行時の型に固有の getter](../tests/fixtures/ValidationDynamicPropertyProbe.java) は、宣言型だけで解決できない場合にクラスパスから候補を抽出して型ごとに呼び分ける。Java 17・21・25 でオーバーライド、該当する getter がない場合、null の扱いを比較した。
  - ✅ [固定キーと添字](../tests/fixtures/ValidationIndexedPropertyProbe.java) で Map、List、配列をたどる。型が消去されたコンテナの入れ子、アノテーション属性を使う添字、Integer と Long のキーを区別する。Java 17・21・25 で参照型配列の共変性と関連 Bean の検証も比較した。
  - ✅ [任意精度の演算](../tests/fixtures/ValidationBigNumberProbe.java) は演算子ごとに型を選び、BigDecimal の等価判定ではスケールも比較する。[プロパティ同士の比較](../tests/fixtures/ValidationComparisonProbe.java) では getter を左から順に一度ずつ評価し、null とゼロを区別する。Java 17・21・25 で21桁の整数、倍精度との混合演算、数値と文字列の比較16組を照合した。
  - ✅ [検証設定の XML](../tests/fixtures/ValidationXmlProbe.java) は `META-INF/validation.xml` をビルド時に解析する。`BootstrapConfiguration` で宣言内容を取得し、ファクトリーに補間器、制約検証器ファクトリー、引数名プロバイダー、時計、値抽出器を登録する。プログラムによる設定を優先する。`ignoreXmlConfiguration()` は設定の適用だけを停止する。Java 17・21・25 で [不正な設定](../tests/fixtures/ValidationXmlErrorProbe.java) と XML がない場合の既定値を含めて比較した。
  - ✅ [XML の制約マッピング](../tests/fixtures/ValidationMappingProbe.java) はクラスパスの宣言をビルド時に型検査し、検証とメタデータ取得に同じ制約を使う。XML の適用はファクトリー単位で切り替える。Java 17・21・25 でフィールド、getter、アノテーションの上書き、子 Bean、[存在しないフィールドの指定](../tests/fixtures/ValidationMappingErrorProbe.java) を比較した。
  - ✅ [メソッドとコンストラクター](../tests/fixtures/ValidationMappingMethodsProbe.java)、[コンテナ要素と既定グループ順序](../tests/fixtures/ValidationMappingContainerProbe.java)、[独自制約](../tests/fixtures/ValidationMappingCustomProbe.java)は Java 17・21・25 で比較した。[REST の検証](../tests/compare-rest-validation.sh) は XML だけで指定した引数と戻り値、アノテーションの無効化を含む 57 ケースを通常の Wasm と WASI HTTP で Jersey と比較した。
  - ✅ [検証器の XML 定義](../tests/fixtures/ValidationMappingDefinitionProbe.java) は独自制約で既定の検証器に追加し、`include-existing-validators="false"` で標準・独自制約の検証器を置き換える。適用するファクトリーと XML を無視するファクトリーで制約情報と検証器のキャッシュを分離する。Java 17・21・25 で合成制約、引数、戻り値、同じ型の検証器の重複、[制約型の不一致](../tests/fixtures/ValidationMappingMismatchProbe.java) を比較した。
  - ✅ [独自検証器の型引数](../tests/fixtures/ValidationValidatorTypeProbe.java) は親クラスとインターフェイスの `Signature` をたどり、`ConstraintValidator<A,T>` の対象型を解決する。Java 17・21・25 で多段継承、型引数の順序の入れ替え、プリミティブのラッパー、無関係な `isValid` のオーバーロードを比較した。
  - 判断保留。Hibernate Validator 9.1.6.Final は XML の `<getter>` に対する `validateReturnValue` で戻り値をレシーバーにして getter を呼ぶため、String を渡すと `IllegalArgumentException` になる。この挙動を再現するかは確認中。
  - ✅ [XML の指定クラスの生成失敗](../tests/fixtures/ValidationXmlConstructorProbe.java) は、プログラムで上書きする場合も XML に指定したクラスを生成し、生成時の例外を原因として保持する。Java 17・21・25 で補間器のコンストラクターが例外を投げたときの呼び出し回数と原因を比較した。クラス未検出時のメッセージに参照実装のクラスローダー識別値は含めない。
  - ✅ [既定の検証実装の設定](../tests/fixtures/ValidationConfigurationProbe.java) は `Validation.byDefaultProvider().configure()` で時計と抽出器を登録できる。抽出器は `ValidatorContext`、`Configuration`、サービス登録の順に優先する。Java 17・21・25 でファクトリー間の分離、時計の上書きと解除、重複登録の例外と例外後の状態を比較した。
  - ✅ [引数名の設定](../tests/fixtures/ValidationNamesProbe.java) は `Configuration` と `ValidatorContext` の `parameterNameProvider` を実装した。メソッド・コンストラクターのメタデータ、通常の引数・ネストした Bean・リスト要素・複数引数の制約の違反パスで使用する。Java 17・21・25 で `-parameters` の有無と設定の上書き・解除を比較した。
  - ✅ [独自の制約検証器ファクトリー](../tests/fixtures/ValidationFactoryProbe.java) は `Configuration` と `ValidatorContext` の `constraintValidatorFactory` からアプリの検証器を生成する。初期化済みの検証器は `ValidatorFactory` ごとに保持し、生成元、制約、検証対象型、検証器クラスを区別する。Java 17・21・25 で引数なしコンストラクターを持たない実装、同じ制約での再利用、異なるファクトリーの分離、二重 close、生成結果が null の場合を比較した。組み込み制約は従来どおり直接評価する。Hibernate Validator 9.1.6.Final は独自ファクトリーに `@NotNull` と `@Min` の内部検証器クラスも渡して生成・解放するため、この差の扱いは確認中。
  - ✅ [EL の空判定](../tests/fixtures/ValidationEmptyProbe.java) は実行時の型に応じて文字列、コレクション、Map、参照型配列を扱う。長さ 0 のプリミティブ配列は空と判定しない。Java 17・21・25 で、宣言型が Object の場合と getter の戻り値も比較した。
  - ✅ [EL の文字列連結](../tests/fixtures/ValidationConcatProbe.java) は `+=` をビルド時に分解し、算術演算を連結より優先する。Java 17・21・25 で null の空文字列化、三項式の評価順、値に含まれる式の非再評価を比較した。
  - ✅ [メッセージ補間](../tests/fixtures/ValidationInterpolatorProbe.java) はファクトリーと検証器ごとの `MessageInterpolator` に元のテンプレート、制約情報、値を渡す。[既定処理への委譲](../tests/fixtures/ValidationDelegateProbe.java) では宣言時の式を再利用し、明示したロケールでアプリのバンドルを選択する。実行時に変更したテンプレートの一般的な EL 評価は未対応。Java 17・21・25 で独自処理、既定処理への委譲、例外の原因、不要な getter の非実行を比較した。
  - 判断保留。[プロパティへのアクセス制御](../tests/fixtures/ValidationTraversalProbe.java) は Hibernate Validator 9.1.6.Final で getter に制約が 2 つあると 2 回呼び出す。`validateProperty` では指定外の `@Valid` にも到達可否とカスケード可否を問い合わせる。副作用と最適化の扱いを確認中。
  - ✅ [既定サービスの同一性](../tests/fixtures/ValidationServiceIdentity.java) は時計をランタイム内で共有し、引数名プロバイダーと制約検証器ファクトリーは同じ `Configuration` から生成したファクトリーの間で共有する。Java 17・21・25 で参照比較した。
  - ✅ [CDI の既定 Bean](../tests/compare-servlet-validation.sh) はアプリに該当する Bean がない場合に `ValidatorFactory` と `Validator` をデプロイ単位で共有する。Weld と Hibernate Validator を参照し、通常の Wasm と WASI HTTP で注入、遅延取得、アプリの producer の優先を確認した。`BeanManager` と `createInstance()` からの検索、`@Any` と既定の修飾子の区別も両出力で比較した。暗黙の `@Default` は後続の明示的な選択で置き換えられる。
  - ✅ [CDI メソッドの自動検証](../tests/fixtures/ServletValidationMethodProbe.java) は対象となる署名だけをリンク時に選ぶ。引数違反なら本体を実行せず、戻り値違反なら実行後に `ConstraintViolationException` を送出する。既定・`ALL`・`NONE`・`enabled="false"` で呼び出し回数、getter の明示指定、継承、オーバーロード、違反パスを Weld と Hibernate Validator に照合した。
  - ✅ [CDI コンストラクター](../tests/fixtures/ServletValidationConstructorProbe.java) では注入対象の引数と生成された Bean を検証する。引数違反では本体を実行せず、生成後の関連 Bean の違反では戻り値とプロパティのパスを返す。OpenJDK 25・Weld 6.0.3.Final・Hibernate Validator 9.1.6.Final を参照し、優先度 4800 の前後のインターセプター、宣言元の実行設定、メソッドとコンストラクターの呼び出し回数を通常の Wasm と WASI HTTP で比較した。4設定の計8件が一致した。例外の文面に引数値を含めるかは確認中。
  - ✅ [REST の自動検証](../tests/compare-rest-validation.sh) はリソースと変換済み引数の違反を呼び出し前に 400、戻り値の違反を出力前に 500 とする。制約のある経路だけに検証処理を生成する。親クラスのフィールド・引数・戻り値、インターフェイスの多段継承、ジェネリックなメソッドの制約も検出する。Jersey と26ケースを比較し、通常の Wasm と WASI HTTP の両方でステータス、成功時の応答、呼び出し回数を確認した。
  - ✅ [REST の実行時検証設定](../src/wasm/http/servlet/binary_annotations/rest/constraints.rs) ではクラスとメソッドの `@ValidateOnExecution` をビルド時に解釈する。継承のないリソースを Jersey 4.0.0 で比較し、メソッドでの指定を優先した。XML の既定種別が NONE なら注釈で有効にできる。`enabled="false"` の場合は実行時検証を無効にしてリソースの Bean 検証を維持する。上記26ケースを含む通常設定33ケースと XML 設定別18ケースを通常の Wasm と WASI HTTP で比較し、計102件が一致した。親クラスと複数のインターフェイスを持つリソースで単一の指定が重複と判定される事例は方針確認中。
  - 残課題は `Configuration` の追加設定（標準制約の既定検証器を残したままの XML による追加、プロバイダー固有の設定など）、EL の実行時に型が決まる数値の演算、CDI の実行時検証の互換性、REST の `@ValidateOnExecution` の継承・例外マッピング。
  - **提供元の選択を確認中**　API クラスはランタイムを優先する。WAR 内に別の検証実装のサービス登録があるときの既定実装の選択は、外部実装の依存ライブラリを Wasm に残す範囲にも影響する。現状はサービス登録を検出すると初期化時に `ValidationException` を送出する。
- <a id="scope-jstl"></a>[Jakarta Standard Tag Library 3.0](https://jakarta.ee/specifications/tags/3.0/) は [JSP の事前変換](#scope-jsp) と統合する。新旧のタグライブラリ URI を認識し、Core・Functions・Formatting、続いて XML・SQL を扱う。EL 式とタグを配備時に解析し、リクエスト時に値を評価する。参照 JVM と出力、スコープ、エスケープ、ロケールを比較する。
- [JSTL 3.0](#scope-jstl) の実装完了後に Jakarta Expression Language 6.0（`jakarta.el`）の公開 API を実装する。Jakarta Pages 4.0 の事前変換と式の解析・型変換・スコープ解決を共通化する。JSP、JSTL、アプリ内の定数式文字列は可能な限りビルド時に解析し、定数だけで結果が決まる部分を畳み込み、残りを直接評価するコードへ展開する。式の引数が動的な場合、実行時の `ELContext`、独自の `ELResolver` やマッパーが意味を変える場合は、実行時の解決を維持する。遅延式の評価時点、短絡評価、例外、書き込み先、評価回数を参照実装と比較する。
- Jakarta Transactions 2.0 はトランザクション境界、伝播、ロールバックと CDI の連携を対象とする。Java SE の `javax.transaction.xa` を維持する。
- Jakarta WebSocket 2.2 はクライアント・サーバー双方のエンドポイントとメッセージ配送を対象とする。
- Jakarta XML Binding 4.0 は注釈と XML の相互変換を対象とする。
  - ✅ `jakarta.xml.bind` と旧 `javax.xml.bind` で、注釈、要素、変換アダプターの直接呼び出し、DOM ハンドラー、例外、検証イベント、データ型変換を[比較](../tests/compare-jaxb.sh)。
  - ✅ クラス指定の `JAXBContext` から StAX を利用し、スカラー型のフィールドを属性、子要素、テキストとして読み書きする。名前空間、順序、部分木の読み取り、未登録のルートの拒否を GlassFish JAXB 4.0.9 と比較。
  - ✅ 子要素の型を再帰的にたどり、ルート注釈のない子も読み書きする。共有参照、循環時の `MarshalException`、名前空間を含む多階層の XML を両接頭辞で比較。
  - ✅ `List<T>`、`ArrayList<T>`、`Collection<T>` の要素型をフィールドの署名から取得する。繰り返し要素、名前空間付きの `@XmlElementWrapper`、空と欠落の違い、既存リストの再利用を両接頭辞で比較。
  - ✅ フィールドの `@XmlJavaTypeAdapter` を読み書きに適用する。アプリ独自の変換、標準アダプター、リストの各項目、`setAdapter` と `getAdapter` を両接頭辞で比較。
  - ✅ フィールド、パッケージ、型の優先順でアダプターを選択する。親クラスを介した型引数の解決とリスト全体の変換を[両接頭辞で比較](../tests/fixtures/jaxbrules/JaxbRulesProbe.java)。
  - ✅ JavaBeans の getter と setter を型で対応付ける。継承、オーバーライド、オーバーロード、注釈、getter のみの可変リストを[両接頭辞で比較](../tests/fixtures/JaxbPropertyProbe.java)。
  - ✅ `@XmlElements` と `@XmlElement(type = ...)` で具象型を選択する。親子クラス、文字列、整数が混在するリストと、名前空間で区別する同名の要素を[両接頭辞で比較](../tests/fixtures/JaxbChoiceProbe.java)。
  - ✅ `@XmlSeeAlso` で参照する型を登録し、`@XmlType` の名前と名前空間で `xsi:type` を解決する。抽象型、型指定の読み込み、コンテキスト単位の登録範囲を[両接頭辞で比較](../tests/fixtures/JaxbSubtypeProbe.java)。
  - ✅ `package-info.class` の `@XmlSchema`、`@XmlAccessorType`、`@XmlAccessorOrder` を反映する。要素と属性の名前空間、明示的な上書き、出力順を[両接頭辞で比較](../tests/fixtures/jaxbschema/JaxbSchemaProbe.java)。
  - ✅ `JAXBElement` でルート名を指定し、注釈のない Bean、派生型、文字列、null 値を出力する。文字・バイトストリームに基づく `StreamSource` の読み込みを[両接頭辞で比較](../tests/fixtures/JaxbWrappedProbe.java)。
  - ✅ `JAXB.marshal` と `JAXB.unmarshal` のストリームおよび JAXP 入出力に対応。注釈のないクラスの名前推定、明示したルート名、例外の原因を[両接頭辞で比較](../tests/fixtures/JaxbFacadeProbe.java)。
  - ✅ `JAXB` の File・URL・URI・文字列による入出力、`Marshaller` の File 出力、`Unmarshaller` の File・URL 入力を実装。マウントしたファイルと独自 URL ハンドラーで[両接頭辞を比較](../tests/fixtures/JaxbLocationProbe.java)。
  - ✅ SAX の `InputSource`、`SAXSource`、`StreamSource` の文字・バイト入力、符号化指定と system ID からの読み込みを[両接頭辞で比較](../tests/fixtures/JaxbSourceProbe.java)。[ローカル HTTP 比較](../tests/fixtures/JaxbHttpProbe.java)でも、URL と各ソースからの GET、XML をバイト列に変換して HttpClient で送る POST が一致した。
  - ✅ `jakarta.xml.bind.attachment` の 2 型・9 宣言、Marshaller と Unmarshaller の添付ハンドラー設定を実装。[コールバック](../tests/fixtures/JaxbAttachmentProbe.java)と [MTOM](../tests/fixtures/JaxbMtomProbe.java)を両接頭辞で比較した。`byte[]` の XOP 参照、MIME 型、インライン指定、コールバックが null を返す場合の Base64 出力を確認。MIME の配送と CID 解決はアプリ側で担う。
  - ✅ `jakarta.xml.bind.helpers` の抽象クラスからアプリ側のオーバーライドを呼び出し、既定の検証イベント処理を実装。`jakarta.xml.bind.util` の [JAXBSource と JAXBResult](../tests/fixtures/JaxbUtilProbe.java) を SAX に接続。XML はメモリ上に保持する。
  - ✅ JAXB のコンテキストパス、リスナー、対応モデルからの XSD 生成を両接頭辞で比較。[DOM Binder](../tests/fixtures/JaxbBinderProbe.java) はルートの関連付けと更新結果を両接頭辞で比較済み。ネストした関連付けと複数名前空間の型参照は未完。
  - 残作業に型引数のないコレクション、ワイルドカード、集合、`@XmlSchema.xmlns` による接頭辞の指定、別々のクラスで宣言された getter と setter の対応付け、スキーマ検証、SwA 参照の自動変換がある。
- [Jakarta Authentication 3.1](https://jakarta.ee/specifications/authentication/3.1/) は `jakarta.security.auth.message` と配下のパッケージを対象とし、コールバック、認証モジュールの登録と Servlet のリクエスト・レスポンス処理を接続する。旧名は `javax.security.auth.message`。Java SE の JAAS と併用する。

**✅ Jakarta Transactions のローカル処理を確認済み。** [TransactionProbe](../tests/fixtures/TransactionProbe.java) で JNDI からの取得、中断と再開、同期コールバック、単一 XA リソースの一相コミットとロールバックを確認した。処理中のステータス、終了処理の失敗、XA のロールバックコード、ヒューリスティックな決定と `forget`、同期コールバックへの最終状態の通知も検証した。再実行は `tools/low-load bash tests/check-transaction.sh`。複数リソースの二相コミット、障害復旧、`@Transactional` の自動適用は未対応。

**✅ Jakarta WebSocket のクライアント設定とプロバイダー検索を比較済み。** [JakartaWebSocketProbe](../tests/fixtures/JakartaWebSocketProbe.java) で終了コード、終了理由の UTF-8 長、例外、送信結果、サービスプロバイダーの有無を比較した。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh --websocket`。接続にはアプリ側のプロバイダーが必要。

**✅ Jakarta WebSocket のサーバー設定を比較済み。** [WebSocketServerProbe](../tests/fixtures/WebSocketServerProbe.java) で注釈、ヘッダー定数、設定ビルダーを比較し、javawc の既定設定で旧 `javax.websocket.server` 名、サブプロトコルと拡張の交渉、エンドポイント生成を確認した。再実行は `tools/low-load bash tests/compare-websocket-server.sh`。HTTP Upgrade とフレーム配送は未対応。

**✅ Authentication のファクトリ選択とアプリ実装への委譲を比較済み。** [比較アプリ](../tests/fixtures/JakartaAuthFactoryProbe.java) で `AuthConfigFactory.setFactory`、`Security` の `authconfigprovider.factory`、設定解除後の再生成、クラス未検出と型違いを比較した。アプリが提供するファクトリで登録・検索・解除、登録情報取得とリスナー通知も確認した。配備物内の実装とクラス ID が一致するときは同じ Wasm 内で呼び出す。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh`。引数なしコンストラクターの最適化後の測定結果は[コンストラクターの絞り込み](#no-arg-constructors)を参照。

**✅ アプリが直接呼び出す Authentication モジュールを比較済み。** [比較アプリ](../tests/fixtures/JakartaAuthModuleProbe.java) でクライアント・サーバーの初期化、インターフェイス経由の呼び出しと既定メソッド、5 種類の `AuthStatus`、`AuthException` の原因と `LoginException` での捕捉を OpenJDK と照合した。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh`。Servlet コンテナ標準のファクトリと認証モジュールの自動呼び出しは未実装。

**✅ Authentication のメッセージ保護方針と鍵・証明書のコールバックを比較済み。** [比較アプリ](../tests/fixtures/JakartaMessagePolicyProbe.java) で `MessagePolicy` と `TargetPolicy` の配列の複製、実行時の配列型、null・空配列、必須引数の例外を照合した。秘密鍵の別名・発行者とシリアル番号・鍵識別子・ダイジェスト、証明書チェーン、共通鍵、トラストストアの受け渡しを確認した。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh`。

**✅ Authentication のコールバックと一部注釈を比較済み。** [比較アプリ](../tests/fixtures/JakartaExtensionsProbe.java) で呼び出し元・グループ・パスワード検証の各コールバック、JAAS の Subject の同一性、パスワード配列の複製と消去、`@Transactional`・`@XmlRootElement`・`@OnMessage` の既定値を照合した。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh`。Servlet からの認証モジュールの自動呼び出し、トランザクション管理、XML バインディング、WebSocket 通信は未実装。

Jakarta Security（`jakarta.security.enterprise`）、Activation、Mail、Persistence、Concurrency は今回の追加対象から外す。既存の Servlet 認証と Java SE のセキュリティ機能は維持する。

### Jakarta EE Core Profile 11

[Jakarta EE Core Profile 11 の必須仕様](https://jakarta.ee/specifications/coreprofile/11/jakarta-coreprofile-spec-11.0) を対象とする。[最低 Java バージョンは 17](https://jakarta.ee/specifications/coreprofile/11/) で、Java 17・21・25 で比較する。Java 8・11 の既存のアーカイブ対応は維持する。API JAR は参照 JVM とテストの javac だけに渡し、アプリの JAR・WAR に含めずに実行できるようにする。

| 仕様 | 実装範囲と残作業 |
|---|---|
| Annotations 3.0 | 型とメタデータ、Web コンポーネントの生成・破棄コールバックを実装。[残課題「CDI の依存解決とライフサイクル」](#todo-cdi) |
| Dependency Injection 2.0 | `jakarta.inject` のアノテーションと `Provider<T>` を提供。Servlet からの依存解決を一部実装。Provider 注入と独自修飾子に一部対応。実型が確定したジェネリック型に対応。ワイルドカードによる実装候補の選択に一部対応。Servlet に注入する依存先の生成と破棄に一部対応。 |
| CDI 4.1 Lite | 修飾子、除外指定、代替 Bean、ステレオタイプ、`@Dependent`、`@ApplicationScoped`、`@RequestScoped`、`@SessionScoped` に一部対応。[残課題「CDI の依存解決とライフサイクル」](#todo-cdi) |
| Interceptors 2.2 | CDI と連携してバインディング、優先順、呼び出しチェーンを実装する。 |
| JSON Processing 2.1 | ✅ 公開宣言の照合を完了。sonic-rs を使う実装の動作検証は継続中。 |
| JSON Binding 3.0 | 同じ JSON 基盤で Java オブジェクトとの相互変換、カスタム変換、設定に対応する。 |
| [RESTful Web Services 4.0](https://jakarta.ee/specifications/restful-ws/4.0/) | `jakarta.ws.rs.*` と旧 `javax.ws.rs.*` を対象とする。リソースとプロバイダーの探索、経路選択、引数変換、メディア型の交渉、フィルター、例外と応答の変換、JSON-P 連携、WASI HTTP 経由のサーバーとクライアントを実装する。 |

**✅ REST 4.0 の公開インターフェイス 66 型を登録。** [比較テスト](../tests/compare-rest-interfaces.sh) で両接頭辞の型情報とコールバック、Jakarta 版のヘッダー照合、マルチパート、SSE、アプリが指定した RuntimeDelegate への委譲を確認した。コンテナと拡張パッケージの公開宣言は一致した。組み込みクライアント、プロバイダー自動検出、UriBuilder、Response の生成、SSE の接続開始、終了フックなどは残作業。

**✅ REST 4.0 の注釈と列挙型を比較済み。** [比較アプリ](../tests/fixtures/JakartaRestProbe.java) でパス、引数、メディア型の既定値、`@Produces`・`@Consumes` の継承と `@Path` の非継承、標準と独自の HTTP メソッド、プロバイダーの実行環境指定を OpenJDK 25 と照合した。旧名 `javax.ws.rs.Path` も同じ型に解決する。再実行は `tools/low-load bash tests/compare-jakarta-extensions.sh --rest`。REST の 6 パッケージの公開宣言の一致件数は [README](../README.md#api-support) に掲載する。クライアントと SSE は未実装。

REST の互換性は [Jakarta REST 4.0 仕様](https://jakarta.ee/specifications/restful-ws/4.0/jakarta-restful-ws-spec-4.0.html) と HTTP の規定を基準に判断する。Jersey は OpenJDK 上で同じアプリケーションを比較するためのテスト用実装としてのみ使用する。実装固有の挙動は互換性の要件に含めない。

**✅ Tomcat のコンテキスト設定を一部実装・比較済み。** WAR 直下の `META-INF/context.xml` から `useRelativeRedirects`、セッション Cookie 設定、`Parameter` を読み込む。[比較テスト](../tests/compare-tomcat-context.sh) で、Tomcat 11 と javawc の HTTP/1.0・1.1 リダイレクト、Cookie の継続と無効化、web.xml との優先順位、設定ファイルなしの動作を確認した。[対応範囲](COMPATIBILITY.md#tomcat-context-settings)

**✅ WAR の REST リソースへの基本的な振り分けを比較済み。** [比較テスト](../tests/compare-rest.sh) では OpenJDK 25 上の Jersey 4.0.0 と、Jakarta 版の Wasm および WASI HTTP コンポーネント、旧 `javax.ws.rs` 版の Wasm で各 9 ケースを照合した。固定パスと末尾の変数、クエリ、ヘッダー、既定値、リクエストごとのインスタンス生成、200・204・404・405 の応答を確認。未対応の `@Provider` がある場合はフィルターを無視せず変換を止める。複数のアプリケーション、プロバイダー、独自の本文変換、CDI 連携、例外マッピングは残課題。[対応範囲](COMPATIBILITY.md#rest-resource-dispatch)

**✅ REST の複数パス変数を比較済み。** [WAR の比較](../tests/compare-rest.sh) に 9 ケースを追加した。クラスとメソッドで指定した変数をフィールドと引数へ割り当て、固定部分の多いパスを優先してからメディア型を選択する。変数の順序、空白を含む値、整数への変換失敗、区間の過不足を OpenJDK 25 と 3 形式で照合した。

**✅ REST パス変数の正規表現と区間内の埋め込みを実装。** [比較用 WAR](../tests/rest/Books.java) で桁数指定、選択、日付、区間をまたぐ値、固定文字と変数の混在を検証。Jakarta 版と旧 javax 版の Wasm、Jakarta 版 WASI HTTP コンポーネントの各形式で参照サーバーとの比較 139 件と独立した期待値の確認 29 件を実行した。数値と通常変数が競合する 1 件は Jersey 4.0.0 と結果が異なるため、明示パターン優先を独立して検査する。不正な式は変換時に拒否する。後方参照、先読み、後読みは未対応。

**✅ REST の本文と JSON-P を比較済み。** `tools/low-load bash tests/compare-rest.sh` で既存の経路を含む 22 ケースを Jakarta 版と旧 javax 版の Wasm、Jakarta 版 WASI HTTP コンポーネントで実行し、OpenJDK 25 上の Jersey と照合した。UTF-8 と ISO-8859-1、空の本文、32 KiB のバイナリ、`@Consumes` の複数指定・ワイルドカード・415 応答、`JsonObject`・`JsonArray`・`JsonStructure`・`JsonValue` の入出力を確認。本文引数の重複と未対応のプロバイダーは変換時に検出する。文字列とバイト配列はリクエスト本文全体をメモリに読み込む。

**✅ REST の応答メディア型の選択を比較済み。** [Rust の選択処理](../src/wasm/archive_runtime/rest_media.rs) は、複数の `Accept` ヘッダー、`@Produces` の候補、`q` と `qs`、ワイルドカードを評価する。選択できない場合はリソースを呼び出す前に 406 を返す。`tools/low-load bash tests/compare-rest.sh` で既存の経路を含む 44 ケースを 3 形式で照合した。`q=0` で拒否された表現は選択しない。メディア型のパラメーターを使う候補の絞り込みは未実装。

**✅ REST の同一パス・HTTP 動詞でのメソッド選択を比較済み。** `@Consumes` と `@Produces` が異なるメソッドをまとめてコンパイルする。リクエストの入力形式に合う候補がなければ 415、候補があっても応答形式が合わなければ 406 を返す。本文は選択したメソッドでのみ読み込む。[比較テスト](../tests/compare-rest.sh) で既存の経路を含む 56 ケースを OpenJDK 25 上の Jersey 4.0.0 と 3 形式で照合した。入力・出力の形式が同じで指定順や大文字・小文字だけが異なる重複登録を変換時に検出する。

**✅ REST の引数変換を比較済み。** パス、クエリ、ヘッダーからプリミティブ 8 型とラッパー型、列挙型、`UUID`、独自型に変換する。`@DefaultValue`、文字列コンストラクター、`valueOf` と `fromString` の選択、変換失敗時の 400 と 404 を確認した。[比較テスト](../tests/compare-rest.sh) で OpenJDK 25 上の Jersey 4.0.0 と Jakarta 版 Wasm、旧 `javax` 版 Wasm、WASI HTTP コンポーネントの各 90 ケースが一致した。変換方法のない引数型を含む 4 種類の WAR のコンパイル拒否も確認した。

**✅ REST のフォームと Cookie、空文字列と欠落値の区別、品質値 0 の除外を検証済み。** `@QueryParam` と `@FormParam` は同名でも別の値を取得する。URL エンコードされたフォーム、`@CookieParam`、既定値と型変換失敗の扱いを含め、[比較テスト](../tests/compare-rest.sh) の各 112 ケースが 3 形式で成功した。各形式のうち 84 件は OpenJDK 上の比較サーバーと照合し、28 件は期待値を直接指定した。未対応の WAR を変換時に拒否する 5 件も確認した。

**✅ REST のメソッドと引数の注釈継承を比較済み。** 同じ JVM 記述子の公開オーバーライドで、親クラス、インターフェイスの順に注釈を探索する。実装側のメソッドまたは引数に REST 注釈がある場合は継承しない。[比較テスト](../tests/compare-rest.sh) で Jakarta、旧 javax、WASI HTTP の各 120 件が成功した。各形式で OpenJDK と 92 件を照合し、28 件は期待値を直接確認した。変換を拒否する 5 件も確認した。

**✅ REST の継承メソッドとブリッジを比較済み。** 親の公開メソッドとインターフェイスのデフォルトメソッドを探索する。ジェネリクスと共変戻り値のブリッジをたどり、具象メソッドに経路を一度だけ登録する。[通常の比較](../tests/compare-rest.sh)は Jakarta、旧 javax、WASI HTTP の各 129 件（OpenJDK 照合 101 件、期待値指定 28 件）と変換拒否 5 件が成功。[Validation 比較](../tests/compare-rest-validation.sh) は通常の Wasm と WASI HTTP の各 59 件が一致し、ジェネリックな親の `@QueryParam` と `@NotNull` も確認した。

**✅ REST の `@BeanParam` 引数を比較済み。** 公開フィールドと setter に注入し、親クラス、入れ子、既定値、型変換に対応した。[通常の比較](../tests/compare-rest.sh) は Jakarta、旧 javax、WASI HTTP の各 137 件（OpenJDK 照合 109 件、期待値指定 28 件）が成功。循環参照とフォーム・本文の併用を含む変換拒否 7 件も確認した。[Validation 比較](../tests/compare-rest-validation.sh) は `@Valid` による Bean の検証を含め、通常の Wasm と WASI HTTP の各 62 件が一致した。

**✅ REST リソースと Bean のコンストラクター注入を比較済み。** パス、ヘッダー、入れ子の Bean、公開フィールドと setter、注入後の検証に対応した。[REST 比較](../tests/compare-rest.sh) は 3 形式の各 145 件と変換拒否 8 件、[Validation 比較](../tests/compare-rest-validation.sh) は 2 形式の各 64 件が成功した。

<a id="scope-cdi"></a>

**✅ Servlet のアプリケーション・リクエストスコープを比較済み** `bash tests/compare-servlet-cdi.sh` で直接注入と `Provider.get()` の状態共有、リクエスト間の分離、破棄時のカウンターを OpenJDK 上の Weld と照合した。javawc 側では非同期再ディスパッチ前後の状態も確認した。`jakarta`、`javax`、両者混在と通常 Wasm・WASI HTTP コンポーネントの全 6 組で一致。

<a id="scope-sessions"></a>

**✅ Servlet の HTTP セッションと `@SessionScoped` の連携を比較済み** `bash tests/compare-servlet-cdi.sh` で 2 クライアントから 6 回アクセスし、直接注入と Provider での状態共有、セッション間の分離、ID 変更後の継続、無効化・タイムアウト・停止時の破棄を確認した。Weld の BoundSessionContext で対応する生成と破棄を行い、上記 6 組で結果が一致した。Cookie の更新と期限切れ後の再発行は javawc 側で検査した。`bash tests/compare-servlet.sh --local-session` も通常 Wasm とコンポーネントで Tomcat と一致。セッションは単一配備内のメモリで管理する。[残課題「HTTP セッションの永続化と複製」](#todo-sessions)。

**✅ セッション Bean の直列化要件と一時的な引数の破棄を比較済み** `bash tests/compare-servlet-cdi.sh` で `Serializable` を実装しない Bean 本体と、直接注入する依存先（フィールド、コンストラクター引数、初期化メソッド引数）の計 4 ケースを Weld と javawc が拒否することを確認した。`transient` フィールド、通常スコープのプロキシ、Provider、`@TransientReference` 引数を含む WAR は全 6 組で一致し、コンストラクターと初期化メソッドの呼び出しごとに一時的な依存先が破棄された。検査対象はリンクした Bean と注入箇所で、実行時の全オブジェクトグラフは未検査。

**✅ CDI のスコープ継承と非アクティブ時の例外を比較済み** 同じ 6 組で親クラスの `@RequestScoped` の継承、子クラスの `@ApplicationScoped` による上書き、Servlet 破棄時の直接注入と `Provider.get()` からの呼び出しを Weld と比較した。`ContextNotActiveException` をその型と親の `ContextException` で捕捉できる。両クラスと `BusyConversationException`、`NonexistentConversationException` のコンストラクター数、親クラス、仮想 `.class` の取得も確認した。[残課題「CDI の依存解決とライフサイクル」](#todo-cdi)。

**✅ Servlet に注入した `@Dependent` の生成と破棄を比較済み** `bash tests/compare-servlet-cdi.sh` で、フィールド注入 1 個と各リクエストの `Provider.get()` による生成、Servlet・各依存先・コンストラクターへ注入した子の `@PreDestroy` の順序を OpenJDK 上の Weld SE 6.0.3.Final と照合した。新旧名前空間と通常 Wasm・WASI HTTP コンポーネントの全 4 組み合わせで一致した。同じ型の `@Singleton` と `@Dependent` の競合はコンパイル時に検出する。[残課題「CDI の依存解決とライフサイクル」](#todo-cdi)。

**✅ CDI の代替 Bean 選択を比較済み** `bash tests/compare-servlet-cdi.sh` でインターフェイスと具象クラスの Provider から同じ実装を選ぶこと、入れ子の `@Stereotype` による `@Alternative`・優先度・既定スコープ、クラスの `@Priority` による上書き、`@Typed` による公開型の制限を確認した。新旧名前空間と混在 WAR の通常 Wasm・WASI HTTP コンポーネント全 6 組で Weld と一致した。最高優先度の同点と無効な候補のみの 2 ケースは双方が拒否した。

**✅ CDI の具象デコレーターを比較済み** [比較テスト](../tests/compare-servlet-decorator.sh) で `jakarta.decorator` と `javax.decorator` の WAR を Weld SE 6.0.3.Final と比較し、コア Wasm と WASI HTTP の双方で応答が一致した。インターフェイスへの直接注入と `Provider`、修飾子・型引数、`@Priority` と `beans.xml` による順序、フィールド・コンストラクター・初期化メソッドへの `@Delegate` 注入を確認した。委譲先がない場合と複数の場合は拒否する。[残課題「CDI の依存解決とライフサイクル」](#todo-cdi)。

**✅ CDI の依存スコープのプロデューサーを比較済み** `bash tests/compare-servlet-cdi.sh` で参照型を返す `@Produces` の静的・インスタンスメソッドとフィールド、修飾子付き引数、ジェネリック型による候補選択、Provider からの再取得、生成元の状態共有と破棄を Weld と照合した。新旧名前空間と混在 WAR の通常 Wasm・WASI HTTP コンポーネント全 6 組で一致。候補重複と引数の解決失敗も双方が拒否した。

**✅ 通常スコープの生成物を比較済み** `bash tests/compare-servlet-cdi.sh` でアプリケーション・リクエスト・セッションごとの状態共有、修飾子で区別した同一インターフェイス、サブクラスの仮想呼び出し、通常スコープの null と直列化不能なセッション生成物の `IllegalProductException` を確認。新旧名前空間と混在 WAR の通常 Wasm・WASI HTTP コンポーネント全 6 組で Weld と一致。別途、生成元が `@ApplicationScoped` のときに Weld SE 6.0.3.Final ではリクエスト終了時に生成メソッドの依存引数の破棄を確認できなかった。javawc では [CDI 4.1 第 6.4.1 節](https://jakarta.ee/specifications/cdi/4.1/jakarta-cdi-spec-4.1.html) に従い生成物と一緒に破棄し、専用テストで確認した。

**✅ CDI の生成失敗時の解放を確認済み** `bash tests/compare-servlet-cdi-failure.sh` でコンストラクタ・`@PostConstruct`・生成メソッドが失敗した場合に、以前の `Provider.get()` の成功分を維持し、失敗分の依存先だけを解放することを確認。生成元・一時引数・通常引数の破棄処理も例外を投げる場合、元の生成例外を保持する。Weld SE 6.0.3.Final では失敗直後に依存先が残っていたため、即時解放は javawc 独自のテストで確認した。

**✅ Cookie の保存・解析・HTTP 送信を比較済み** [Cookie 比較](../tests/compare-http-cookies.sh)で Java 8・11・17・21・25 設定を OpenJDK 25 と比較した。ドメインと URI による検索、置換・削除・期限切れ、URI の参照同一性、ポート指定、日付と数値の解析を確認。Java 11 以上では `HttpClient` も比較し、25 では `--loopback` でリダイレクトと非同期送信の Cookie ヘッダーを検証した。旧式の有効期限に含まれる一部のタイムゾーン名には未対応。

**✅ [文字列とファイルの既定文字コード](../tests/compare-default-codec.sh) を OpenJDK 8・11・17・21・25 と比較済み。** UTF-8・ISO-8859-1・US-ASCII・UTF-16LE の計 20 ケースで、文字列の符号化と復号、バイト配列の部分範囲、分割したサロゲートペア、`FileReader`・`FileWriter` の読み書きを確認した。`Files.newBufferedReader`・`Files.newBufferedWriter` は UTF-8 のまま動作し、出力ファイルのバイト列も一致した。

**✅ [標準出力・標準エラーの文字コード](../tests/compare-console-encoding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 各 7 ケースで両ストリームのバイト列が一致。出力先別の設定、旧プロパティとの優先順位、未対応の名前、UTF-16 の BOM、サロゲートペアを分割した出力、通常の `PrintStream` の既定値、21・25 の `charset()` を確認した。

**✅ [起動時の文字コード](../tests/compare-startup-encoding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** UTF-8 ゲストで既定値、ISO-8859-1、COMPAT、未対応の名前、URL の符号化と復号の初回呼び出し順を変えた計 30 ケースが一致。`System.setProperties(null)` と `InputStreamReader` の既定文字コードも確認した。プロセスの文字ストリームは Java 17・25 設定で回帰確認済み。

**✅ [起動時のシステムプロパティ](../tests/compare-launcher-properties.sh) を OpenJDK 8・11・17・21・25 と比較済み。** JAR の直接起動と改名した Wasm の起動で、実行対象のパスを基準に `java.class.path`・`sun.java.command`・`sun.java.launcher` を確認した。空引数、空白、日本語、同名の `-D` オプション、`System.setProperties(null)` による再設定を含む。

**✅ JAR の変換前に Main-Class を検査。** `javawc-cli compile`（`--entry` を含み、`--main-class` と `--applet-class` は除く）と JAR を直接指定する `run` で、外側のマニフェストがない場合と `Main-Class` が未指定または空白だけの場合を拒否する。Rust の公開コンパイル API も通常の JAR と Spring Boot JAR に同じ検査を適用する。Spring Boot JAR の `Start-Class` だけでは起動できない。`inspect`、依存 JAR、WAR はこの制約の対象外。[変換前の検査](../tests/compare-main-manifest.sh)で Java 8・11・17・21・25 の各 8 件を確認した。拒否時の既存出力の保全に加え、前後に空白を含む `Main`・`demo.Main`・`demo/Main` の直接実行と変換済み Wasm の出力を OpenJDK と比較した。[初期化の比較](../tests/compare-init-chain.sh)で通常の JAR・WAR・Spring Boot JAR を OpenJDK 25 と照合した。

**✅ 独自システムローダーと起動エージェントの実行順を比較済み**　`JAVAWC_TEST_LOADER_AGENT=1` を指定し、[通常 JAR](../tests/compare-system-loader.sh) で OpenJDK 8・11・17・21・25、[Spring Boot の JAR と WAR](../tests/compare-system-loader-boot.sh) で OpenJDK 25 と比較。Java 8 はエージェントを起動しない。Java 11 以降はローダーの生成後にエージェントを初期化し、リソース検索、システムプロパティの変更、メインクラスの初期化とコンテキストローダーを確認した。

**✅ 実行可能 JAR の起動エージェントを比較済み** [起動比較](../tests/compare-launcher-agent.sh)で OpenJDK 21 と 25 に対して各 13 件を確認。外側のマニフェストの `Launcher-Agent-Class` に従い、通常の JAR と Spring Boot の JAR・WAR でアプリ初期化前に `agentmain` を実行する。エージェントの依存 JAR と配備物を移動した後の Wasm で、オーバーロード選択、クラスローダー境界、変換器の登録・解除、例外発生時の起動中止を確認した。エージェントの失敗時は出力・終了コード・例外の種類や原因を比較し、JVM 固有の診断と反射フレームは比較から除いた。変換器の呼び出し、クラスの再定義は未対応。

**✅ `Instrumentation.getObjectSize` を OpenJDK 11・17・21・25 と比較済み。** [SizeProbe](../tests/fixtures/agent-classes/SizeProbe.java) で配列、継承、例外、参照、コレクションを比較した。Java 11 では親クラス内の空き領域を子クラスに再利用せず、4 バイト境界から配置する。[AgentClassesProbe](../tests/fixtures/agent-classes/AgentClassesProbe.java) で別々のローダーが定義した同名クラスのサイズ、クラス初期化、元 JAR を移動した後の Wasm 単体の動作も確認した。再実行は `tools/low-load bash tests/compare-agent-classes.sh`。

**✅ 起動エージェントのクラス列挙を比較済み** [比較アプリ](../tests/compare-agent-classes.sh)で OpenJDK 21・25 と通常 JAR・Spring Boot fat JAR・実行可能 WAR の結果を照合した。`getAllLoadedClasses` と `getInitiatedClasses` について、初期化前のロード、親への委譲、配列、同じバイナリを別のローダーで定義した場合の区別を確認した。ゲストのクラスを配備物の寿命まで保持するため、アンロードや HotSpot 固有のクラス一覧は再現しない。

**✅ CDI のイベント通知を比較済み** `tests/compare-servlet-cdi-events.sh` で Weld と新旧の WAR を比較した。起動と終了、条件付き通知、優先順位、型引数、配列、修飾子、同期・非同期通知、例外を確認。ワーカーを起動できないホストでは既定の非同期通知を呼び出し元で実行する。トランザクションと連動する通知、継承したオブザーバーの探索は未対応。

**✅ JNDI の名前・属性・プロバイダーを比較済み** `tests/compare-jndi.sh` で `CompositeName`、`CompoundName` の構文と操作、`BasicAttribute`、`BasicAttributes` の操作を OpenJDK と比較した。初期コンテキスト、ファクトリー、イベント通知、LDAP の識別名と一部のコントロールも確認。ディレクトリの接続先はアプリ側のプロバイダーに委譲し、LDAP 通信はランタイムに組み込んでいない。

**✅ ヘッドレス印刷を比較済み** `tests/compare-print-values.sh` で文書と属性を OpenJDK と比較した。`tests/compare-ipp-job.sh` と `tests/compare-awt-print.sh` では模擬プリンターで WASI HTTP 経由の IPP 送信、ジョブ通知、ページの向きと画素を確認。`JAVAWC_IPP_URI` が未設定ならプリンターは 0 台。AWT は各ページを個別に PNG で送り、待機中のジョブは追跡しない。

**✅ 機器不要のサンプリング音声処理を比較済み** `tests/compare-headless-sound.sh` の音声ファイルと PCM のテストで、Java 8・11・17・21・25 向けに作成した各 JAR を OpenJDK 25 と javawc で比較した。ミキサー 0 件、ライン取得時の例外、WAV・AU・AIFF の読み書き、符号とバイト順の変換、フレーム途中の読み取りと `mark/reset` が一致。Java 25 では制御値の変更と範囲検査も確認。

**✅ G.711 と変換候補の列挙を比較済み** Java 8・11・17・21・25 向けの `SampledLawProbe` で A-law と μ-law の符号化は 16 ビット全値、復号は全 256 コードを両バイト順で処理し、OpenJDK 25 とファイルの全バイトが一致した。`SampledTargetsProbe` では組み込みプロバイダーの順序、重複、未指定値、独自の符号化名を確認。独自の変換プロバイダーの探索は未対応。

**✅ PCM のサンプル形式とチャンネル変換を比較済み** Java 8・11・17・21・25 向けの `SampledFloatProbe` で符号付き・符号なし整数の 8・16・24・32・64 ビットと浮動小数点の 32・64 ビットを両バイト順で相互変換し、24 形式の全 576 通りで OpenJDK 25 と出力バイト列が一致した。`SampledChannelsProbe` では入出力チャンネル数の 9 通りの組み合わせ、残量、フレーム単位のスキップ、マーク位置への復帰も確認した。

**✅ PCM のリサンプリングを比較済み** `SampledResampleProbe` で Java 8・11・17・21・25 向けの各 JAR を OpenJDK 25 と比較した。既定の線形補間で 44.1 kHz と 48 kHz、8 kHz と 16 kHz の双方向変換、符号なし 3 チャンネルからモノラルに変換しながら 32 kHz を 44.1 kHz にする処理を確認。512 フレームの境界をまたぐマークと復帰、スキップ、末尾のフレーム数も一致。補間方式の明示的な切り替えは未対応。

**✅ 音声機器のない環境で SoundClip と MIDI を比較済み** `tests/compare-headless-sound.sh` で OpenJDK 25 と同じ JAR を実行した。クリップの非再生状態、ソフトウェア MIDI デバイスの列挙、シンセサイザーの起動失敗、既定のレシーバー・トランスミッター・接続済みシーケンサーの取得失敗と例外メッセージ、メッセージ・トラック・演奏時間、MIDI ファイルの読み書きと出力バイト列を確認。物理デバイスの再生・録音は対象外。

**✅ 機器なしの MIDI 送受信口とストリーム読み込みを比較済み** [MidiPortsProbe](../tests/fixtures/MidiPortsProbe.java) と [MidiStreamProbe](../tests/fixtures/MidiStreamProbe.java) を OpenJDK 21・25 で比較し、javawc の Java 8・11・17・21・25 設定で OpenJDK 25 と出力が一致した。送受信口の所有元・接続・切断・一覧の変更可否、再オープン時の状態、同期モード、ストリームの読み込み失敗時に直前の曲が保持されることを確認。録音と実時間配信は未対応。

**✅ MIDI の位置指定と SoundFont 2 を比較済み** Java 8・11・17・21・25 向けの `MidiSequencerProbe` と `MidiBankProbe` を OpenJDK 25 と比較した。音声出力に接続しないシーケンサーでテンポ変更をまたぐ経過時間、ループ範囲、開閉時の状態を確認。ファイル・入力ストリーム・URL からの SF2 読み込み、通常楽器と打楽器の検索、レイヤー、16 ビット PCM サンプル、破損ヘッダーの例外も一致。音源全体をメモリに保持する。DLS、24 ビット拡張、音声合成、実時間での再生は未対応。

**✅ CDI の遅延解決を比較済み** `tests/compare-servlet-cdi-instance.sh` で `jakarta.enterprise` と `javax.enterprise` の WAR を Weld と比較した。`Instance<T>` の未解決・一意・曖昧の判定、例外、反復、クラス・型リテラル・修飾子による再選択、`@Nonbinding` を確認。CDI 4.1 では `Instance.Handle` の遅延生成、二重クローズ、`handlesStream()` も比較した。

**✅ CDI 4.1 の Bean 属性を比較済み** `tests/compare-servlet-cdi-metadata.sh` で `Instance.Handle.getBean()` の宣言クラス、スコープ、名前、代替 Bean、ステレオタイプ、修飾子と公開型を Weld と比較した。`@Typed`、継承した総称型、暗黙の `@Named` の名前解決、`@Nonbinding` 値の保持、属性参照時の生成数 0 を確認した。

**✅ CDI の注入点を比較済み** `tests/compare-servlet-cdi-points.sh` で `Bean.getInjectionPoints()` の所有 Bean、宣言メンバー、修飾子、型、引数位置、フィールドの注釈と transient フラグを Weld と比較した。継承した型変数を解決し、オーバーライドされた初期化メソッドを除外する。管理 Bean は 5 件、プロデューサーは 1 件、依存のない Bean は 0 件で、参照中に Bean を生成しない。

**✅ CDI の注釈付き型と宣言元を比較済み** `tests/compare-servlet-cdi-points.sh` で `Annotated.getTypeClosure()` と `AnnotatedMember.getDeclaringType()` を Weld と比較した。継承フィールドの宣言上の型変数と解決後の注入型を区別し、総称型の親クラス・インターフェース、void の型集合、非公開フィールドとコンストラクター、親子それぞれで宣言したメソッドを確認した。メンバー列挙はアプリケーションのクラス階層が対象で、合成メンバーを除く。

**✅ CDI の通常スコープの明示的な破棄を比較済み** `tests/compare-servlet-cdi-conversation.sh` でアプリケーション、リクエスト、セッション、会話の各スコープの `Instance.destroy()` を両名前空間で Weld と比較した。未使用時の遅延生成、同じプロキシ経由の再生成、依存 Bean の解放、プロデューサーの `@Disposes`、CDI 4.1 の `Handle.destroy()` と `close()` の重複防止を確認した。

**✅ CDI の会話スコープを比較済み** `tests/compare-servlet-cdi-conversation.sh` で `jakarta` と `javax` の WAR それぞれ14リクエストを Weld の会話コンテキストと比較した。開始前後の Bean の同一性、自動採番、別セッションの同一 ID、重複時の例外、クエリー・フォームでの再開、非同期再ディスパッチ前後の状態、伝播抑止、終了、存在しない ID、`@PreDestroy` を確認した。直列化できない会話 Bean と直接の依存先をコンパイル時に拒否することも確認した。状態はメモリ上に置き、アイドル期限は次のセッションアクセス時に判定する。

**✅ CDI のプロバイダー選択を比較済み** `tests/compare-cdi-spi.sh CdiProviderProbe` で Java 25 の両名前空間と Java 8 の `javax` について、`CDI` サブクラスからの `configuredProvider` と `discoveredProviders` の読み書き、優先順位、探索結果の変更禁止、キャッシュからの再選択と手動設定を OpenJDK と比較した。

<a id="no-arg-constructors"></a>
**✅ 引数なしの反射呼び出しを最適化し、Java 25 で比較済み。** `Class.newInstance()`、JAAS、Jakarta Authentication、JSON-P、Servlet の引数なし生成経路ではクラスの動的選択を保持し、必要な呼び出しコードを引数リストに応じて絞る。通常の反射呼び出しが追加された場合は引数付きも残す。`tools/low-load bash tests/compare-runtime.sh --archive-constructors` で不要なオーバーロードの除去と引数付き呼び出しの共存を確認し、`LoginProbe` と `tools/low-load bash tests/compare-jakarta-extensions.sh` でも出力を照合した。

[認証ファクトリ](../tests/fixtures/JakartaAuthFactoryProbe.java) の同一 JAR で Wasm は 39,729,040 バイトから 3,395,614 バイトに減った。最適化前に約 307 MB の AOT ファイルを観測した。最適化後に空の `JAVAWC_AOT_CACHE_DIR` で再実行したところ、生成された AOT は 1 ファイル、22,405,984 バイトだった。サイズは環境に依存する。

**✅ 引数付きコンストラクターの検索を Java 25 で比較済み。** `getConstructor` と `getDeclaredConstructor` の直前に同一基本ブロック内で新規作成され、全要素が型リテラルまたはプリミティブの `TYPE` で埋まる `Class[]` を認識する。クラスの選択が実行時まで未確定でも引数の順序と型で候補を絞る。[動的なクラス選択](../tests/fixtures/ArchiveConstructorOpenProbe.java) の Wasm は 39,772,115 バイトから 3,465,249 バイトに減った。`tools/low-load bash tests/compare-runtime.sh --archive-constructors` で[非公開コンストラクター、複数の引数、多次元配列、書き換えられた引数配列](../tests/fixtures/ArchiveConstructorParametersProbe.java)も確認した。外部から変更できる引数配列は通常の検索を維持する。

**✅ 配備形式と動的クラス定義をまたぐ比較済み。** `tools/low-load bash tests/compare-optional-plugins.sh` で通常の JAR、Spring Boot fat JAR、実行可能 WAR から依存 JAR のリソースを読み、取得した値をコンストラクターに渡した。元アーカイブを外してから Wasm を実行し OpenJDK と照合した。`--defined` では埋め込みリソースから `Lookup.defineClass` で追加したクラスの引数なし・文字列引数付きコンストラクターを比較した。

**✅ ローカル配列のクラス候補を使ったコンストラクターの絞り込みを Java 25 で比較済み。** `--archive-constructors` で [クラス名と文字列の混在](../tests/fixtures/ArchiveConstructorProbe.java)、[クラス配列の別名と初期化順](../tests/fixtures/ArchiveClassArrayProbe.java)、[呼び出し先での書き換え](../tests/fixtures/ArchiveConstructorOpenProbe.java) を確認した。最初の JAR の Wasm は今回の計測で 39,680,057 バイトから 2,862,115 バイトになった。先頭 2 本では無関係な Servlet リクエスト管理関数がリンクされないことも検査する。

**✅ モジュール指定のクラス検索を OpenJDK 11・17・21・25 と比較済み。** `tools/low-load bash tests/compare-runtime.sh --module-lookup` で[標準モジュールと文字列で指定した配列](../tests/fixtures/ModuleClassLookupProbe.java)、[独自 ClassLoader](../tests/fixtures/ModuleLoaderProbe.java) を確認した。クラス名ごとのロック取得、ロード済みクラスの再利用、`findClass(moduleName, name)` による定義、別モジュールのクラスの除外、例外時のロック解放、初期化の遅延が一致した。

**✅ [Class.forName のクラス名検査と独自ローダー](../tests/fixtures/LoaderNamesProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `tools/low-load bash tests/compare-runtime.sh --loader-names` で埋め込み NUL、配列記述子を含む修正 UTF-8 の 65,535 バイト境界、例外メッセージ、呼び出し回数、プリミティブ型を返した場合の拒否と `findLoadedClass` の結果を確認した。[配列と初期化](../tests/fixtures/ClassForNameProbe.java) と[クラスロードのロック](../tests/fixtures/ClassLoaderLockProbe.java) も同じ 5 版で一致した。

**✅ 通常の JAR からの動的なコンストラクター呼び出しを Java 25 で比較済み。** [比較用 JAR](../tests/fixtures/ArchiveConstructorProbe.java) では `Class.forName()` と `Class.newInstance()` でアプリのクラスと標準クラスを生成する。`--archive-constructors` で出力を照合した。CDI のリクエスト管理関数を [共通ランタイム](../src/runtime_cli/archive/request_context.rs) に移し、Java スレッドごとの状態、制御元の識別、HTTP リクエストの優先とインスタンスの取り出しを Wasmtime で検証した。

**✅ CDI コンテキストを比較済み** `tests/compare-cdi-spi.sh` でアプリ定義のコンテキスト、生成・解放、非アクティブ時の例外と宣言を確認した。`tests/compare-servlet-cdi-control.sh` で `RequestContextController` の所有権、再有効化、破棄、HTTP リクエスト中の動作を両名前空間で Weld と比較した。

**✅ CDI 4.1 のビルド時拡張 API の直接呼び出しを比較済み** `tests/compare-cdi-build.sh` で Java 11・17・21・25 の各5ケースを OpenJDK と比較した。アプリによる拡張クラスの探索、型情報、構成変更、`@Enhancement` の既定値、ビルドサービスの優先順位・登録・失敗時の例外を検証した。同じ配備物の CDI プロバイダーはクラス ID の一致を確認してローカルで呼び出す。

**✅ WAR の CDI 拡張によるクラス追加を比較済み** `tests/compare-servlet-cdi-discovery.sh` で OpenJDK 25 と Weld 6.0.3 を使い、拡張の登録あり・なしで各2回の HTTP 応答を比較した。サービス登録された拡張の `@Discovery` を優先順位順に実行する。探索対象外の JAR 内のクラスとスコープ注釈のないクラスを個別に追加し、同じ配備単位の未登録クラスは除外した。拡張はホスト機能を公開しない一時的な Wasmtime ストアで実行し、クラス名と CDI 用の注釈設定を引き継ぐ。

**✅ CDI のクラス単位の `@Enhancement` を比較済み** `tests/compare-servlet-cdi-discovery.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@Discovery` と同じ拡張インスタンスへのコールバック、型の完全一致、`withSubtypes` と `withAnnotations` の併用を比較した。`ClassConfig.addAnnotation(Class)` による修飾子の追加と `@ApplicationScoped` によるリクエスト間の状態保持を確認した。

**✅ CDI のメンバー単位の `@Enhancement` を比較済み** `tests/compare-servlet-cdi-discovery.sh` で OpenJDK 25 と Weld 6.0.3 を使い、フィールド上の注釈による対象クラスの選択、`FieldConfig` と `MethodConfig` の `info()`、コンストラクター名と判定、`ClassInfo`・`FieldInfo`・`MethodInfo` 引数の名前や修飾子を比較した。フィールドとオーバーロードされた2つの初期化メソッドに `@Inject` を追加し、注入結果と対象外メンバーの除外を HTTP で確認した。

**✅ CDI 拡張の Bean 登録を比較済み** `tests/compare-servlet-cdi-registration.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@Registration` の対象型、`@Typed` による除外、クラス・生成フィールド・生成メソッドの登録件数、名前、スコープ、宣言元、`@Validation` に保持した `BeanInfo` と HTTP 応答を比較した。登録だけを行う拡張がエラーを報告した場合も配備を拒否し、Wasm を出力しないことを確認した。コレクションを返す Bean 情報は未対応。

**✅ CDI の合成 Bean の登録と注入を比較済み** `tests/compare-servlet-cdi-synthesis.sh` で OpenJDK 25 と Weld 6.0.3 を使い、通常登録、`@Synthesis`、合成 Bean だけの再登録、検証の順序を確認した。生成時の `Instance.select()`、文字列パラメーターと既定値、修飾子付きの注入、従属スコープの別インスタンスとアプリケーションスコープの状態保持を2回の HTTP リクエストで比較した。Weld 6.0.3 はこのケースで `isSynthetic()` に false を返すため、javawc の true は別に検証した。

**✅ CDI の合成 Bean の破棄と型付きパラメーターを比較済み** `tests/compare-servlet-cdi-synthetic-disposal.sh` で OpenJDK 25 と Weld 6.0.3 を基準に、`createWith` と `disposeWith` の両方で String、boolean、int、long、double、Class の値を確認した。2回の HTTP リクエストで、`Instance.destroy()` による従属インスタンスの逆順破棄と、アプリケーションスコープのプロキシ経由の破棄が一致した。配列・列挙型・アノテーション・言語モデル・InvokerInfo のパラメーターは未対応。

**✅ CDI の合成オブザーバーの登録と同期配信を比較済み** `tests/compare-servlet-cdi-synthetic-observer.sh` で OpenJDK 25 と Weld 6.0.3 を基準に、合成後の再登録、`ObserverInfo` の宣言クラス・イベント型・優先順位・合成フラグ、通常のオブザーバーとの配信順、`Parameters`、イベントの実行時クラスと修飾子数を確認した。注入時と `Event.select()` の両方で修飾子を指定し、未指定時と合わせて HTTP 2回で比較した。

**✅ CDI のイベント注入箇所と合成オブザーバーの非同期配信を比較済み** `tests/compare-servlet-cdi-synthetic-observer.sh` で OpenJDK 25、Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。`EventMetadata.getInjectionPoint()` の Bean、フィールド名、コンストラクターの第1引数、初期化メソッドの第2引数を確認した。`Event.select()` と `fireAsync()` の両方で元の注入フィールドを保持する。非同期配信には `NotificationOptions.ofExecutor(Runnable::run)` を使用した。別スレッドでの実行は未検証。

**✅ 通常の CDI オブザーバーの EventMetadata を比較済み** `tests/compare-servlet-cdi-event-metadata.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。`@Observes` と `@ObservesAsync` で他の依存オブジェクトとともに注入し、修飾子、`Event.select()` 後の注入フィールド名、`Box<String>` と `Box<Integer>` の配信先と型引数を確認した。非同期配信には直接実行する Executor を使用した。

**✅ CDI イベントの継承に伴う型引数の復元を比較済み** `tests/compare-servlet-cdi-event-inheritance.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。多段継承、インターフェイスでの型引数の入れ替え、入れ子型、`Event<Object>` からの固定型引数の判定を検証した。同期配信と直接実行する Executor を使った `fireAsync()` で配信先と `EventMetadata.getType()` を確認した。宣言から確定できない型変数は復元しない。

**✅ CDI の Event.select(TypeLiteral) を比較済み** `tests/compare-servlet-cdi-event-selection.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。同じ `Event<Object>` から `Box<String>`、`Box<Integer>`、`Box<?>` を選択し、修飾子の追加、元の選択結果の保持、子クラスへの同期・非同期配信、`EventMetadata.getType()` を確認した。非同期配信では直接実行する Executor を使用した。

**✅ CDI の Instance.select(TypeLiteral) を比較済み** `tests/compare-servlet-cdi-instance-selection.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。複数段の継承で実装したインターフェイスとプロデューサーの戻り値を型引数で区別した。ワイルドカード、複数候補と候補なしの判定、修飾子と型を選択する順序、`@Typed` によるクラス指定と型リテラル指定の公開制限を確認した。

**✅ CDI の Instance.select と代替 Bean の優先順位を比較済み** `tests/compare-servlet-cdi-instance-alternatives.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。型や修飾子で候補を絞った後に優先順位を適用し、通常の Bean や低い優先度の Bean も選択できることを確認した。直接注入、同順位の曖昧性と例外、反復・ハンドルでの列挙、親の Instance からの従属オブジェクト破棄も比較した。

**✅ CDI の BeanManager・BeanContainer の検索と従属スコープの破棄を比較済み** `tests/compare-servlet-cdi-manager.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。注入したマネージャーで `createInstance()`、型・名前での `getBeans()`、`resolve()` の優先順位・候補なし・曖昧性、`getEvent()` の注入情報を確認した。`getReference()` と `Bean.create()` で生成した従属オブジェクトの破棄、親子の破棄順、`CreationalContext.release()` の重複呼び出し、不正な参照型の拒否も検証した。循環参照と独自コンテキストの登録は未対応。

**✅ CDI の組み込みコンテキストの取得と破棄を比較済み** `tests/compare-servlet-cdi-manager-context.sh` で OpenJDK 25・Weld 6.0.3 と javawc の HTTP 2回の結果が一致した。`getContext` と `getContexts`、ApplicationScoped の遅延生成・プロキシとの共有・二重破棄・再生成、プロデューサーの生成物と `@Disposes` に渡されるオブジェクトの同一性、RequestScoped のリクエスト間の分離、Dependent の直接取得、未登録スコープの例外と空集合を確認した。独自コンテキストの登録は未対応。

**✅ CDI の独自 Contextual の保存と破棄を比較済み** `tests/compare-servlet-cdi-custom-context.sh` で OpenJDK 25・Weld 6.0.3 と javawc の HTTP 2回の結果が一致した。アプリケーションとリクエストの分離、`equals` と `PassivationCapable.getId` による再取得、生成時の例外と null 後の再試行、明示破棄・リクエスト終了時の破棄、元の `CreationalContext` の引き渡しを確認した。パッシベーション用の永続化は未対応。

**✅ CDI のパッシベーション ID 検索を比較済み** `tests/compare-servlet-cdi-manager-passivation.sh` で OpenJDK 25・Weld 6.0.3 と javawc の HTTP 2回の結果が一致した。`PassivationCapable.getId` と `BeanManager.getPassivationCapableBean` による Bean の同一性、プロデューサーメソッドとフィールドの区別、ハンドルとの ID の一致、アプリケーションスコープでの再利用、未知・空・null の ID を確認した。ID は javawc 固有で、インスタンスの永続化と復元は未対応。

**✅ CDI のアノテーション判定を比較済み** `tests/compare-servlet-cdi-manager-kinds.sh` で組み込み12種と独自7種について、注入した `BeanContainer`・`BeanManager` の `isScope`、`isNormalScope`、`isQualifier`、`isStereotype`、`isInterceptorBinding` と `BeanManager.isPassivatingScope` が OpenJDK 25・Weld 6.0.3 と一致した。`tests/compare-servlet-cdi-discovery.sh` で拡張による修飾子・ステレオタイプ・インターセプターバインディングの登録有無も確認した。

**✅ CDI の修飾子とインターセプターバインディングの等価性・ハッシュ計算を比較済み** `tests/compare-servlet-cdi-manager-equivalence.sh` で OpenJDK 25・Weld 6.0.3 と javawc の HTTP 2回の結果が一致した。独自アノテーションの既定値、`@Nonbinding` の除外、リフレクションとリテラルの比較、`NamedLiteral`、誤った種類の拒否を確認した。クラスの識別値を含むハッシュは各ランタイム内で期待値と照合した。`tests/compare-cdi-literals.sh` も jakarta・javax 両方で通過した。

**✅ CDI のステレオタイプ・インターセプターバインディング定義の取得を比較済み** `tests/compare-servlet-cdi-manager-definitions.sh` で `BeanManager.getStereotypeDefinition` と `getInterceptorBindingDefinition` を OpenJDK 25・Weld 6.0.3 と比較した。直接のメタアノテーションと要素値、入れ子の扱い、組み込みの `Model` と `ActivateRequestContext`、誤った種類の拒否が一致した。`tests/compare-servlet-cdi-discovery.sh` では拡張が追加したスコープが CDI の定義だけに現れることも確認した。

**✅ CDI のスコープ登録と注入を比較済み** `tests/compare-servlet-cdi-before-scope.sh` で `BeforeBeanDiscovery.addScope` の通常・パッシベーション対応・疑似スコープの判定、`annotated` の検出条件、コンテキスト切り替えと遅延取得を Weld と比較した。Jakarta / javax の両方で確認済み。ローカル変数、同一クラス内の静的に解決可能なヘルパー呼び出し、定数分岐を経由する登録も注入に反映する。実行時にしか決まらない登録は現在 `BeanManager` の判定にのみ反映する。

**✅ CDI のカスタムコンテキスト登録と選択を比較済み** `tests/compare-servlet-cdi-extension-context.sh` で、同じスコープに対する `AfterBeanDiscovery.addContext` の複数登録、アクティブ状態による選択と例外を jakarta・javax 両版で検証した。CDI 4.1 の `getContexts` では登録順と変更禁止も OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の独自疑似スコープへの注入を比較済み** `tests/compare-servlet-cdi-extension-scope.sh` で、`@Scope` を使う管理 Bean とプロデューサーの取得、直接注入、`Instance.get()`、`BeanManager.getReference()`、コンテキストの切り替えと再利用を検証した。依存する子 Bean の破棄、`@PreDestroy`、`@Disposes` も jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の注入済みマネージャーの直列化と復元を比較済み** `tests/compare-servlet-cdi-metadata-serialization.sh` で `BeanManager` の参照共有、復元後の型・名前検索、依存 Bean の取得と `release()` による破棄を確認した。Jakarta 版では `BeanContainer` も検証した。XML で有効化した代替 Bean の選択が OpenJDK 25・Weld 6.0.3 と一致し、javawc 固有のストリームでは不明なアーカイブを拒否した。

**✅ CDI の自己注入メタデータの直列化と復元を比較済み** `tests/compare-servlet-cdi-metadata-serialization.sh` で、管理 Bean とプロデューサーへの `Bean<T>` 注入および `BeanManager.getInjectableReference()` の戻り値を復元した。参照共有、属性、注入点、生成・破棄、`@PreDestroy`、`@Disposes` が jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。XML で有効化した代替 Bean の復元と、javawc 固有のストリームで未知の Bean ID が拒否されることも確認した。

**✅ CDI のクライアントプロキシを含む Bean の直列化と復元を比較済み** `tests/compare-servlet-cdi-extension-serialization.sh` で、独自スコープとアプリケーションスコープの参照共有、`transient` の除外、復元後のコンテキスト切り替えが jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。javawc 固有のストリームで未知の Bean ID を拒否することも確認した。対象は同一配備内での明示的な書き出しと読み込みで、セッションの自動永続化や別配備への移行は未対応。

**✅ CDI の独自パッシベーションスコープの検証を比較済み** `tests/compare-servlet-cdi-extension-passivation.sh` で、`@NormalScope(passivating = true)` の管理 Bean 本体、フィールド、コンストラクター引数、初期化メソッド引数の直列化要件を確認した。`transient` と `@TransientReference` の扱い、通常スコープのプロキシ、プロデューサーの実際の戻り値の検査が OpenJDK 25・Weld 6.0.3 と一致した。コンテキストの自動保存と復元は未対応。

**✅ CDI の独自通常スコープの破棄を比較済み** `tests/compare-servlet-cdi-extension-normal.sh` で、`Instance.destroy()` から `AlterableContext.destroy()` への通知、実体の生成前の破棄、非アクティブ時と破棄非対応時の例外、既存インスタンスの再利用時に生成用の取得処理を省く動作を両名前空間で確認した。Jakarta 版では `Instance.Handle.destroy()` と `close()` を併用しても破棄が一度だけになることを OpenJDK 25・Weld 6.0.3 と比較した。

**✅ CDI の独自通常スコープのプロキシを比較済み** `tests/compare-servlet-cdi-extension-normal.sh` で、`@NormalScope` による検出、非アクティブ時のプロキシ取得と呼び出し時の例外、コンテキスト切り替え、破棄後の再生成を確認した。管理 Bean とプロデューサーの委譲、`@PreDestroy` と `@Disposes` は jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。コンテキストの自動保存と復元は未対応。

**✅ CDI の Bean<T> 自己注入と明示的な破棄を比較済み** `tests/compare-servlet-cdi-self-bean.sh` で管理 Bean のフィールド・コンストラクター・初期化メソッドとプロデューサー引数への自己注入、参照の等価性、`CreationalContext` の所有者による解決、`Dependent` の直接取得後の `release()` と `destroy()` を検証した。jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致し、不正な型宣言 4 件の拒否も確認した。

**✅ CDI の直接注入時の InjectionPoint を比較済み** `tests/compare-servlet-cdi-current-point.sh` で、依存スコープの管理 Bean とプロデューサーが受け取る注入元のメタデータを検証した。フィールド、コンストラクター、初期化メソッド、入れ子のプロデューサーを含む 8 か所で、型・宣言元・引数位置・修飾子・transient 情報が jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の遅延取得時の InjectionPoint を比較済み** 同じテストで、注入された `Provider<T>` と `Instance<T>` の 4 か所を追加した。繰り返しの取得、イテレーター、Jakarta CDI 4 のハンドルで、取得対象の型 T と注入元の宣言型が区別され、修飾子・引数位置・transient 情報も保持されることを確認した。jakarta・javax 両版が OpenJDK 25・Weld 6.0.3 と一致した。

**✅ BeanManager 経由の InjectionPoint を比較済み** `tests/compare-servlet-cdi-manager-current-point.sh` で、Bean 宣言と `createInjectionPoint` から取得した計 12 件の注入点について、直接取得・Provider・Instance 経由のメタデータと `CreationalContext.release()` を検証した。`getInjectableReference` 後の絞り込み、`createInstance().select()` の宣言元がない注入点、`getReference()` の null も含めて jakarta・javax 両版が OpenJDK 25・Weld 6.0.3 と一致した。

**✅ Instance.select 後の InjectionPoint を比較済み** `tests/compare-servlet-cdi-selected-point.sh` で Class と TypeLiteral による型の変更、修飾子の追加と重複排除、親・兄弟の選択結果の独立性、イテレーター経由の取得、親からの破棄を比較した。jakarta・javax 両版が OpenJDK 25・Weld 6.0.3 と一致した。Jakarta CDI 4 ではハンドル経由の取得と破棄も検証した。

**✅ CDI の選択時に渡した修飾子配列の検証を比較済み** `tests/compare-servlet-cdi-select-validation.sh` で `Instance.select` と `Event.select` の各 3 形式および `BeanManager.getBeans(Type, ...)` に 7 種類の引数を渡した。候補が空でも同一呼び出し内の非修飾子・重複した通常の修飾子・null 要素を拒否し、繰り返し可能な修飾子を受け入れることを確認した。jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。連結した `Instance.select` でも注入時および以前の呼び出しで指定した修飾子と照合し、`@Nonbinding` のみが異なる場合を含めて競合を検出する。引数配列の変更、親の選択結果の独立性、`Event.select` との違いも両名前空間で比較済み。

**✅ CDI プロデューサーの戻り値と引数の個別破棄を比較済み** `tests/compare-servlet-cdi-manager-provider.sh` で、`Instance.destroy()` が返された Java オブジェクトを識別し、対応する `@Disposes` と引数の `@PreDestroy` を一度ずつ呼ぶことを jakarta・javax 両版で確認した。Jakarta CDI 4 では `Instance.Handle` の初回取得前の close、null 後の再取得、コンテキスト解放後の二重破棄防止も OpenJDK 25・Weld 6.0.3 と一致した。

**✅ BeanManager 経由の Provider と Instance の破棄を比較済み** `tests/compare-servlet-cdi-manager-provider.sh` で `Bean.getInjectionPoints()` の各注入点に 2 つの `CreationalContext` を渡し、`getInjectableReference()` から得た通常型・ジェネリック型の Provider と Instance が生成した依存オブジェクトを個別に解放した。`Instance.destroy()` 後の二重破棄がないことも含め、jakarta・javax 両版で OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の Provider の遅延解決と破棄を比較済み** `tests/compare-servlet-cdi-provider-resolution.sh` で、候補がない場合と複数ある場合の `get()` ごとの例外、2 つの `CreationalContext` で交互に生成した依存オブジェクトの個別解放、`@TransientReference` 付きの引数から取得した依存オブジェクトの初期化メソッド終了時の破棄を確認した。jakarta・javax 両版が OpenJDK 25・Weld 6.0.3 と一致した。CDI を使わない Servlet の Provider は従来どおりリンク時に検証する。

**✅ CDI の未解決・曖昧な依存関係の起動時検証を比較済み** `tests/compare-servlet-cdi-extension-late-point.sh` で、候補がない場合と同順位の候補が複数ある場合に、拡張機能がフィールド・コンストラクター・初期化メソッド・プロデューサー引数・未使用 Bean の計 9 箇所を修正する動作を確認した。`tests/compare-servlet-cdi-extension-invalid-point.sh` では未使用 Bean に未解決または曖昧な注入点が残った場合、HTTP 開始前のデプロイ拒否と Java の例外・原因の出力を確認した。jakarta・javax CDI 両版で OpenJDK 25・Weld 6.0.3 と起動可否が一致した。遅延判定の対象は注入点オブザーバーの対象となる宣言の直接注入に限定している。

**✅ CDI の注入点設定を比較済み** `tests/compare-servlet-cdi-extension-point-config.sh` で `InjectionPointConfigurator` の 8 メソッドを検証した。型・修飾子・delegate・transient の設定、優先順位の異なる 3 オブザーバー間の反映、setter 併用時の例外、実際の注入先を確認した。jakarta・javax CDI 両版で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。javax CDI 版でも引数の Priority は jakarta.annotation を使用した。

**✅ CDI の注入点単位の依存解決を比較済み** `tests/compare-servlet-cdi-extension-point-replacement.sh` で `ProcessInjectionPoint.setInjectionPoint` により修飾子を変更した。フィールド・コンストラクター・初期化メソッド・プロデューサー引数で注入される Bean が切り替わり、元の宣言情報が保たれた。独立した所有元ごとの依存オブジェクトの解放も含め、jakarta・javax 両版で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の置換後の注入点を比較済み** `tests/compare-servlet-cdi-extension-override-points.sh` で、`ProcessInjectionPoint` で保持した Bean の `getInjectionPoints()` が `setInjectionTarget`・`setProducer` の直後から置換先に委譲されることを確認した。登録時と `BeanManager` での再検索時も含めて jakarta・javax CDI 両版が OpenJDK 25・Weld 6.0.3 と一致した。`Instance.Handle` 経由の別のビューは Jakarta 版で検証した。この取得結果の変更だけでは依存関係は切り替わらない。

**✅ CDI の注入ターゲット置換を比較済み** `tests/compare-servlet-cdi-extension-target-replacement.sh` で `ProcessInjectionTarget.setInjectionTarget` を検証した。`@Dependent` の元ターゲットへの委譲、生成と注入での同一コンテキストの使用、初期化・破棄・依存オブジェクト解放の順序を確認した。`@ApplicationScoped` の完全置換ではインスタンスの再利用と `AlterableContext.destroy` の二重呼び出しを確認した。jakarta・javax CDI 両版で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。置換後の注入点に基づく依存関係の再構築は未対応。

**✅ CDI のプロデューサー設定を比較済み** `tests/compare-servlet-cdi-extension-configurator.sh` で `configureProducer` の設定が各オブザーバー終了時に反映されること、`produceWith`・`disposeWith` の片方を省いた場合の委譲、注入点の引き継ぎ、`setProducer` との併用と null 引数での例外を確認した。jakarta・javax CDI 両版で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。javax.annotation 1.2 は引数の Priority に対応しないため、両版とも Priority と PreDestroy は jakarta.annotation を使用した。

**✅ CDI のプロデューサー置換を比較済み** `tests/compare-servlet-cdi-extension-replacement.sh` で `ProcessProducer.setProducer` によるメソッド・フィールドの置換を確認した。サーブレットの `@Inject`、`BeanManager.getReference`、元の生成・破棄処理への委譲、完全置換、元の破棄メソッドがない場合の解放を検証した。jakarta・javax 両版の WAR で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。置換後の注入点に基づく依存関係の再構築は未対応。

**✅ CDI の拡張機能が保持するプロデューサーの破棄を比較済み** `tests/compare-servlet-cdi-extension-producer.sh` で `ProcessProducer.getProducer().dispose` がメソッド・フィールドに対応する `@Disposes` に同じ生成物を渡し、破棄引数に注入した依存オブジェクトの `@PreDestroy` を呼び出すことを確認した。jakarta・javax 両版で HTTP 2 回の結果が Weld 6.0.3 と一致し、呼び出し側の `CreationalContext.release` による二重破棄もなかった。通常のコンテキストと単独の `ProducerFactory` の比較テストも成功した。

**✅ CDI の注入ターゲット・プロデューサーの通知と呼び出しを比較済み** `tests/compare-servlet-cdi-extension-target.sh` と `tests/compare-servlet-cdi-extension-producer.sh` で、注入点の通知後、属性の通知前に届く `ProcessInjectionTarget` と `ProcessProducer` の型引数、宣言、注入点を確認した。拡張機能が保持したターゲットでの生成・フィールド注入とプロデューサーのメソッド呼び出し・フィールド取得が、jakarta・javax 両版の WAR の HTTP 2 回で OpenJDK 25・Weld 6.0.3 と一致した。

**✅ CDI の注入点・Bean 属性の通知を比較済み** `tests/compare-servlet-cdi-extension-injection.sh` と `tests/compare-servlet-cdi-extension-attributes.sh` で `ProcessInjectionPoint`、`ProcessBeanAttributes`、Bean 登録の順序を確認した。フィールド、コンストラクター、初期化メソッド、プロデューサー引数の宣言元、上限付きワイルドカード、Bean の同一性と生成物の属性を検証した。既存の登録通知テストを含め、jakarta・javax 両版の WAR で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。注入点・属性の変更、veto、入れ子の総称型の照合は未対応。

**✅ CDI の Bean・プロデューサーの登録通知を比較済み** `tests/compare-servlet-cdi-extension-beans.sh` で `ProcessBean`、`ProcessManagedBean`、`ProcessProducerMethod`、`ProcessProducerField` の型引数、通知順序、宣言メンバー、破棄引数の有無と位置、通常の検索で取得する Bean との同一性を確認した。両名前空間の WAR で HTTP 2 回の結果が OpenJDK 25・Weld 6.0.3 と一致した。合成 Bean の通知と Invoker の構成は未対応。

**✅ CDI の ProcessAnnotatedType の通知対象と型情報を比較済み** `tests/compare-servlet-cdi-extension-types.sh` で OpenJDK 25・Weld 6.0.3 と両名前空間の WAR の結果が各2回一致した。型の完全一致と上限付きワイルドカード、スコープの継承、未登録型の除外、クラス・フィールド・コンストラクター・引数・メタアノテーションによる `@WithAnnotations` の絞り込み、継承フィールドの参照と通知順序を確認した。型の拒否・差し替えは未対応。

**✅ CDI ポータブル拡張の起動・終了通知を比較済み** `tests/compare-servlet-cdi-extension-phases.sh` で `BeforeBeanDiscovery`、`AfterTypeDiscovery`、`AfterBeanDiscovery`、`AfterDeploymentValidation`、`BeforeShutdown` の順序、非公開・継承オブザーバー、優先順位、BeanManager と拡張の同一性、通知終了後の操作拒否を確認した。両名前空間の WAR で HTTP 2 回と終了時出力が OpenJDK 25・Weld 6.0.3 と一致した。旧名前空間でも引数の `@Priority` は Jakarta 版を使用した。Jakarta 版では検証エラー報告後も後続オブザーバーが実行され、起動が拒否された。デプロイ構成の変更は未対応。

**✅ CDI のポータブル拡張の起動と検索を比較済み** `tests/compare-servlet-cdi-manager-extension.sh` でサービス登録からの起動時生成、`BeanManager.getExtension` による具象クラスの検索、リクエスト間での状態保持、未登録型の例外が OpenJDK 25・Weld 6.0.3 と両名前空間の WAR で一致した。重複登録では登録回数分だけ生成し、javawc は最後の登録を返す。Weld は登録内容で選択が変わるため、比較対象は生成数と取得結果の同一性とした。`@SkipIfPortableExtensionPresent` については登録の有無でビルド時拡張の実行が切り替わることも確認した。

**✅ CDI の BeanManager.createBean の両オーバーロードを比較済み** `tests/compare-servlet-cdi-manager-create.sh` で注入ターゲットとプロデューサーから作成した Bean を OpenJDK 25・Weld 6.0.3 と比較し、両名前空間の WAR で各2回一致した。Bean の属性、注入点から取得する Bean の同一性、検索結果への非登録、生成・破棄コールバック、依存先の解放を確認した。独自ファクトリーの `preDestroy()` または `dispose()` が例外を投げても `release()` は一度だけ実行される。

**✅ CDI の ProducerFactory の生成と破棄を比較済み** `tests/compare-servlet-cdi-manager-producer.sh` で `BeanManager.getProducerFactory` の両オーバーロードを OpenJDK 25・Weld 6.0.3 と比較し、両名前空間の WAR で各2回一致した。非公開フィールド、静的フィールド、メソッドの注入点、宣言元 Bean の指定漏れ、アプリケーションスコープの値の共有、従属スコープの宣言元と引数の破棄時期を確認した。単独で作成した Producer の `dispose()` は登録済みの `@Disposes` を呼ばない。検査例外と実行時例外の伝播および失敗時の宣言元の破棄も確認した。

**✅ CDI の InjectionTarget の継承順序と生成エラーを比較済み** `tests/compare-servlet-cdi-manager-target.sh` で親から子へのクラス単位の注入、同名の非公開メソッド、上書きによる親メソッドの除外、初期化・破棄の順序を検証した。複数の注入コンストラクターと final フィールドはターゲット作成時に `IllegalArgumentException`、利用可能なコンストラクターがない場合は `produce()` で `CreationException` となり、その後も手動生成したインスタンスへの注入が可能だった。両名前空間で OpenJDK 25・Weld 6.0.3 と一致し、既存の `points` と `inherited` の比較も通過した。

**✅ CDI の InjectionTarget と Unmanaged のライフサイクルを比較済み** `tests/compare-servlet-cdi-manager-target.sh` で OpenJDK 25・Weld 6.0.3 と両名前空間の WAR の結果が各2回一致した。`BeanManager.getInjectionTargetFactory` から作った対象で注入点を列挙し、手動生成したインスタンスと `produce()` が生成したインスタンスの非公開フィールドと初期化メソッドに注入した。初期化と破棄のコールバック、`CreationalContext.release()` による従属オブジェクトの破棄、`Unmanaged` による非公開の注入コンストラクターの選択も確認した。

**✅ CDI のクラスとプロデューサーの BeanAttributes 取得を比較済み** `tests/compare-servlet-cdi-manager-attributes.sh` で `BeanManager.createBeanAttributes` の両オーバーロードを確認した。未登録クラス、ステレオタイプ、プロデューサーのフィールドとメソッドについて、型、修飾子、スコープ、名前、ステレオタイプ、代替 Bean の判定が OpenJDK 25・Weld 6.0.3 と一致した。`jakarta` と `javax` の WAR を各2回呼び出した。複数の直接スコープ、ステレオタイプのスコープ競合、型閉包に含まれない `@Typed` 指定で `DefinitionException` を捕捉できることも確認した。直接スコープによる競合の解消、重複指定の除去、`Box<String>` の型引数保持も一致した。

**✅ CDI の欠落した依存型を WAR で比較済み。** [比較スクリプト](../tests/compare-servlet-cdi-manager-type.sh) の `--optional` はコンパイル後に依存クラスだけを除く。ジェネリック引数の欠落は `TypeNotPresentException`、フィールド記述子の型の欠落は `NoClassDefFoundError` となる。Weld 固有の外側の例外を除いて原因の `ClassNotFoundException` と型名を照合し、前後で正常な型を取得できることを確認した。通常の型取得、BeanManager のライフサイクル、合成 Bean も比較済み。

**✅ CDI のアーカイブ内クラスの AnnotatedType 取得を比較済み** `tests/compare-servlet-cdi-manager-type.sh` で `BeanManager.createAnnotatedType` を OpenJDK 25・Weld 6.0.3 と比較した。Bean 定義のないクラスの型閉包、継承メンバーの CDI と Java での宣言型、コンストラクター、引数、アノテーション値が一致した。`tests/compare-servlet-cdi-discovery.sh` で拡張が注入用に追加したマーカーが新規取得の型には現れないことも確認した。親型へのワイルドカード引き継ぎを修正し、`tests/compare-servlet-cdi-event-inheritance.sh` も通過した。ランタイム内蔵型などクラスファイル情報がない型は未対応。

**✅ CDI の注入箇所の生成と参照の解決を比較済み** `tests/compare-servlet-cdi-manager-point.sh` で `BeanManager.createInjectionPoint` の両オーバーロードと `getInjectableReference` を OpenJDK 25・Weld 6.0.3 と比較した。フィールド・メソッド引数・コンストラクター引数の型と修飾子、`transient`、暗黙の `@Default`、修飾子による候補選択、候補なし・曖昧な場合の例外、`release()` 時の従属 Bean の破棄が一致した。デコレーターの委譲先など特殊な注入対象の解決は別途対応が必要。

**✅ CDI の注入箇所の検証と組み込み参照を比較済み** `tests/compare-servlet-cdi-manager-validation.sh` で `BeanManager.validate` が Bean を生成しないこと、候補なし・曖昧な場合の `InjectionException`、宣言 Bean のないメタデータ注入の `DefinitionException`、型引数のない `Instance` の拒否を OpenJDK 25・Weld 6.0.3 と比較した。`getInjectableReference` 経由のマネージャー取得、`Instance` の曖昧性、`Provider` の遅延生成、`Event` の通知も一致した。スコープ・パッシベーション制約の検証は未完了。

**✅ CDI のジェネリック型を含む注入参照を比較済み** `tests/compare-servlet-cdi-manager-generic.sh` で OpenJDK 25・Weld 6.0.3 と javawc の HTTP 2回の結果が一致した。リンクした注入箇所から `Instance<Service<String>>` と `Provider<Service<Integer>>` を遅延取得し、修飾子での絞り込みと `Service<?>` の曖昧性を確認した。`Event<Payload<String>>` は対応するオブザーバーだけに届き、`EventMetadata.getType()` に型引数が残る。未解決の型変数やリンク時にない動的なパラメーター化型は未対応。

**✅ CDI のワイルドカードによる Bean 検索と参照取得を比較済み** `tests/compare-servlet-cdi-manager-wildcards.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が HTTP 2回で一致した。`TypeLiteral.getType()` と `Field.getGenericType()` から取得した無境界・上限・下限の型引数、修飾子、曖昧性、検索時の未生成、`getReference` の型検査を確認した。独自 Bean とリンク時にない動的な型は完全一致のみ対応。

**✅ CDI の Bean とイベントの照合を比較済み** `tests/compare-servlet-cdi-manager-matching.sh` で `BeanContainer.isMatchingBean` と `isMatchingEvent` を OpenJDK 25・Weld 6.0.3 と比較した。Bean の公開型とイベントの型階層の違い、プリミティブ型とラッパー型、ワイルドカードの上下限、暗黙の修飾子、`@Nonbinding`、不正な修飾子・未解決型変数・生のジェネリックイベントの拒否が HTTP 2回で一致した。動的に作られたパラメーター化型の境界照合にはリンク済みの型情報が必要。

**✅ CDI のオブザーバー検索と個別通知を比較済み** `tests/compare-servlet-cdi-manager-observers.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果を比較した。`BeanContainer.resolveObserverMethods` による親クラス・修飾子の値・同期と非同期の検索、宣言 Bean・優先度・受信条件・トランザクションフェーズの取得、`notify` の両オーバーロード、通知ごとの `@Dependent` の生成と破棄を確認した。トランザクションの完了に合わせた配信は未対応。

**✅ CDI のデコレーター検索を比較済み** `tests/compare-servlet-cdi-manager-decorators.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が一致した。`BeanManager.resolveDecorators` の優先度と XML 順、明示的な `@Any`・既定の `@Default`・修飾子の値、デリゲートの型・注入箇所・Bean 情報、無効な引数の例外、検索時にインスタンスを生成しないことを確認した。デコレーターの単独生成と抽象クラスの自動補完は未対応。

**✅ CDI のインターセプター検索と個別呼び出しを比較済み** `tests/compare-servlet-cdi-manager-interceptors.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が一致した。`BeanManager.resolveInterceptors` の優先度と XML 順、合成バインディング、`@Nonbinding`、重複・不正な引数、遅延生成、`Interceptor.intercept` の `AROUND_INVOKE` と `POST_CONSTRUCT`、破棄を確認した。

**✅ CDI の継承インターセプターの連結を比較済み** `tests/compare-servlet-cdi-interceptor-chain.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が一致した。親から子への呼び出し順、コンテキストと引数の共有、途中終了、正常終了・例外後の `proceed()` 再実行、対象のコールバックがない場合の呼び出し元への委譲、ライフサイクル処理を確認した。

**✅ CDI 拡張のインターセプター登録を比較済み** `tests/compare-servlet-cdi-interceptors.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@Priority` または `beans.xml` で有効になるクラスと無効なクラスの区別、`BeanInfo` と `InterceptorInfo` の両経路、バインディング名、優先度、`intercepts()` と検証時の参照を確認した。登録時のバインディングのメンバー値取得は未対応。

**✅ CDI の `@AroundInvoke` を比較済み** `tests/compare-servlet-cdi-invoke.sh` で OpenJDK 25 と Weld 6.0.3 を使い、アプリケーションスコープと従属スコープの Bean を検証した。2回の HTTP リクエストで実行順、インターセプターへの注入、状態保持、引数変更、メソッド情報、コンテキスト共有、処理の中断、整数の入出力、例外処理を比較した。

**✅ CDI のコンストラクターのインターセプトを比較済み** `tests/compare-servlet-cdi-construct.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@AroundConstruct` で選択されたコンストラクターの宣言元と引数型、注入引数の差し替え、`proceed()` 前後の `getTarget()`、フィールド注入と初期化の順序、通常メソッドとの状態共有を確認した。コンストラクター上のバインディングによる上書きと、生成を行わなかった場合に2回とも `CreationException` になることも比較した。

**✅ CDI の初期化・破棄のインターセプトを比較済み** `tests/compare-servlet-cdi-life-intercept.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`Instance.get()` と `destroy()` による従属 Bean の生成・破棄を2回比較した。注入後の `@PostConstruct`、`@AroundInvoke`、`@PreDestroy` の順序と状態共有、`proceed()` 内での Bean コールバック、パラメーター操作の例外、コールバックを持たない Bean への適用を確認した。

**✅ CDI の実行時バインディング取得を比較済み** `tests/compare-servlet-cdi-bindings.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`InvocationContext.getInterceptorBinding(Class)` と `getInterceptorBindings()`・`getInterceptorBindings(Class)` を比較した。メソッド注釈によるクラス注釈の置換、既定値、`@Nonbinding` 属性の読み出し、照合不一致による除外、該当なしの null と空集合、変更禁止、アプリ定義のコンテキストでのデフォルトメソッドを確認した。

**✅ CDI の繰り返しバインディングと修飾子を比較済み** `tests/compare-servlet-cdi-repeatable.sh` と `tests/compare-servlet-cdi-repeat-qualifiers.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@Repeatable` のコンテナー判定、同一型の複数条件、メソッド単位の置換、重複排除、注釈配列の誤展開防止を確認した。クラス・生成メソッド・生成フィールドの選択と同期イベント通知では、修飾子の順序や `@Nonbinding` 属性の違いに関係なく、必要な値がすべて一致する場合に限り選択されることを比較した。

**✅ CDI 拡張のオブザーバー登録を比較済み** `tests/compare-servlet-cdi-observers.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`@Registration` の型フィルター、同期・非同期の `ObserverInfo`、ジェネリックなイベントの宣言クラス、優先度、受信条件、トランザクションフェーズ、検証時のイベント引数の参照、同期イベント配送後の HTTP 応答を比較した。Weld 6.0.3 では非同期の `eventParameter()` が例外になるため引数の比較は同期側で行った。修飾子一覧と型引数一覧は未対応。

**✅ CDI 拡張の検証フェーズを比較済み** `tests/compare-servlet-cdi-validation.sh` で OpenJDK 25 と Weld 6.0.3 を使い、探索・拡張からの状態の引き継ぎと検証順、検証だけを実装する拡張、検証時の複数エラー、探索エラーと検証エラーの集約の4ケースを比較した。WAR のリンク後、出力前に引数なしまたは `Messages` を受け取る `@Validation` を優先順位順に実行する。検証に失敗した場合は Wasm を出力しない。検証中は探索対象と CDI 用の注釈設定を変更できない。

**✅ CDI の継承メンバーに対する拡張を比較済み** `tests/compare-servlet-cdi-inherited.sh` で OpenJDK 25 と Weld 6.0.3 を使い、親のフィールドに付いた注釈で子クラスを選択した。親子の同名フィールドとオーバーライドされたメソッドを宣言元で区別し、コンストラクターは子だけを対象とした。親の非公開フィールドと初期化メソッドへの注入、引数の修飾子が子だけに適用されることを2回の HTTP 応答で確認した。継承したプロデューサー・オブザーバー・破棄メソッドの拡張登録は未対応。

**✅ CDI の引数ごとの修飾子を比較済み** `tests/compare-servlet-cdi-parameters.sh` で OpenJDK 25 と Weld 6.0.3 を使い、`MethodConfig.parameters()` と `MethodInfo.parameters()` の順序、引数名、宣言元の取得、`ParameterConfig.addAnnotation(Class)` による注入先の変更を確認した。コンストラクターと初期化メソッドで修飾子の順序を逆にし、変更していないオーバーロードには既定の Bean が注入されることを HTTP で比較した。`javac -parameters` の有無を同じ WAR 内で検証した。

**✅ CDI の注入点から拡張後の注釈を取得** `tests/compare-servlet-cdi-discovery.sh` で OpenJDK 25 と Weld 6.0.3 を使い、拡張なしで0件、登録時に3件の注入点を確認した。フィールド、初期化メソッド、宣言クラスの `getAnnotation(Class)`、`isAnnotationPresent`、`getAnnotations()` は追加マーカーを含む。Weld と同様に `getAnnotations(Class)` と Java リフレクションは元の宣言を参照する。メソッドに追加された注釈はパラメーターには付かない。

**✅ CDI 拡張による修飾子とステレオタイプの登録を比較済み** `tests/compare-servlet-cdi-discovery.sh` で `MetaAnnotations.addQualifier` による値別の候補絞り込みと、`addStereotype` に続く `ClassConfig.addAnnotation(ApplicationScoped.class)` による2リクエスト間の状態保持を Weld と比較した。動的ステレオタイプだけが付いた未探索クラスは除外する。`addInterceptorBinding` は登録まで対応した。インターセプターの呼び出し、`addContext`、設定内容の参照や注釈の削除は未対応。

**✅ CDI の探索時に拡張の診断を出力** 引数なしのほか、`Messages` と `ScannedClasses` を単独または任意の順で受け取れる。情報・警告は標準エラー出力に表示する。`error(String)` と `error(Exception)` の報告を集約し、探索終了時に WAR のコンパイルを失敗させる。2つのコールバックから報告された3件のエラーを Weld と照合し、失敗時に Wasm を生成しないことを確認した。対象のソース位置は表示しない。

**✅ CDI SE の起動と SPI の一部を比較済み** `tests/compare-cdi-spi.sh` で Java 25 の CDI 4.1 と旧 CDI 2.0 のプロバイダー探索（未登録・単一・複数・生成失敗）、Bean の生成と破棄、Observer・Configurator の既定メソッド、複数の `CDIProvider` からの選択と再利用を比較した。SE コンテナ本体はアプリ側で提供する。WAR の拡張機能のライフサイクルは未完了。

**JMX 記述子の XML 復元**　`DescriptorSupport(String)` は型付きの値をスレッドのコンテキストクラスローダーで検索し、文字列を 1 個受け取る公開コンストラクターで復元する。XML 復元だけがリフレクション経由でオブジェクトを生成する場合は、このシグネチャだけに呼び出しコードを生成する。通常の `Constructor.newInstance` や `Class.newInstance` が後から見つかった場合は対象を広げる。比較には `tests/compare-runtime.sh --jmx-model` と `--reflect-initialization` を使う。

**JMX 監視と CDI のリフレクション**　JavaBeans のプロパティを監視する場合、生成可能な型の公開 getter に呼び出しコードを絞る。CDI の `AnnotationLiteral` も注釈型が確定できる場合はその型の宣言メソッドに絞る。通常の `Method.invoke` が後から見つかった場合や、`annotationType()` の上書きなどで型を限定できない場合は解析済みのメソッドも再検討する。監視用の CLI アプリが Servlet のリクエスト制御を要求する問題を解消した。`tests/compare-runtime.sh` の `--jmx-monitor` と `--reflect-initialization` で OpenJDK 25 と比較済み。

**✅ CDI リテラルを比較済み** `tests/compare-cdi-literals.sh` で新旧の名前空間の `AnnotationLiteral` と `TypeLiteral`、配列を含むアノテーションを確認。

**✅ スレッドの列挙とトレースを比較済み** `tests/compare-thread-inspection.sh` で OpenJDK 21・25 と標準出力・標準エラーを比較した。グループの列挙先がサブクラスの配列の場合も `ThreadGroupTreeProbe` で確認。

**✅ CDI の破棄メソッドを比較済み** `tests/compare-servlet-cdi.sh` で `jakarta.enterprise.inject.Disposes`、`javax.enterprise.inject.Disposes`、新旧混在の WAR を通常 Wasm と WASI HTTP コンポーネントで実行し、全 6 組で OpenJDK 上の Weld と一致した。リクエスト・セッション終了時の破棄、ジェネリック型の直接注入と Provider、プリミティブの生成フィールド、破棄メソッドに注入した依存オブジェクトの解放を確認。CDI 解決時に対応先のない破棄メソッド、同じ生成元への重複指定、複数の破棄対象引数を拒否することも比較した。

**✅ CDI の全 8 基本型の生成と注入を比較済み** `bash tests/compare-servlet-cdi.sh` でフィールド、コンストラクター、初期化メソッド、プロデューサーの引数への注入と Provider の取得を検証した。基本型とラッパー型の相互変換、`null` の `Long` を `long` で受ける場合のゼロ値を含め、新旧名前空間と混在 WAR の通常 Wasm・WASI HTTP コンポーネント全 6 組で Weld と一致した。`int` と `Integer` の生成元の競合、基本型の生成元しか候補がない `Number` の注入は双方が拒否した。

**✅ CDI Lite のアーカイブ別 Bean 探索を比較済み** `bash tests/compare-servlet-bean-discovery.sh` で同じインターフェイスを実装する 2 個の JAR の `META-INF/beans.xml` を `annotated` と `none` に切り替え、Weld SE の自動探索と一致した。WAR 本体の `WEB-INF/beans.xml` と空の `WEB-INF/classes/META-INF/beans.xml`、本体だけを除外した WASI HTTP コンポーネントも確認した。[CDI 4.1 の Lite 規定](https://jakarta.ee/specifications/cdi/4.1/jakarta-cdi-spec-4.1.html) に従い、XML での代替 Bean 選択を無視し、`all` はコンパイル時に拒否する。記述子がない場合はクラス上の CDI スコープなどを手掛かりに従来の単独 Inject 処理と切り替える。

**✅ XML で有効化した代替 Bean を比較済み** `compile --cdi-xml-alternatives` の指定時は `beans.xml` のクラスとステレオタイプの指定を注入先のアーカイブ単位で適用する。`tests/compare-servlet-cdi-xml-alternatives.sh` で OpenJDK 25・Weld 6.0.3 と javawc の結果が一致した。WAR と同梱 JAR の分離、直接注入、`Instance`、`BeanManager`、プロデューサー、優先度のない代替と優先度付き代替の競合を確認した。既定は CDI Lite のままで、CDI Full 全体への対応は含まない。

**✅ CDI の修飾子と除外指定を比較済み** `bash tests/compare-servlet-cdi.sh` は [ServletCdiProbe](../tests/fixtures/ServletCdiProbe.java) を OpenJDK 上の Weld SE 6.0.3.Final と比較する。暗黙・明示の `@Default`、`@Any`、`@Nonbinding` を付けたメンバーの除外、型とパッケージの `@Vetoed`、修飾子のメタアノテーションを確認した。新旧名前空間の WAR に CDI API や Weld を含めず、通常 Wasm と WASI HTTP コンポーネントで各 2 リクエストが一致した。CDI 全体の適合性とアノテーションの入れ子クラス `Literal` は検証対象外。

**✅ ワイルドカードを含む注入先を比較済み** `bash tests/compare-servlet-injection.sh` で `Codec<? extends CharSequence>`、`Codec<? super ArrayList<Integer>>`、`Provider<Codec<? extends Collection<String>>>`、`@Named` と `Codec<?>` の組み合わせを Spring と照合。曖昧な候補、下限不一致、ワイルドカードのない `List<Number>` と `List<Integer>` の不一致も検出した。

**✅ ジェネリック型の注入を比較済み** [ServletInjectionProbe](../tests/fixtures/ServletInjectionProbe.java) の継承したフィールドとメソッド、コンストラクター、Provider で、`Codec<String>`、`Codec<Integer>`、それぞれを `List` で包んだ型の 4 実装を区別した。具象クラス `Holder<T>` も型引数別に生成する。比較用 Spring は 2 種類の Holder ファクトリーを明示登録し、javawc は WAR のクラス署名から解決した。`bash tests/compare-servlet-injection.sh` で新旧名前空間と通常 Wasm・WASI HTTP コンポーネントの全 4 組み合わせが一致し、対応する実装のない `Provider<Codec<Long>>` はコンパイル時に検出した。

**✅ Provider と独自修飾子の代表例を比較済み** `bash tests/compare-servlet-injection.sh` で `jakarta.inject` と `javax.inject` の WAR を通常の Wasm と WASI HTTP コンポーネントに変換し、各 2 リクエストと終了時の破棄を OpenJDK 上の Spring と比較した。フィールド、コンストラクター引数、メソッド引数の `Provider<T>` について、初回取得までの遅延、呼び出しごとの生成、Singleton の再利用、Provider を介した循環を確認。複数の `@Qualifier`、既定値と明示値の一致、配列の順序も確認した。型引数のない Provider と修飾子不一致はコンパイル時に検出する。

**✅ Servlet の依存性注入を一部実装・比較済み** `bash tests/compare-servlet-injection.sh` は [ServletInjectionProbe](../tests/fixtures/ServletInjectionProbe.java) の初期化結果を OpenJDK 上の Spring と比較する。`jakarta.inject` と `javax.inject` の両方で、継承したフィールド、非公開の注入メソッドと依存先のコンストラクター、明示的な `@Named`、生成ごとの別インスタンスと `@Singleton` の共有、初期化と終了時のコールバックを確認。循環、候補の重複、該当名なしの場合はコンパイル時に検出した。`bash tests/compare-servlet.sh --lifecycle` でも通常の Wasm と WASI HTTP コンポーネントの各 5 リクエストを Tomcat と比較した。

**✅ サービス定義の新旧名での直接取得を比較済み** `bash tests/compare-jakarta-resources.sh` で、同一の型に解決する `META-INF/services/javax.*` と `META-INF/services/jakarta.*` の相互検索、URL 取得、列挙を確認。両方のファイルが存在する場合は指定した名前を優先し、Java SE と変換無効時の動作も確認した。

**✅ ランタイム提供型の旧名を検証済み** `all_runtime_jakarta_types_have_javax_aliases` で Java 8・11・17・21・25 の全登録 Jakarta 型について、内部名・バイナリ名・クラスリソースの対応を確認。`tests/compare-jakarta-alias.sh` で新旧の型を混在させたキャスト・配列・メソッド記述子と名前付き・自動モジュールを比較した。

**✅ 旧名で格納されたパッケージリソースの逆引き** `tests/compare-jakarta-resources.sh` で、配備物から検出した `jakarta.example.extension` の相対検索と `jakarta.annotation` の絶対検索で `javax/` 配下のデータを取得できることを確認。対応する型のない独自パッケージへの変換を避け、同名の実ファイルを優先する。

**✅ Jakarta パッケージ内のリソースを旧名で取得** `bash tests/compare-jakarta-resources.sh` で、`javax/` からの検索と列挙、移行したクラスからの相対参照、両方の名前で実ファイルが存在する場合の優先順位、Java SE の保護、`--no-javax-to-jakarta` を OpenJDK と比較した。JAR に記録されたディレクトリについても、末尾の `/` の有無にかかわらず新旧の名前で URL の取得と列挙を確認した。リソース本体とアクセス権の情報は共有する。

**✅ Jakarta の宣言を比較済み** `bash tests/compare-jakarta-api.sh missing.tsv` で API JAR と仮想クラスファイルの公開・保護された宣言を照合する。Java SE の集計と同じく、型の種類・可視性、メンバーの JVM 記述子・可視性・static の一致を検査する。余分な互換 API、実行結果、TCK 適合は別途検査する。

| 比較した JAR | 型 | メソッド・コンストラクター | フィールド |
|---|---:|---:|---:|
| Servlet 6.1.0 | 81/81 | 662/662 | 95/95 |
| Annotations 3.0.0 | 16/16 | 36/36 | 2/2 |
| Inject 2.0.1 | 6/6 | 2/2 | 0/0 |
| JSON-P 2.1.3 | 33/33 | 296/296 | 34/34 |

**✅ Servlet のセキュリティ制約を表す 3 型を実装・比較済み** `bash tests/compare-servlet-constraints.sh` で `HttpConstraintElement`、`HttpMethodConstraintElement`、`ServletSecurityElement` を Tomcat 11.0.27 と 9.0.118 で照合した。両方の名前空間でアノテーションからの生成、既定値、メソッド別の設定、取得したコレクションの独立性、不正な組み合わせの例外を検証した。

**✅ `ServletContext.addServlet` の 3 形式を実装・比較済み** `bash tests/compare-servlet.sh --dynamic-servlets` と `--legacy-servlets` でインスタンス、Class、クラス名からの登録を Tomcat 11 と 9 に対して照合した。`--startup-servlets` では web.xml がなく、すべての Servlet を初期化時に登録する WAR も比較した。通常の Wasm と WASI HTTP コンポーネントで静的登録を含む起動優先順、遅延初期化、名前指定の include、登録と URL の競合、フィルター、メソッド別の認可、静的ファイル、終了時の destroy と PreDestroy を確認した。

<a id="scope-jsp"></a>

**✅ `ServletContext.addJspFile` の登録と配信先の選択を実装・比較済み** `bash tests/compare-servlet.sh --dynamic-jsp-file` と `--legacy-jsp-file` で、WAR が指定した `jsp` Servlet のクラスと初期化パラメータの継承、ページ別の `jspFile`、重複・不正なパス・起動後の登録、各 URL からの呼び出しを Tomcat 11 と 9、コア Wasm、WASI HTTP コンポーネントで比較した。`--startup-servlets` では未指定時のクラス名とパスを確認した。WAR 内の JSP 事前コンパイルは第48節を参照。[残課題「JSP の事前変換」](#todo-jsp)。

**✅ `ServletContext.addFilter` の 3 形式を実装・比較済み** `bash tests/compare-servlet.sh --dynamic-filters` と `--legacy-filters` でインスタンス、Class、クラス名からの登録を Tomcat 11 と 9 に対して照合した。通常の Wasm と WASI HTTP コンポーネントで既存フィルターの前後への挿入、URL と Servlet 名の両方に一致する場合の重複排除、引数付きで生成したインスタンスの保持、初期化パラメーター、重複登録、起動後の登録拒否、終了時の destroy と PreDestroy を確認した。

**✅ `ServletContext.addListener` の 3 形式を実装・比較済み** `bash tests/compare-servlet.sh --dynamic-listeners` と `--legacy-listeners` でインスタンス、Class、クラス名による登録を Tomcat 11 と 9 に対して照合した。通常の Wasm と WASI HTTP コンポーネントで初期化、2 回のリクエストをまたぐ状態と通知順、属性変更、セッション生成・ID 変更・破棄、無効な登録の例外、終了時の contextDestroyed と PreDestroy を確認した。クラス名と Class からの生成は配備物内の公開具象クラスで公開の引数なしコンストラクターを持つものが対象。

**✅ 起動時の `ServletRegistration.Dynamic.setServletSecurity` を実装・比較済み** `bash tests/compare-servlet.sh --dynamic-security` と `--legacy-security` で Tomcat 11 と 9 を参照し、各 WAR を通常の Wasm と WASI HTTP コンポーネントで実行した。各 20 リクエストでメソッドごとの許可と拒否、BASIC 認証とロール、HTTPS 転送先、配備記述子との競合、マッピング追加、再設定、起動後の変更拒否を確認した。

**✅ Servlet の旧 API と現行 API の代表例を比較済み** `bash tests/compare-servlet.sh --legacy-api` は旧形式のステータス設定、ラッパー、セッション参照、非推奨の列挙とログ呼び出しを Tomcat 9.0.118 と比較する。`--servlet-api` は Tomcat 11.0.27 でストリームの既定実装、登録情報の RunAs 更新、Cookie の文字列表現を比較する。どちらも通常の Wasm と WASI HTTP コンポーネントで同じ WAR を実行した。Cookie は Tomcat に合わせ、値や属性を文字列表現に含めない。Servlet API 6.1.0 の配布 JAR 単体の出力とは異なる。

**✅ JSON-P と XML の入力を一括転送。** [文書バッファ](../src/runtime_cli/archive/structured.rs) と [文字ストリーム](../src/runtime_cli/archive/structured/output.rs) の `char[]` は、範囲を検査して WasmGC から Rust の格納先へ一括で追記する。UTF-16 のコード単位をそのまま保ち、途中で分割されたサロゲートペアを転送時に置換しない。文字列の復号では `byte[]` の指定範囲を直接読み、入力全体の一時コピーを省いた。

[JSON-P パーサー](../src/runtime_cli/archive/structured/json/parser.rs) も、Reader からの入力を字句解析用バッファへ直接追記する。InputStream からの入力は読み込みごとに WasmGC 配列を参照する。文字コード判定と UTF-32 の端数用には4バイトの固定領域を使い、次回へ持ち越すのは最大3バイト。UTF-8・UTF-16 の分割文字は `encoding_rs` のデコーダーが処理する。字句や解析結果の記憶領域は別に必要となる。

`bash tests/compare-json-values.sh --parser` で [イベントと位置情報](../tests/fixtures/JsonParserProbe.java) および [ストリーム操作](../tests/fixtures/JsonParserStreamProbe.java) を Parsson 1.1.7 と照合した。Rust の開発ビルドで、ASCII 65,536文字の文字列を1個含む JSON 配列を `StringReader` から読み、パーサーの生成、先頭文字列の取得と長さの確認、終了までを測定した。同じ Wasm で変更前後のランタイムを実行順を入れ替えて各2回起動し、各回2回の予熱後に7回計測した。14回の中央値は 95.48 ms から 2.95 ms に短縮した。起動時間と Wasm のコンパイル時間は含まない。

**✅ JSON-P の設定キーの旧名対応を比較済み** `bash tests/compare-json-values.sh --config` で、`javax.json.provider` と `javax.json.JsonConfig.keyStrategy` の読み取り、ファクトリーの設定と重複キーの採用値、両方の名前がある場合の Jakarta 優先、`--no-javax-to-jakarta` による無効化を検査した。OpenJDK 25 と Parsson 1.1.7 の Jakarta 設定を比較基準とした。

**✅ JSON-P の集約処理を両方の名前空間で比較済み** `bash tests/compare-json-values.sh --collectors` で `JsonCollectors` の全 5 メソッドを照合した。配列、オブジェクト、重複キー、独自の下流 Collector、グループの結合、分類関数が null を返した場合の例外を確認した。`bash tests/compare-jakarta-alias.sh` では `javax.json.stream.JsonCollectors` のクラス読み込みと仮想クラスファイルの取得も検証した。

**✅ JSON-P の値と配列を両方の名前空間で比較済み** `bash tests/compare-json-values.sh` で Parsson 1.1.7 と GlassFish javax.json 1.1.4 を参照し、JSON Pointer の既定メソッド、文字列の等価性とハッシュ値、列挙型情報、配列からの変更不可リスト取得と関数による変換を照合した。

**✅ Annotations 3.0 と Inject 2.0 の型を登録し代表例を比較済み** [比較アプリ](../tests/fixtures/JakartaCoreProbe.java) を `bash tests/compare-jakarta-core.sh` で Java 17・21・25 の OpenJDK と照合した。Jakarta 版は 22 型の種別、反復可能な `@Resource`、SQL の既定値、セキュリティ宣言、ライフサイクルのメタデータ、アプリが実装した `Provider.get()`、仮想クラスリソースを検査する。旧 `javax.annotation` 1.2 と `javax.inject` 1 の参照も既定の設定で変換し、旧 API で利用可能な範囲を比較した。`javax.annotation.processing` は変換しない。

**✅ Jakarta の起動クラスの旧名を比較済み** `bash tests/compare-jakarta-alias.sh --entry` で、既知の旧パッケージと配備物から検出した追加パッケージについて、JAR の `Main-Class`、Spring Boot の `Start-Class`、JAR・WAR の `--entry` を旧名で指定し、OpenJDK の出力と比較した。`--invoke` の公開名は指定時の表記を保つ。

**✅ 型の境界と動的メソッド記述子を比較済み** `bash tests/compare-jakarta-metadata.sh` で、Java 8・11・17・21・25 の各設定で `int`・`long`・`boolean` に続く旧名の引数型を変換し、`app.ILjavax.servlet.Marker` のような別パッケージ名を保持することを確認した。`MethodType.fromMethodDescriptorString` で旧名から解決した二次元配列の引数型、戻り値型、再出力した記述子も Jakarta 名で実行した OpenJDK と一致した。

**✅ 新旧の型名を混在させた呼び出しを比較済み** `tests/compare-jakarta-alias.sh` で `javax.example.extension.Widget` と `jakarta.example.extension.Widget` の両方を参照するアプリをコンパイルし、Jakarta 側のみを同梱した。クラスとインスタンスの同一性、キャスト、配列、リフレクションによる引数型・戻り値型の解決を、Jakarta 名に統一して OpenJDK で実行した結果と比較した。

**✅ Annotations・Inject の動的な旧名検索を比較済み** `bash tests/compare-jakarta-core.sh` で OpenJDK 17・21・25 と比較した。ネストした列挙型を含む 20 型について、`jakarta.*` と `javax.*` の両方で実行時に名前を組み立て、`ClassLoader.loadClass`、配列の `Class.forName` と要素型の同一性、仮想 `.class` リソースの取得を確認した。

**✅ Externalizable の両プロトコルを相互比較済み** [比較テスト](../tests/compare-externalizable.sh) で OpenJDK 8・11・17・21・25 と javawc の間でプロトコル 1・2 のバイト列と復元結果を照合した。公開の引数なしコンストラクター、継承した writeExternal と readExternal、自己参照、共有参照、外側の writeObject・readObject の状態復元、プロトコル 2 の未読データを確認した。readResolve による参照の置換、非公開コンストラクターの拒否、コンストラクター内で例外が発生した場合の InvalidClassException の原因も確認した。`--kinds` では Externalizable を実装したレコードと列挙型も OpenJDK 17・21・25 と照合した。

**✅ オブジェクトストリームの置換を相互比較済み** [比較テスト](../tests/compare-object-substitution.sh) で OpenJDK 8・11・17・21・25 と双方向に読み書きし、復元結果とバイト列が一致した。`enableReplaceObject` と `enableResolveObject` で切り替え、クラス固有の置換後に `replaceObject` と `resolveObject` を呼ぶ。

**✅ プロキシのクラス記述子を相互比較済み** [比較テスト](../tests/compare-object-proxy-read.sh) で OpenJDK 25 と javawc の双方から 349 バイトの同一ストリームを読み書きした。`TC_PROXYCLASSDESC` のインターフェース順、`annotateProxyClass` と `resolveProxyClass`、クラスと記述子の同一性、`Proxy.h` からプロキシ自身への循環参照を確認した。プロキシ以外の型と、置換後のハンドラーの型不一致を拒否する。

**✅ 実行時に生成したプロキシの相互読み書きと呼び出しを比較済み** [比較テスト](../tests/compare-object-runtime-proxy.sh) で同じメソッドを持つ 2 個のインターフェースの順番を起動引数で切り替えた。両順序とも OpenJDK 25 と 258 バイトの出力が一致した。復元時にハンドラーを別の Wasm から参照できるよう登録し、呼び出し時に先頭のインターフェースが宣言元になることと、同一プロキシとハンドラーの参照共有を確認した。

**✅ プロキシ生成による Wasm の肥大化を抑制** Java 25 向けに同じ `ObjectStreamRuntimeProxyProbe` の JAR を変換したところ、組み込みインターフェースの投機的な事前生成を省くことで Wasm が 36,387,852 バイトから 2,637,276 バイトに縮小した。インポートは 38,076 件から 1,452 件、定義関数は 111,696 件から 11,142 件に減った。デバッグ版 CLI での主モジュールの AOT キャッシュは約 315 MiB から約 20 MiB に減った。[計測スクリプト](../tests/measure-object-stream.sh) に変更前後の CLI を渡して同一 JAR で比較できる。

**✅ 動的に追加する Wasm の AOT 再利用** クラス定義・リフレクション・プロキシ用の追加モジュールにも、起動時のキャッシュ設定を適用する。Linux 上で [比較テスト](../tests/compare-object-runtime-proxy.sh) に `--check-aot-cache` を指定し、インターフェースの順序を変えた 2 ケースで OpenJDK 25 と直列化結果が一致し、別プロセスで再度読み書きしてもキャッシュのファイル数、inode、サイズ、更新時刻が変わらないことを確認した。書き込みのみの単発計測では、主モジュールと追加 3 件で計 49,524,016 バイト。デバッグ版 CLI の実測は無効時 22.4 秒、初回保存時 25.7 秒、再利用時 4.5 秒。再利用時にも Wasm の生成とクラスローダーへのリンクは必要で、生成される Wasm の種類に応じてディスク使用量は増える。

**✅ クラス記述子の読み書きフック**　[比較テスト](../tests/compare-object-descriptor-hooks.sh) で OpenJDK 8・11・17・21・25 と javawc の出力バイト列および相互読み込みを照合した。標準記述子へのデータ追加、独自 ID と `ObjectStreamClass.lookup` による置換、プロトコル 1 での書き込みフックの省略、読み込みフックが投げる `ClassNotFoundException` の原因保持を確認した。21・25 では `Externalizable` の後続オブジェクトも検証した。

**✅ クラス記述子の注釈を相互比較済み** [比較テスト](../tests/compare-object-annotations.sh) で OpenJDK 8・11・17・21・25 と javawc の両方向で同じバイト列を読み書きした。ObjectOutputStream.annotateClass で書いたデータを ObjectInputStream.resolveClass から読み出し、未消費の注釈を読み飛ばした後も、注釈内とフィールド内で同じ配列への参照を共有する。親クラス、配列、reset 後の再書き込みも検証した。

**✅ 直列化したクラスのパッケージ移行を比較済み** [比較テスト](../tests/compare-object-relocation.sh) で OpenJDK 8・11・17・21・25 と照合した。旧クラスを含まない配備物で resolveClass が同じクラス名の移行先を返すと、配列、自己参照、共有参照、Class オブジェクトが移行先を指す。GetField で取得したクラス記述子には元の名前が残る。クラス名が不一致の場合と null を返した場合の例外型も確認した。

**✅ オブジェクトストリーム内の Jakarta 旧名を比較済み** `bash tests/compare-jakarta-serialization.sh` で OpenJDK 25 が書き出した `javax.*` のデータを読み込み、明示的な `serialVersionUID` を持つ独自クラス、二次元配列、参照の同一性、文字列の保持、`javax.inject.Provider` のクラスオブジェクトを確認した。`--no-javax-to-jakarta` で旧クラスが見つからない場合も OpenJDK と一致した。

**✅ 独自クラスローダーでの Jakarta 旧名対応を比較済み** `bash tests/compare-jakarta-loader.sh` で OpenJDK 25 と比較した。配備した `jakarta.example.extension.Widget` を `javax.*` 名で `URLClassLoader.findClass` と `defineClass`（バイト配列・ByteBuffer）から定義し、同じローダーの `findLoadedClass` と `loadClass` が新旧どちらの名前でも同じ Class を返すことを確認した。`--no-javax-to-jakarta` 指定時の検索失敗とクラス名の不一致も確認した。

**✅ 旧名の絶対パスから仮想クラスを取得** `tests/compare-jakarta-runtime-aliases.sh` の検査を拡張し、Java 8・11・17・21・25 の全設定で 161 型について、引数が一つの `Class.forName` と `Class.getResourceAsStream("/javax/…")` を検証した。新旧のパスで同じリソースとアクセス権を共有する。

**✅ 全登録 Jakarta 型の新旧名を Wasm で検証済み** `bash tests/compare-jakarta-runtime-aliases.sh` で登録型から検査対象を自動抽出し、API クラスを同梱しない JAR を実行する。Java 8・11・17・21・25 の各設定で 14 パッケージの 161 型について、新旧名から取得した Class、配列型の同一性と仮想クラスファイルのバイト列の一致を確認した。全 161 型で旧名から組み立てた MethodType の二次元配列引数と戻り値も Jakarta 側の型に一致した。公開 159 型は旧名でコンパイルしたクラスリテラルと配列リテラルも照合した。パッケージ非公開の JSON 実装 2 型もクラス検索、メソッド記述子、リソース取得で検査する。

**✅ Jakarta の旧名前空間を比較済み** ランタイムに登録した `jakarta.*` 型から `javax.*` の内部名とバイナリ名を自動生成する。Java SE のパッケージは自動生成の対象外とする。`bash tests/compare-jakarta-alias.sh` は旧名でのクラス参照、ジェネリクス、配列、`Class.forName`、`ClassLoader.loadClass`、仮想クラスリソース、`--no-javax-to-jakarta` を検査する。クラスパスの `ServiceLoader` は `META-INF/services` のファイル名と実装クラス名を変換し、新旧両方の名前で登録された実装を一度だけ読み込む。Java SE の `javax.*` と通常の文字列定数は維持する。`all_runtime_jakarta_types_have_javax_aliases` で Java 8・11・17・21・25 の各リリースが登録する全 Jakarta 型について、内部名、バイナリ名、仮想 `.class` パスの変換を検査した。旧 API 固有のシグネチャーや動作互換性は個別に確認する。

**✅ checkcast の例外メッセージを比較済み** `bash tests/compare-runtime.sh --cast-failure` で Java 8・11・17・21・25 の OpenJDK と比較した。アプリのクラス、インターフェース、配列、`java.base`、`java.sql`、null を含む。

**✅ ServletContext.TEMPDIR を自動提供・比較済み** `javawc-cli serve` は配備ごとの専用ディレクトリを `/.javawc-tmp` にマウントし、初期化前に `java.io.File` を登録する。属性の置換・削除は無視する。`bash tests/compare-servlet.sh` の `--tempdir`（Tomcat 11）と `--legacy-tempdir`（Tomcat 9）で、起動時とリクエスト時の同一性、列挙、リクエスト間の読み書き、削除を通常の Wasm と WASI HTTP コンポーネントで確認した。ホスト側でも Unix の権限と通常終了時の残存ファイルの削除を検証した。

**✅ ServletContext.ORDERED_LIBS の新旧名を比較済み** `bash tests/compare-servlet.sh` の `--ordered`（Tomcat 11）と `--legacy-ordered`（Tomcat 9）で、WAR 内の JAR の順序と除外、初期化時のリスト共有、列挙、置換、削除を比較した。`--mixed-ordered` は javawc 側だけ旧名で書き込み、新名で読み取った結果を Tomcat 11 と比較する。通常の Wasm と WASI HTTP コンポーネントで全 6 ケースが一致した。

**✅ パッケージ名を受け取る API の旧名対応を Java 25 で比較済み** `bash tests/compare-jakarta-alias.sh` で、`Package.getPackage`、`ClassLoader.getDefinedPackage`、`Module.isExported`、`Module.isOpen` を検査した。名前付き・自動モジュールの公開範囲、独自パッケージの衝突、変換の無効化を確認した。ランタイムが提供する `jakarta.annotation` についても旧名で同一の `Package` を取得できる。

**✅ 独自 Jakarta API のモジュール間サービス探索を Java 25 で比較済み** `bash tests/compare-jakarta-module-services.sh` で、利用側の `uses` と提供側の `provides` に新旧の名前が混在する両方向、自動モジュールの設定ファイル名と実装クラス名、変換無効時の分離を含む 6 ケースを OpenJDK と照合した。

**✅ モジュールパスでの旧名対応を Java 25 で比較済み** `bash tests/compare-jakarta-alias.sh` で、別モジュールからの直接呼び出し、クラス検索、所属パッケージ、公開と限定的なオープンを照合した。名前付きモジュールと自動モジュールの両方で、既定の変換と `--no-javax-to-jakarta` を確認した。モジュール名は変更しない。

**✅ アノテーションとメソッド参照の新旧名混在を比較済み** `bash tests/compare-jakarta-metadata.sh` で独自 API の Jakarta 版だけを同梱し、旧名で書いた実行時アノテーション、列挙値、クラス配列、メソッド参照、動的な二次元配列の検索を確認した。文字列の旧名は保持する。javawc の Java 8・11・17・21・25 設定で、Jakarta 名に統一して OpenJDK 25 で動かした結果と一致した。

**✅ 配備物内の独自 Jakarta 型の別名を Java 25 で比較済み** 同じテストで、旧名でコンパイルしたアプリに `jakarta.example.extension.Widget` だけを同梱し、Wasm からの直接呼び出し、配列、型引数、動的検索、クラスリソース、クラスパスのサービス登録を確認した。固定の変換規則にない型は、対応する旧名のクラスが同梱されている場合や Java SE のパッケージに属する場合には別名を作らない。

**✅ WAR の独自 Jakarta 型を旧名で起動・検証済み** `bash tests/compare-jakarta-war.sh` で、`jakarta.example.extension` の実装だけを配備し、`javax.example.extension` の旧名を `--servlet`、初期化プロバイダー、`@HandlesTypes`、実装インターフェイス、`web.xml` の Servlet と起動コールバックに指定した。通常の Wasm と WASI HTTP コンポーネントの HTTP 応答で初期化状態を確認した。`--no-javax-to-jakarta` では未同梱の旧 Servlet クラスが解決されないことも確認した。

<a id="scope-lifecycle"></a>

**✅ Servlet の生成と破棄の代表例を比較済み** [比較用 WAR](../tests/fixtures/ServletLifecycleProbe.java) で Servlet、Filter、Listener の `@PostConstruct` と、恒久的な `UnavailableException` による Servlet の `destroy()` と `@PreDestroy` の順序を Tomcat 11 と照合した。`bash tests/compare-servlet.sh` の `--lifecycle`、`--lifecycle-complete`、`--lifecycle-xml`、`--legacy-lifecycle` で通常の Wasm と WASI HTTP コンポーネントを検査する。最後のケースは Servlet 2.5 と Annotations 1.2 の `javax.*` 版を使う。停止時は Filter の `destroy()`、その `@PreDestroy`、Listener の `contextDestroyed()`、その `@PreDestroy` が順に一度ずつ呼ばれる。メタデータ完結指定ではアノテーションの二つを省く。4構成とも両出力で照合した。[残課題「Servlet のライフサイクル」](#todo-lifecycle)。

Servlet は引き続き別途提供する。各仕様の動作確認とプロファイル全体の TCK 検証は別に記録する。

### Java SE の実装と比較

- ✅ [Java 25 の直接呼び出し比較](../tests/compare-lang-runtime.sh)で `SwitchBootstraps` の型・列挙スイッチ、`StringConcatFactory` の定数・引数の連結、`ReflectPermission` と `AccessibleObject.setAccessible` の一括設定、`BufferPoolMXBean` の直接バッファと JMX 参照が一致。バッファ解放分の減算は未対応。
- ✅ [ModuleDescriptor.Builder](../tests/compare-module-builder.sh) の生成、指令、バージョン、再利用時の独立性と例外を比較した。[Finder の合成](../tests/fixtures/ModuleCompositionProbe.java)、ResolvedModule の同一性とハッシュ、[記述子と指令の文字列表現](../tests/fixtures/ModuleTextProbe.java)も比較済み。
- ✅ [Configuration.resolve と resolveAndBind](../tests/fixtures/ModuleBindProbe.java) で親構成を含む依存関係、静的・推移的な読み取り、サービスプロバイダーの連鎖、循環依存の例外を OpenJDK 25 と比較。公開宣言は 19 型・136 メソッドとコンストラクター・12 フィールドが一致。
- ✅ [子レイヤーの生成](../tests/fixtures/ModuleLayerProbe.java)を単一・複数・アプリ指定ローダーで比較。読み取り、公開、開放の変更は各レイヤーのモジュールに限定する。独自 ModuleReader からのクラス定義と別レイヤーをまたぐローダーの重複検査は未対応。
- ✅ [モジュール解決の検査](../tests/fixtures/ModuleExportsProbe.java)で同名モジュールの重複、ローカルパッケージとの衝突、限定公開、自動モジュール、サービス型へのアクセスと任意依存の例外を OpenJDK 25 と比較。

**✅ Open MBean の配列の共変性**　`tools/low-load bash tests/compare-runtime.sh --jmx-open` で [JmxOpenProbe](../tests/fixtures/JmxOpenProbe.java) を OpenJDK 25 と比較した。`ArrayType.isValue` の多次元配列と null の扱い、`CompositeDataSupport` への `Integer[]` の引き渡し、`CompositeDataSupport[]` の一括登録、`Integer[]` による検索・削除を確認した。

**✅ RMIConnectorServer の転送先**　[JmxRmiForwarderProbe](../tests/fixtures/JmxRmiForwarderProbe.java) で 2 段の MBeanServerForwarder を設定し、新規接続からの呼び出し順、null 指定、接続 ID と接続先の表示形式を OpenJDK 25 と比較した。再実行は `tools/low-load bash tests/compare-jmx-rmi-forwarder.sh`。

**✅ RMIConnection の通知取得**　[JmxRmiBufferProbe](../tests/fixtures/JmxRmiBufferProbe.java) で複数リスナーへの配信、フィルターの直列化、部分登録の取り消し、再取得、待機、解除、1,005 件の通知での上書き、切断後の戻り値を OpenJDK 25 と比較した。再実行は `tools/low-load bash tests/compare-jmx-rmi-buffer.sh`。現状は接続単位で 1,000 件を保持する。

**✅ RMIConnector の直接接続**　[JmxConnectorClientProbe](../tests/fixtures/JmxConnectorClientProbe.java) で環境マップの検証と読み取り時点、認証情報の優先順位、接続・切断の通知、MBean の生成・属性操作・メソッド呼び出し・検索・登録解除を OpenJDK 25 と比較した。再実行は `tools/low-load bash tests/compare-jmx-connector-client.sh`。URL からの接続先探索、クライアントの自動通知取得、自動再接続は未完。

**✅ MBean の生成とドメイン列挙**　[JmxCreationProbe](../tests/fixtures/JmxCreationProbe.java) で `MBeanServer.instantiate` の 4 形式、ローカルおよびプロセス内の RMI 経由の `createMBean`、名前付きローダー、基本型と参照型を含むコンストラクター、失敗時の例外変換、登録解除に伴う `getDomains` の変化を OpenJDK 25 と比較した。再実行は `tools/low-load bash tests/compare-jmx-creation.sh`。

**✅ 組み込み JSSE のプロバイダー選択**　`tools/low-load bash tests/compare-jsse-services.sh --builtin` で OpenJDK 8・11・17・21・25 と既定のコンテキスト、登録解除後の参照、再検索時の例外を比較した。配備物に独自 SPI がない場合も組み込みファクトリーを仮想呼び出しの対象に残す。Java 25 では [TLS レコード比較](../tests/compare-tls-records.sh) で PKCS#12 の読み込みから TLS 1.2・1.3 の通信まで確認した。

**✅ JSSE のプロバイダー選択と SPI 呼び出し**　[JsseServicesProbe](../tests/fixtures/JsseServicesProbe.java) で `SSLContext`、`KeyManagerFactory`、`TrustManagerFactory` の登録順、名前指定、未登録のプロバイダーの直接指定、protected コンストラクター、登録解除後の呼び出しを OpenJDK 25 と比較した。組み込みの鍵マネージャーで `KeyStoreBuilderParameters` を使う経路は未対応。

**✅ TLS の名前付きグループと署名方式**　[比較スクリプト](../tests/compare-tls-records.sh) の `--negotiation` と `--sockets` で Java 21・25 の TLS 1.2・1.3 を比較した。共通の方式がある場合、グループ不一致、署名方式不一致を確認した。セッション再利用時はクライアント・サーバーとも指定したグループと署名方式を区別する。

- [ ] `JAVAWC_TLS_CERTIFICATE=pkcs1 tools/low-load bash tests/compare-tls-records.sh --sockets` で、OpenJDK 25 クライアントが証明書署名に RSA-PSS SHA-256 のみを提示したとき、SHA384withRSA の自己署名証明書を使う javawc サーバーは TLS 1.2 接続を拒否する。OpenJDK 同士との差を [互換性文書](COMPATIBILITY.md) に記録した。

**✅ TLS 設定の保存と取得**　[SSL 設定](../tests/compare-ssl-config.sh) と [名前付きグループ](../tests/compare-ssl-parameters-names.sh) を OpenJDK 25 と比較した。SSL 例外の原因、エンジン状態の列挙型、セッション作成フラグ、配列のコピー、制約の受け渡しを確認した。

**✅ TLS 接続時の名前による制約**　[比較テスト](../tests/compare-tls-records.sh) の `--constraints` でプロトコルと暗号スイートの拒否・代替選択を OpenJDK 8・11・17・21・25 と比較した。`--negotiation` で明示指定のグループと署名方式を OpenJDK 21・25、`--sockets` で双方の暗号スイート拒否を OpenJDK 25 と比較した。

**✅ HttpClient の TLS 制約**　[HTTPS 比較](../tests/compare-http-tls-constraints.sh) で、同期・非同期の HTTP/1.1 送信、プロトコルと暗号スイートの拒否・代替選択、接続の再利用と切断後の制約変更、独自の `X509ExtendedTrustManager` との併用を OpenJDK 11・17・21・25 と比較した。既存の Wasm はコールバックを追加するため再コンパイルが必要。

**✅ TLS の既定候補とアルゴリズム名による制約**　[エンジン比較](../tests/compare-tls-records.sh) で OpenJDK 8・11・17・21・25 の制約呼び出しと接続結果を確認した。Java 8 はグループと署名方式の判定に JCA のアルゴリズム名を使う。Java 21・25 では既定候補の拒否と代替選択も比較した。制約を指定した接続には [javawc の既定候補](../src/wasm/archive_runtime/tls_algorithms.rs) を使い、指定しない接続には OpenSSL の既定値を使う。

**✅ TLS の EC・RSA-PSS パラメーター**　[エンジン比較](../tests/compare-tls-records.sh) で EC の名前・体・生成点と DER、Java 11 以降の RSA-PSS のダイジェスト・MGF1・ソルト長と DER を確認した。Java 21・25 では候補の拒否と代替選択を比較した。[HTTPS 比較](../tests/compare-http-tls-constraints.sh) では OpenJDK 11・17・21・25 の同期・非同期送信でパラメーターに基づく拒否と別候補での接続を確認した。

**✅ 有限体 DH の制約判定**　[SSLEngine](../tests/compare-tls-records.sh) の `--constraints` で OpenJDK 8・11・17・21・25 と RFC 7919 の5群のビット数、生成元、秘密値長、DER のハッシュ、DHE の接続・拒否を比較した。[HTTPS](../tests/compare-http-tls-constraints.sh) は OpenJDK 11・17・21・25 の同期・非同期で接続、全群拒否、2048 ビットの群と鍵を拒否するポリシーを確認した。TLS 1.2 の接続先の群はランタイムでも直接照合しているため、パラメーターだけを拒否して鍵を許可した場合は OpenJDK より厳しくなる。

**✅ 明示した鍵ストアの証明書制約**　[証明書比較](../tests/compare-tls-certificate-constraints.sh) で OpenJDK 8・11・17・21・25 と、中間認証局とサーバー証明書の鍵用途、署名検証に使う発行者鍵、拒否時の呼び出し回数と接続結果を照合した。信頼済みルートは検査対象から除く。[HTTPS 比較](../tests/compare-http-tls-constraints.sh) は OpenJDK 11・17・21・25 で同期・非同期の許可と拒否を確認した。HTTP 送信単位では呼び出し回数が変動するため、鍵用途と判定結果を比較する。

**✅ PKIX パラメーター指定時の鍵制約**　[証明書比較](../tests/compare-tls-certificate-constraints.sh) で OpenJDK 8・11・17・21・25 と、相手が提示した経路と `CertStore` から中間証明書を補った経路の両方を照合した。後者は選択された信頼アンカーの発行者鍵も検査する。構築経路を拒否した場合、OpenJDK は再試行することがあるため、判定の種類と接続結果を比較した。[HTTPS 比較](../tests/compare-http-tls-constraints.sh) は Java 11・17・21・25 の同期・非同期送信で PKIX 指定時の許可と拒否を確認した。

**✅ 既定の信頼ストアと鍵制約**　[SSLEngine](../tests/compare-tls-certificate-constraints.sh) で既定のコンテキスト、信頼マネージャー配列が null の場合と空の場合を OpenJDK 8・11・17・21・25 と照合した。[HttpClient](../tests/compare-http-tls-constraints.sh) の同期・非同期通信でも、既定のコンテキストと null 指定時の証明書の許可・拒否が OpenJDK 11・17・21・25 と一致した。

**✅ RSA-PSS 証明書の署名パラメーター**　[証明書比較](../tests/compare-tls-certificate-constraints.sh) で署名用 SHA-256、MGF1 用 SHA-384、ソルト長 24 バイトを指定し、鍵ストアと PKIX の両経路で OpenJDK 8・11・17・21・25 と照合した。署名パラメーターの DER とソルト長に基づく接続拒否も確認した。

**✅ JSSE の PKIX 代替経路探索**　[証明書比較](../tests/compare-tls-certificate-constraints.sh) で同じ公開鍵に対して SHA-384 と SHA-512 で署名した中間証明書を別々のストアに置き、片方だけを拒否すると接続に成功し、両方を拒否すると失敗することを OpenJDK 8・11・17・21・25 と照合した。探索順とコールバック回数は異なる場合がある。循環を避け、探索は 10 万ステップまでとする。

**✅ SSLEngine の一時公開鍵の検査**　[比較テスト](../tests/compare-tls-records.sh) の `--constraints` で双方の TLS 1.2 DHE・ECDHE と TLS 1.3 について、最初の公開鍵の種類・形式と許可・拒否の結果を OpenJDK 8・11・17・21・25 と照合した。`--negotiation` では Java 21・25 で P-256 の曲線と公開鍵座標も取得した。TLS 1.3 で提示される鍵の数と検査回数は一致しない場合がある。

**✅ SSLSocket と HttpClient の一時公開鍵の検査**　[ソケット比較](../tests/compare-tls-records.sh) の `--sockets` では OpenJDK 21・25 と TLS 1.2・1.3 のクライアント・サーバーの両側で明示的な接続と初回入出力時の拒否を確認した。[HTTP 比較](../tests/compare-http-tls-constraints.sh) では OpenJDK 11・17・21・25 と同期・非同期の接続を照合した。拒否したリクエストがサーバーに届かず、同じクライアントの次の接続で再検査されることも確認した。TLS 1.2 のソケットと HTTPS クライアントでは OpenSSL のハンドシェイク完了後、セッション公開とアプリケーションデータ送信の前に検査する。

**✅ TLS 1.3 サーバーの複数の鍵候補**　[比較テスト](../tests/compare-tls-records.sh) で OpenJDK 21・25 の ClientHello に含まれる X25519 と P-256 を検査した。`--negotiation` では SSLEngine が各鍵を一度ずつ検査し、片方を拒否すると ServerHello で残りの鍵を選択することを確認した。`--sockets` では SSLSocket で同じ選択結果と、両方を拒否した場合の接続失敗を確認した。ハイブリッド鍵はこの候補検査の対象外。
- [ ] RSA-PSS 以外の証明書署名パラメーターの扱いを確認する。

**✅ SSLEngine と複数の NIO バッファー**　[比較テスト](../tests/compare-tls-records.sh) の `--vectors` で TLS 1.2 の入力の結合と出力の分割、直接バッファーとヒープ上のバッファーの併用、位置の更新、同一バッファーの重複指定、範囲外や読み取り専用の引数を OpenJDK 8・11・17・21・25 と比較した。

**✅ TLS セッションの新規作成禁止**　[比較テスト](../tests/compare-tls-records.sh) の `--creation` と `--sockets` で TLS 1.2・1.3 の接続拒否、正常切断後の再開、接続先ポートやサーバーコンテキスト変更時の拒否、待ち受けソケットからの設定継承を OpenJDK 25 と比較した。正常切断せずにエンジンを破棄した後の連続再開と、明示的な無効化後の拒否も `--creation` で OpenJDK 8・11・17・21・25 と比較した。

**✅ XML 署名の処理結果**　[署名結果の比較](../tests/fixtures/XmlSignatureResultsProbe.java) で OpenJDK 25 と例外の原因、スタックトレースの出力先、鍵選択結果、正規化済みデータの取得を比較した。`javax.xml.crypto.dsig.cacheReference` を有効にし、保持した入力から再計算した SHA-256 が署名内のダイジェスト値と一致することも確認した。

**✅ XML 署名のデータとプロバイダー選択**　`tests/compare-xml-crypto.sh` でコンテキスト、XMLObject・Manifest、TransformService の探索、Security のプロバイダー登録順・重複・削除を OpenJDK 25 と比較した。任意の XMLObject の署名への書き出しと独自 URI 参照解決は未完。

**✅ JNDI と LDAP 制御**　`tests/compare-jndi-ldap.sh` でページング・ソートの BER、異常な応答、StartTLS の OID 検証、アプリ内のディレクトリ用ファクトリーとビルダーを OpenJDK 25 と比較した。LDAP 接続はアプリ提供のプロバイダーに委譲する。

**✅ JMX/RMI のプロセス内呼び出し**　`tests/compare-jmx-rmi.sh` で接続の生成・終了、MBeanServer への委譲、RemoteRef 呼び出しと例外変換を OpenJDK 25 と比較した。外部レジストリへの登録とプロセス間通信は未完。

**✅ JMX の管理インターフェイスとクエリを OpenJDK 25 と比較済み**　[標準 MBean](../tests/compare-jmx-wrapper.sh) の実装差し替え・メタデータ・通知、[サーバーの構築](../tests/compare-jmx-delegate.sh) とデリゲートの通知順序、[検索式](../tests/compare-jmx-query.sh) の属性・演算・パターン照合と評価時のサーバー設定、[権限値](../tests/compare-jmx-permission.sh) の包含判定・集合を確認した。リモートへの検索式の直列化、複合式の文字列表現、複雑な MXBean 型変換は残っている。

**✅ JMX の値とストリームを OpenJDK 25 と比較済み**　[フィールド](../tests/compare-jmx-fields.sh) で `ObjectName.WILDCARD` と継承した `MBeanFeatureInfo` のフィールド、[属性リスト](../tests/compare-jmx-attribute-list.sh) で `asList()` 前後の型検査と検索式の例外、[メタデータ](../tests/compare-jmx-metadata.sh) で等価性・ハッシュ値・文字列化を確認した。[復元テスト](../tests/compare-jmx-deserialize.sh) は `MBeanServer.deserialize` の 3 形式でローダーの選択、プリミティブの読み出し、不正なストリームと引数の検証順を確認した。

**✅ JMX の通知と RMI の終了処理**　OpenJDK 25 と [StandardEmitterMBean](../tests/compare-jmx-wrapper.sh) の送信先に応じた例外メッセージ、[RMIConnector](../tests/compare-jmx-connector-client.sh) の接続破棄済みの場合の正常終了、I/O 失敗後の再試行、通知順序と連番を照合した。

**✅ JNDI の設定値と LDAP 名**　OpenJDK 25 と [文字列以外のファクトリー設定での例外](../tests/fixtures/JndiFactoryProbe.java) および [LDAP 名の引用符・エスケープ・末尾の空白](../tests/fixtures/JndiLdapProbe.java) を比較した。

**✅ Open MBean のレコードアクセサー**　[OpenJDK 21・25 との比較](../tests/compare-jmx-open-values.sh) で、`CompositeDataInvocationHandler` が `getValue` を含むレコードのコンポーネント名をそのまま使用し、別途定義した getter を除外することを確認した。

**✅ JMX の式と RMI スタブの検査**　OpenJDK 25 と [演算子の優先順位と括弧](../tests/fixtures/JmxQueryProbe.java)、[認証情報を渡す前のスタブ検査と接続時の設定上書き](../tests/fixtures/JmxConnectorClientProbe.java) を比較した。SSL の UnicastRef2 によるプロセス間接続は未対応。

**✅ LDAP の符号処理と JNDI の URL 参照**　[OpenJDK 25 との比較](../tests/compare-jndi-ldap.sh) でページ件数・ソート結果の符号、URL 候補の選択、呼び出し元の引き渡し、候補がすべて失敗した場合のファクトリー選択を確認した。通常の NamingManager からもディレクトリ用プロバイダーを利用できる。

**✅ JMX の操作情報と Open MBean の型検査**　OpenJDK 25 と [StandardMBean](../tests/compare-jmx-wrapper.sh) の `getImpact(null)` と通常の操作情報、[CompositeDataInvocationHandler](../tests/compare-jmx-open-values.sh) の空または null の値に対する戻り型検査を比較した。未対応のパラメーター化型、比較できない SortedSet の要素型と SortedMap のキー型で `OpenDataException` を確認した。

**✅ JMX のメタデータ・複合データ・接続属性**　OpenJDK 25 と [注釈の値変換](../tests/compare-jmx-metadata.sh)、[列挙型とインターフェイスの配列](../tests/compare-jmx-client.sh)、[RMI 接続属性](../tests/compare-jmx-rmi.sh) を比較した。ネストした注釈は拒否し、配列要素の null を保持する。接続属性は非公開設定と直列化の成否で絞り込む。別プロセスへの通信はこの比較に含めない。

**✅ JNDI の初期コンテキスト生成**　[LDAP とディレクトリの比較](../tests/compare-jndi-ldap.sh) で OpenJDK 8・11・17・21・25 と照合した。`NamingManager.getInitialContext` は Java 8 では毎回ファクトリーを生成し、11 以降では同じプロバイダーのファクトリーを再利用する。呼び出しのたびにその時点の環境を渡す。

**✅ JNDI の継続処理と LDAP ソート制御**　[OpenJDK 25 との比較](../tests/compare-jndi-ldap.sh) で URL の解決、継続先の Context の再利用、環境の複製と例外の引き渡し、属性 ID が null の場合の BER 符号化と不正な配列の例外を確認した。

**✅ JMX のローカル呼び出し**　[JmxClientProbe](../tests/fixtures/JmxClientProbe.java) で MXBean 判定、複合データの読み取り、プロキシの属性・操作と通知情報を OpenJDK 25 と比較した。入れ子のインターフェイスと列挙型への変換、両者の一次元配列での null 要素の保持も確認した。同じテストで `List<T>`、`Set<T>`、`SortedSet<T>` の復元、リストの順序・重複・null、集合の重複時の例外を OpenJDK 11・17・21・25 と比較した。同じ4バージョンで `TabularData` から `Map<K,V>` と `SortedMap<K,V>` への復元、列挙型キー、複合データと null の値、行順・キー順、重複キーの例外も確認した。一般の MXBean 型変換は未完。

**✅ Open MBean の再帰的な型変換**　[JmxClientProbe](../tests/fixtures/JmxClientProbe.java) で `List<List<State>>`、`State[][]`、`List<Map<State, Detail>>`、`Map<State, List<State>>` の復元を OpenJDK 11・17・21・25 と比較した。空の配列と null 要素の保持も確認した。

**✅ Open MBean の変換エラー**　[比較テスト](../tests/compare-jmx-open-values.sh) で OpenJDK 8・11・17・21・25 の動作と照合した。`List<State>[]` では null はそのまま返し、非 null 値は `ClassCastException` になる。未知の列挙定数や異なる型は `InvalidObjectException` の原因とメッセージを確認した。空のリストと null の場合もワイルドカードを検査する。型引数を省いた List の例外は 8・11・17 と 21・25 で異なり、比較は例外型を対象とした。

**✅ JMX の注釈と公開属性**　[メタデータ](../tests/compare-jmx-metadata.sh) ではコンストラクター・操作・属性の `@DescriptorKey` と読み書きの注釈値の矛盾、[RMI](../tests/compare-jmx-rmi.sh) では非公開属性の完全一致、前方一致、既定リストの置換を OpenJDK 25 と比較した。クラス・列挙型の配列を文字列配列に変換する処理、RMI の文字列以外の設定キーの拒否、クライアント設定の上書き後もサーバー設定が変わらないことも確認した。別プロセスとの RMI 接続は未対応。

**✅ JMX の引数メタデータ**　[比較テスト](../tests/compare-jmx-metadata.sh) で、メソッドとコンストラクターの各引数から `@DescriptorKey` を読み取る処理を OpenJDK 8・11・17・21・25 と比較した。注釈のない引数、メソッド本体と引数で異なる値、外側の変数を参照するローカルクラスのコンストラクターも確認した。

**✅ LDAP と JNDI の例外・検索処理**　[比較テスト](../tests/compare-jndi-ldap.sh) で LDAP のソート結果に対する例外型と説明、URL コンテキストのパッケージ検索順と戻り値の型検査、InitialContext が文字列や Name の先頭要素のスキームを使って検索先を選ぶ動作を OpenJDK 25 と比較した。

**✅ JSSE の設定とヘッドレス印刷**　`tests/compare-jsse-contracts.sh` で JSSE の SPI と HTTPS サブクラスの既定値・個別設定、`tests/compare-print-reasons.sh` で印刷状態の理由と重大度別のビューを OpenJDK 25 と比較した。

**✅ サービス探索と並行処理**　アーカイブ内のサービス探索、Observer、完了キュー、StampedLock とそのビューを比較した。再実行は `tests/compare-util-services.sh`、`tests/compare-util-spi.sh`、`tests/compare-stamped-lock.sh` をそれぞれ `tools/low-load bash` で行う。

**✅ クラスファイルとシンボル参照**　定数プールの型付き値、メソッドハンドルの種類と解決、クラス属性を OpenJDK 25 と比較した。`tests/compare-opcodes.sh` の `--pool-values`、`--handle-kinds`、`--symbolic-handles`、`--class-attributes` が対象。

**✅ 注釈処理と外部関数のメタデータ**　プロセッサーの既定値・診断、Linker の ABI 情報・オプションとシンボル探索を比較した（`tests/compare-runtime.sh` の `--processing` と `--foreign-linker`）。変換時の注釈処理やホストのネイティブ関数呼び出しは行わない。

**✅ 暗号パラメーターと TLS 接続**　`tests/compare-cipher-specs.sh` と `tests/compare-key-generator.sh` で暗号パラメーター、鍵生成、KEM の値を比較した。`tests/compare-ssl-rmi-handshake.sh` では TLS 1.2・1.3 の OpenJDK 25 と javawc の相互接続、javawc 同士の接続、証明書がない場合を確認した。

**✅ 時刻変更の年次規則を比較済み。** [ZoneRuleProbe](../tests/fixtures/ZoneRuleProbe.java) で月末からの逆算、曜日指定、24 時、標準時・現地時刻・UTC の補正、うるう年、例外を OpenJDK 8・11・17・21・25 と比較した。再実行は `tools/low-load bash tests/compare-runtime.sh --zone-rule`。

**✅ Instant の書式と解析を比較済み。** [InstantFormatterProbe](../tests/fixtures/InstantFormatterProbe.java) で `ISO_INSTANT`、`appendInstant`、うるう秒、秒未満の桁数を OpenJDK 8・11・17・21・25 と比較した。再実行は `tools/low-load bash tests/compare-runtime.sh --instant-formatter`。

**✅ 日時の数値記号**　[DecimalStyleProbe](../tests/fixtures/DecimalStyleProbe.java) で `DecimalStyle` の取得と変更、`DecimalFormatSymbols` の番号体系指定、日時と ISO 週日の書式変換・解析を OpenJDK 8・11・17・21・25 と比較した。記号の参照データは [decimal-numbering.py](../tools/decimal-numbering.py) で更新する。

**✅ 日時の符号と出力先**　[SignStyleProbe](../tests/fixtures/SignStyleProbe.java) で `appendValue` の符号 5 種類、桁数、隣接する月日の読み取り、週年、エラー位置を比較した。[FormatToProbe](../tests/fixtures/FormatToProbe.java) で `formatTo` の追記、独自の出力先、I/O 例外の原因保持を確認した。比較対象は OpenJDK 8・11・17・21・25。

**✅ 暦別の日時生成**　[CalendarFactoryProbe](../tests/fixtures/CalendarFactoryProbe.java) で和暦、民国暦、タイ仏暦、ヒジュラ暦の日時変換、ヒジュラ暦のうるう年、暦のメソッドとコンストラクターの宣言を OpenJDK 8・11・17・21・25 と比較した。

**✅ JavaBeans の永続化デリゲート選択**　[BeanDelegateMetadataProbe](../tests/fixtures/BeanDelegateMetadataProbe.java) で `BeanDescriptor` の指定に従ったコピー、エンコーダーごとの登録の優先、不正な属性値での `ClassCastException` を OpenJDK 25 と比較した。

**✅ 名前付きクラスローダーの検証**　[NamedLoaderValidationProbe](../tests/fixtures/NamedLoaderValidationProbe.java) で `ClassLoader` と `URLClassLoader` の null、空文字、空白、通常の名前と引数の検証順を OpenJDK 25 と比較した。

**✅ ISO 週と四半期**　[IsoFieldsProbe](../tests/fixtures/IsoFieldsProbe.java) と [IsoFieldFormatterProbe](../tests/fixtures/IsoFieldFormatterProbe.java) で 4 フィールドの取得と調整、週年の境界、3 種類の日付解決、書式の往復を OpenJDK 8・11・17・21・25 と比較した。

**✅ 通日・日付調整とフィールド名**　[JulianFieldProbe](../tests/fixtures/JulianFieldProbe.java) でユリウス日、修正ユリウス日、Rata Die の読み書き、範囲、和暦を含む解決を確認した。[TemporalOperatorProbe](../tests/fixtures/TemporalOperatorProbe.java) で `ofDateAdjuster`、7 ロケールの `ChronoField` 表示名、`UnsupportedTemporalTypeException` の原因保持を確認した。いずれも OpenJDK 8・11・17・21・25 と比較済み。

**✅ 月・曜日と日時の境界値**　[CalendarEnumProbe](../tests/fixtures/CalendarEnumProbe.java) と [OffsetBoundsProbe](../tests/fixtures/OffsetBoundsProbe.java) を OpenJDK 8・11・17・21・25 と比較した。月・曜日の循環演算、日付調整、フィールドとクエリ、年とオフセット付き日時の上下限、カスタム時計の同一性、ゾーンの正規化と表示名を確認した。表示名は各版 25 ロケールタグを収録し、比較にはルート・米国・日本・フランスを使用した。

**✅ ロケール・通貨・タイムゾーンの列挙**　`--available-streams` で OpenJDK 8・11・17・21・25 のタイムゾーン ID と標準時オフセット、地域 ID 集合、Java 21 以降のロケール、Java 25 の通貨とタイムゾーンのストリームを照合した。標準時オフセットは参照 JDK ごとの値を保存し、日時指定時は Jiff の規則を使う。データベースの更新時期が違う場合の日時計算には差が残る。

**✅ JavaBeans の参照共有**　[BeanPersistenceGraphProbe](../tests/fixtures/BeanPersistenceGraphProbe.java) と [BeansEncoderProbe](../tests/fixtures/BeansEncoderProbe.java) で、既存の子の再利用、参照共有、循環参照、null への更新、`@Transient` による除外を OpenJDK 8・11・17・21・25 と照合した。

**✅ java.lang のパッケージ情報**　[PackageProfileProbe](../tests/fixtures/PackageProfileProbe.java) で Java 8 の `java.*` の仕様情報と `isCompatibleWith`、Java 9 以降の `definePackage` の名前のインターンを確認した。比較対象は OpenJDK 8・11・17・21・25。実装ベンダーと実装バージョンには JavaWC の値を使い、比較では値の有無を確認した。

**✅ JavaBeans のコンストラクター引数**　Java 8・25 設定で [DefaultPersistenceDelegate](../tests/compare-bean-persistence.sh) の引数取得失敗時の例外通知、null の保持、後続引数の読み取りを OpenJDK 25 と照合した。

**✅ java.lang の追加比較**　[Runtime.Version](../tests/compare-runtime-version.sh) の解析、比較、ハッシュ値、例外型を Java 11・17・21・25 設定で照合した。Java 25 設定では [Enum、System、SecurityManager、例外](../tests/compare-lang-core.sh) の比較で、リフレクション経由の配列コピーや呼び出し元クラスの取得も確認した。

**✅ [StrictMath.log10 と Math・StrictMath の log1p](../tests/compare-math-rounding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 指数部と仮数部を分けた常用対数の計算と、1 を足すときの丸め誤差補正を Rust で実装した。−1 の前後、符号付きゼロ、非正規化数、最大有限値、無限大、NaN を含めて `Double.doubleToLongBits` の結果を照合した。

**✅ [Math・StrictMath の sinh と cosh](../tests/compare-math-rounding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 非正規化数、計算式を切り替える境界、オーバーフロー直前と直後の値をビット単位で確認した。

**✅ [Math.tanh と StrictMath.tanh](../tests/compare-math-rounding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 絶対値 1 と 22 の前後、非正規化数、無限大、NaN で丸め結果を照合した。

**✅ [Math.hypot と StrictMath.hypot](../tests/compare-math-rounding.sh) を OpenJDK 8・11・17・21・25 と比較済み。** Rust で FdLibm のスケーリングと分割計算を実装し、非正規化数、極端な大小の値、無限大、NaN を含む結果を照合した。

**✅ [立方根の丸め](../tests/compare-math-rounding.sh) を OpenJDK 8・25 と比較済み。** Rust で FdLibm の中間丸めを再現。非正規化数、完全立方数の前後、符号付きゼロなどで `StrictMath.cbrt` のビット一致を確認した。`Math.cbrt` は Java 25 の組み込み演算と最下位ビットが異なる例があり、有限の非ゼロ値は有理数で許容誤差 1 ulp 以内を検証した。

**✅ [符号なし整数の範囲指定パース](../tests/fixtures/UnsignedSliceProbe.java) を OpenJDK 11・17・21・25 と比較済み。** `Integer.parseUnsignedInt` と `Long.parseUnsignedLong` が `CharSequence` から直接読み取る。独自実装の呼び出し順、桁あふれ、不正文字、範囲外、基数、例外メッセージ、リフレクション経由の結果を `bash tests/compare-runtime.sh --unsigned-slice` で照合した。

**✅ [StringBuilder・StringBuffer の部分文字列](../tests/fixtures/BuilderSliceProbe.java) と[検索](../tests/fixtures/StringBuilderSearchProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --builder-slice` で `substring` と `subSequence` の各版420ケースを照合した。空文字列の参照同一性、範囲外の例外、元のバッファ変更後の内容に加え、検索開始位置や短縮後の検索結果も確認した。

**✅ [StringBuilder・StringBuffer の読み取り](../tests/fixtures/BuilderReadProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `codePointAt`、`codePointBefore`、`codePointCount`、`offsetByCodePoints`、`getChars` が内部配列を直接参照する。各324ケースで、短縮後のサロゲート、範囲外の例外、転送先の内容などを `bash tests/compare-runtime.sh --builder-read` で照合した。

**✅ [StringBuilder・StringBuffer の CharSequence 挿入と追記](../tests/fixtures/BuilderSequenceMutationProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 自分自身の挿入、容量拡張、UTF-16 への切り替え、範囲外、読み取り途中の例外を含む各76ケースで、文字列、長さ、容量、呼び出し順を照合した。再検証には `bash tests/compare-runtime.sh --builder-sequence-mutation` を使う。

**✅ 数値と文字列の追加比較**　Java 8・25 設定の [Math・StrictMath](../tests/compare-math-rounding.sh) と [ラッパー型](../tests/compare-boxed-extra.sh)、Java 8・11・25 設定の [StringBuilder・StringBuffer・CharSequence](../tests/compare-builder-extra.sh) を OpenJDK 25 と照合した。超越関数のビット単位での一致には制約がある。

**✅ ProcessBuilder.startPipeline**　Java 11・25 設定で [パイプ接続と失敗時の後処理](../tests/compare-process-pipeline.sh) を OpenJDK 25 と比較した。1 MiB の転送、標準エラーの統合、途中のリダイレクト制約と起動失敗を確認した。

**✅ JavaBeans XML の相互運用**　Java 8・25 設定で [javawc が出力した XML を OpenJDK 25 で復元](../tests/compare-bean-xml-writer.sh)し、[OpenJDK 25 が出力した XML を javawc で復元](../tests/compare-bean-xml-reader.sh)した。Bean の循環参照、共有参照、配列、リスト、制御文字、複数ルート、例外通知後の読み取り、SAX ハンドラーを確認した。独自の永続化デリゲートによる出力や文字コード別の処理には制約がある。

**✅ Process と ProcessHandle の終了通知**　[比較テスト](../tests/compare-process-on-exit.sh)で Java 11・25 設定の同時登録、個別キャンセル、時間制限付き取得、終了後の再登録を OpenJDK 25 と照合した。ProcessHandle は 10 ミリ秒間隔で状態を確認する。

**✅ 親のモジュールを参照する子レイヤー**　[比較テスト](../tests/compare-module-controller.sh)で Java 11・25 設定の 6 つの定義メソッド、親リストの保持、継承したモジュールの検索、権限のない変更の拒否を確認した。新しい名前付きモジュールの動的定義と外部パスの探索は未対応。

**✅ EventHandler のイベント転送**　[比較テスト](../tests/compare-bean-event-handler.sh)で Java 8・25 設定のプロキシ生成、リスナーの選択、ネストしたプロパティの参照、setter の呼び出し、例外の伝播を確認した。

**✅ StackWalker の呼び出し元とフレーム取得**　[比較テスト](../tests/compare-stack-walker.sh)で Java 11・25 設定のクラス参照、記述子、バイトコード位置、行番号、コールバック後のストリームの無効化を確認した。生成したプラットフォームフレームの詳細、隠しフレーム、独自クラスローダーの扱いには制約が残る。

**✅ Enum.EnumDesc の生成と解決**　[比較テスト](../tests/compare-enum-descriptor.sh)で Java 17・25 設定の定数固有のクラス本体、名前の検証、記述子の等価性、定数の解決を OpenJDK 25 と照合した。

**✅ ProcessHandle の子プロセス操作**　[比較テスト](../tests/compare-process-handle.sh)で Java 11・25 設定の PID 検索、親子関係、引数のスナップショットと終了後の参照を確認した。列挙対象はランタイムと直接起動した子プロセス。CPU 使用時間、孫プロセス追跡は未対応。

**✅ BeanInfo の探索とエディター生成**　[比較テスト](../tests/compare-bean-search.sh)で Java 8・25 設定を OpenJDK 25 と照合した。同一パッケージと検索パスの優先順、対象クラスの判定、キャッシュの破棄、エディターのコンストラクター選択と例外時の挙動を確認した。継承元や追加の BeanInfo との統合は未完了。

**✅ Character のコードポイント操作・文字名・定数記述子**　Java 8・25 設定で [UTF-16 の走査](../tests/compare-character-traversal.sh)と[文字名](../tests/compare-character-names.sh)、Java 17・25 設定で[定数記述子の生成と解決](../tests/compare-character-descriptor.sh)を OpenJDK 25 と照合した。文字名の逆引きと絵文字の属性は Java 25 設定で確認した。

**✅ JavaBeans のイベント記述子**　[比較テスト](../tests/compare-bean-event-set.sh)で Java 8・25 設定の明示的なコンストラクターとリスナーメソッドの解決を確認した。

**✅ ProcessBuilder の入出力転送**　[比較テスト](../tests/compare-process-redirect.sh)で Java 8・25 設定のファイル入出力、追記、標準エラーの統合、マウント外へのアクセス拒否を確認した。出力の破棄は Java 25 設定で確認した。

**✅ Process の文字入出力**　[比較テスト](../tests/compare-process-text.sh)で Java 17・25 設定を OpenJDK 25 と照合した。入出力と標準エラーのラッパー再利用、起動時の文字コード、明示的な UTF-16LE、文字コードの変更拒否、終了後の取得を確認した。

**✅ Character.UnicodeBlock の検索**　[比較テスト](../tests/compare-unicode-block.sh)で Java 25 の名前・別名、境界値、サロゲート、範囲外の例外を確認した。Java 8 設定は OpenJDK 25 の参照結果のうち Todhri を補正して比較した。過去版のブロック範囲と別名に差が残る可能性がある。

**✅ JavaBeans のプロパティエディター検索**　[比較テスト](../tests/compare-bean-editor-manager.sh)で Java 8・25 設定を OpenJDK 25 と照合した。明示登録と解除、命名規約と検索パス、数値・真偽値・文字列の変換を確認した。AWT 専用エディターは未対応。

**✅ 列挙型のプロパティエディター**　[比較テスト](../tests/compare-bean-enum-editor.sh)で Java 8・25 設定を OpenJDK 25 と照合した。定数名による変換、選択肢のコピー、初期化式、空の列挙型、不正な値の拒否、変更通知の旧値と新値、明示登録の優先と解除を確認した。

**✅ Character.UnicodeScript の列挙と検索**　[比較テスト](../tests/compare-unicode-script.sh)で Java 25 の列挙子、別名、コードポイントの判定を OpenJDK 25 と照合した。Java 8 設定では列挙子数と新しい文字の期待値を補正して比較した。正規表現と同じリリース別のテーブルを参照する。

**✅ Process の時間指定付き待機**　[比較テスト](../tests/compare-process-wait.sh)で Java 8 の `waitFor(long, TimeUnit)` と Java 25 の `waitFor(Duration)` を確認した。終了前後の判定、タイムアウト、負値、巨大な待機時間、null 引数を対象にした。

<a id="scope-shapes"></a>

**✅ アフィン変換を Java 8・11・17・21・25 で比較済み** [比較用 JAR](../tests/compare-affine.sh) で `AffineTransform` の合成順、逆行列、特異行列の例外、`Point2D`、重なりのある座標配列、変換の種類とハッシュ値を確認した。行列は WasmGC に保持し、Rust 側で合成と逆行列を計算する。`Point2D[]` の重なり、部分書き込み、共変配列の型検査、符号付きゼロと無限大も確認した。

**✅ 描画ヒントを Java 8・11・17・21・25 で比較済み** [比較用 JAR](../tests/compare-rendering-hints.sh) で `RenderingHints.Key` の互換性判定、独自キー、LCD コントラストの範囲と解像度関連の定数の有無を確認した。[マップ操作](../tests/compare-rendering-hints-map.sh) では、値の検証、複製、ビュー、部分更新を比較した。同じサブクラスで生存中のキーと ID が重複する場合の例外、異なるサブクラスでの同一 ID の使用、GC 後の再利用も比較した。

**✅ フォント描画コンテキストを Java 8・11・17・21・25 で比較済み** [比較用 JAR](../tests/compare-font-render-context.sh) で変換の防御的コピー、ヒントの保持と検証、等価性を確認した。

**✅ Graphics2D の描画設定を Java 8・11・17・21・25 で比較済み** [比較用 JAR](../tests/compare-graphics-hints.sh) で子コンテキストと設定の分離、フォント描画コンテキストの再利用、楕円の中間アルファ値の有無、白黒画像のバイリニア・バイキュービック補間の画素値を確認した。一般の画像の補間誤差や LCD 文字描画には差が残り得る。

**✅ Graphics2D の座標変換を Java 8・11・17・21・25 で比較済み** [描画結果の比較](../tests/compare-graphics-transform.sh) で平行移動、拡大縮小、90 度回転、クリップ、子コンテキストでの消去、画像の逆変換サンプリングを検証した。[クリップの比較](../tests/compare-graphics-clips.sh) でせん断、回転した矩形の交差、形状の保存と復元、線・画像・塗りつぶしへの適用を確認した。矩形クリップは画像座標上の凸多角形として保持する。

**任意の Shape と小数座標**　[クリップの比較](../tests/compare-graphics-clips.sh) は通常 JAR で Java 8・11・17・21・25 の 25 件、Spring Boot 形式で Java 25 の 3 件が通過した。[独自 Shape](../tests/fixtures/GraphicsPathProbe.java) の `PathIterator` から複数の輪郭、塗り規則、二次・三次曲線の制御点を一度だけ読み取る。アフィン変換後も制御点を保持し、描画時は 1 行に複数の描画区間を許す。矩形との交差では交点で曲線を分割し、任意パス同士の交差と点の内外判定では線分近似を使う。[小数座標の比較](../tests/fixtures/GraphicsFractionalProbe.java) では `Rectangle2D.Float/Double` の変更と変換後の境界の独立性を検証する。Java 8・11・17 の境界計算は制御点を含め、21・25 は曲線の極値を使う。軸に平行な小数矩形のクリップは Java 8 では外側へ丸め、11 以降では画素の中心で判定する。

**✅ 曲線を矩形で切り取ったときの整数境界を Java 8・11・17・21・25 で比較済み**　[クリップ処理](../src/runtime_cli/archive/fonts/clip/path/convex.rs) は軸に平行な矩形と曲線の交差で、曲線を高さが単調に変化する区間に分割する。縦辺との交点は短い弦を使って高さを求め、その高さで曲線を切り取る。[独自 Shape の比較](../tests/fixtures/GraphicsPathProbe.java) では矩形20通りについて `Graphics2D.getClipBounds()`、`getClip().getBounds()`、小数の左端、形状の取得後も元の境界が変わらないことを検査する。左端が 2 と 3 の矩形では二次曲線の制御点も照合する。

(2, 2) から (10, 8) の切り取りでは、左端の交点が 2 をわずかに下回る。倍精度の内部形状では整数境界が x=1、幅10、無変換で `getClip()` が返す単精度の複製では左端が 1.999999761581421、整数境界が x=1、幅9 になる。通常の比較でこれらの整数境界と各画素の塗り分けが一致した。任意パス同士の交差は引き続き線分近似のため、すべての形状の丸めが一致する保証はない。

**✅ Java2D の画像コピーと図形描画を Java 8・11・17・21・25 で比較済み** [ヘッドレス描画の比較](../tests/compare-headless-skia.sh)で、画像の拡大・反転・クリップ、7 形式での共有領域の上書き、多角形、折れ線、円弧、角丸四角形を確認した。画像の最近傍補間には `skia-rs` のイメージシェーダーを使う。等倍のコピー元と描画先が重なる場合、整数 ARGB は画素単位、整数 RGB・BGR と 3 バイト BGR は行単位、4 バイト ABGR は元画像全体を読み取る。

**✅ Java2D の小さな楕円の全画素を比較済み** [楕円の比較](../tests/compare-graphics-ovals.sh) で幅・高さが各 1〜40 の 1,600 通りを描き、Java 8・11・17・21・25 で各 739,600 画素のアルファ値が一致した。幅または高さが 512 を超える楕円は Skia の標準描画を使い、輪郭に差が出る場合がある。

**✅ Java2D の楕円と文字描画を Java 8・11・17・21・25 で比較済み** [比較用 JAR](../tests/compare-headless-skia.sh) で、共有サブイメージの座標移動・クリップ・半透明色、フォントの継承、文字列とグリフ列の描画を検証した。`skrifa` のアウトラインを `skia-rs` のパスに変換する。文字は描画領域と描画経路間の一致を確認しており、JDK のヒンティングによる輪郭差は残り得る。

**✅ ヘッドレスフォントを Java 8・11・17・21・25 で比較済み** JAR 内の [TrueType と Type 1](../tests/compare-font-formats.sh)、[グリフ番号・文字位置・送り幅](../tests/compare-font-glyphs.sh)、[双方向の文字レベル・行寸法・挿入位置](../tests/compare-font-layout.sh) を確認した。物理フォントは `skrifa`、シェーピングは `harfrust`、双方向処理は `unicode-bidi`、文字境界は `icu_segmenter` を使う。論理フォントの探索と変形は部分対応。

**✅ String の不足宣言 13 件を追加し代表例を比較済み** `bash tests/compare-runtime.sh --string-text` で Java 8・11・17・21・25 の各バージョンで利用可能な API を比較した。バッファからのコピー、非推奨のバイト変換、コードポイント移動、行分割、インデント、エスケープ、関数適用、定数記述を含む。

**✅ String.lines の遅延読み出し** [専用 Spliterator](../src/wasm/bytecode/streams/string_lines.rs) は元の UTF-16 配列を参照し、要求された行だけを文字列にする。直接の `count()` は行境界を走査し、途中に `peek` やフィルターがあれば通常のパイプラインを通す。[走査テスト](../tests/fixtures/StringLineTraversalProbe.java) で改行、分割、残りサイズ、例外、消費後の状態を OpenJDK 11・17・21・25 と比較した。旧 Wasm 向けの全行取得 import は維持した。

Java 25 向けの開発ビルドで [4,096 行の計測](../tests/measure-lowering.sh) を同じランタイム上で新旧の順序を入れ替えて 3 組実施した。組ごとの中央値の中央は先頭取得が 25.88 ms → 16.00 µs、全件カウントが 24.25 ms → 53.59 µs。生成 Wasm はそれぞれ 3,555 B、3,785 B 増えた。[262,144 行の先頭取得](../tests/measure-string-lines.sh) ではプロセス最大 RSS の 3 回の中央値が 182,548 KiB → 118,584 KiB に下がった。

**✅ Java SE 25 と Jakarta の宣言件数を統合** [README のパッケージ別一覧](../README.md#api-support) と [Java SE のモジュール別集計](JAVA_SE_25.md) は、標準ライブラリや Jakarta API の実装が一区切りつくごとに `python3 tests/update-api-support.py` で更新する。両方の宣言を同じテストバイナリから一度に出力する。備考はパッケージ名をキーに引き継ぐ。型・メソッドとコンストラクター・フィールドの宣言を仮想クラスファイルで照合し、動作は個別の比較テストで確認する。Java SE の母数には画面表示を伴う API、CDI の母数には Lite の範囲外も含む。

**✅ コンストラクターの登録漏れを修正** `java.lang.invoke`、`java.lang.module`、`java.lang.instrument`、`java.lang.management`、`javax.management` の 15 件を既存実装のシグネチャーから取得する。[ClassDefinition](../tests/fixtures/InstrumentationProbe.java) の反射による生成を Java 8・25、[ModuleReference](../tests/fixtures/ModuleFinderProbe.java) の protected コンストラクター取得を Java 11・25 で比較した。

<a id="scope-xsd"></a>

**✅ ローカル XSD 検証を Java 8・11・17・21・25 で比較済み** [SchemaFactory と Validator](../tests/compare-xml-validation.sh) では fastxml で1件または複数の独立した XSD をコンパイルし、複数の検証器から再利用する。異なる名前空間の同名要素、名前空間なしとの混在、同じ名前空間では最初の定義を採る挙動、空配列、null 要素、不正な2件目を比較した。バイト列と文字列の入力、名前空間、整数型、列挙制約、不正な XML、エラーハンドラーの独立性とリセットを確認した。[ストリーム出力](../tests/fixtures/XmlValidationProbe.java)は Writer と OutputStream に対応する。OpenJDK の StreamResult と同様に通常の属性は検証後の出力から除き、要素に必要な名前空間宣言を残す。出力を要求しない StreamSource の検証では DOM を構築しない。[DOM 入出力](../tests/fixtures/XmlValidationDomProbe.java)では入力の保存、新しい文書への出力、既存の文書への挿入、同一ノードへの既定値と型情報の反映を区別する。

**システム ID**　[ファイルと JAR の比較](../tests/compare-xml-validation-files.sh)では SchemaFactory.newSchema(File / URL)、相対パス、空白を含むファイル URI、JAR 内の入力、StreamResult のファイル出力を確認した。明示したストリームを優先し、ランタイムが開いたものだけを閉じる。元の JAR を退避して実行し、標準出力と生成ファイルの内容を照合する。

**StreamResult の HTTP 出力先**　[Java 8・11・17・21・25 との比較](../tests/fixtures/XmlValidationHttpResultProbe.java)に合わせ、出力先が `http:` のシステム ID だけの場合は送信しない。Validator.validate は原因なしの SAXException、Transformer.transform は ProtocolException を原因とする TransformerException を返す。Transformer は入力を読み始める前に失敗し、ErrorListener には通知しない。明示した Writer や OutputStream があればシステム ID を無視して書き込む。

**スキーマの参照解決**　[LSResourceResolver](../tests/fixtures/XmlValidationResolverProbe.java) で import 先からさらに include する場合の名前空間、基準 URI、文字・バイト入力、制約違反、コールバックの例外と Validator.reset() を比較した。SchemaFactory がコンパイル時に参照を解決し、検証器はコンパイル結果を共有する。Validator のリゾルバーはスキーマのコンパイルに使ったものとは独立し、reset() で解除する。[再定義と名前空間](../tests/fixtures/XmlValidationRedefineProbe.java)では xs:redefine で元の下限と追加した上限がともに効くこと、xs:include で名前空間を省略した場合の継承、不一致の拒否、先に渡したスキーマの再利用を5世代で確認した。

**検証器の設定と拡張**　[設定](../tests/fixtures/XmlValidationSettingsProbe.java)と[アプリ独自のプロバイダー](../tests/fixtures/XmlValidationProviderProbe.java)を Java 8・11・17・21・25 で比較した。クラス名を指定した SchemaFactory はビルド対象に含まれる公開実装の引数なしコンストラクターを呼ぶ。独自実装の ValidatorHandler、TypeInfoProvider と SchemaFactoryLoader を利用できる。外部アクセス設定の値を変えても、ランタイムが URL からスキーマを自動取得することはない。

**組み込み ValidatorHandler の生成と設定を比較済み**　[比較アプリ](../tests/fixtures/XmlValidationHandlerProbe.java) で OpenJDK 8・11・17・21・25 の動的スキーマとコンパイル済みスキーマを照合した。検証器ごとの出力先、エラー処理、参照解決、型情報プロバイダーの同一性、要素コールバック外での例外、文書開始・終了、位置情報、接頭辞、処理命令、読み飛ばした実体の通知と例外伝播を確認した。セキュア処理の設定は同じファクトリーのハンドラー間で共有する。Java 8 の通常の `Validator` では作成元スキーマのコンパイル時の設定値を使う。

**ValidatorHandler の要素イベント**　OpenJDK 8・11・17・21・25 で要素イベント、動的スキーマ、ハンドラー設定、DOM、SAX リーダーの5本を比較した。[要素の比較](../tests/fixtures/XmlValidationEventsProbe.java) では、開始時に属性を複製して既定値を追加し、終了時に空要素の既定テキストを通知する。型情報は要素の開始と終了、属性の型と ID・指定済みフラグは開始のコールバック中に参照できる。例外で中断してもプロバイダーを無効化し、取得済みの型情報は文書から独立して保持する。必須属性の不足は開始時、単純型の値の不正は終了時に通知する。[OpenJDK 11 の重複通知](ISSUES_OpenJDK.md#xsd-required-attribute)は再現せず、全バージョンで各要素の不足属性ごとに一度だけ通知する。[対象の5本](../tests/xsd-reference.sh)は Java 11・17 設定ともに OpenJDK 17 の出力と一致した。[動的スキーマ](../tests/fixtures/XmlValidationDynamicProbe.java) はルート要素でアプリのリゾルバーを呼ぶ。文書全体の制約のためにイベントの木を保持する。[残課題「XSD」](#todo-xsd)。

**子の名前空間と内容モデル**　[名前空間の解決](../tests/fixtures/XmlValidationChildProbe.java)、[出現順と回数](../tests/fixtures/XmlValidationSequenceProbe.java)、動的スキーマ、要素イベントの4本を OpenJDK 8・11・17・21・25 と比較し、計20件が一致した。動的スキーマでは文書内に現れた子の名前空間を必要な時点で解決し、後続の兄弟で再利用する。未解決の子は `strict` で開始時にエラーになり、`lax` では処理を続ける。`skip` で Java 8 のみリゾルバーを呼ぶ動作も再現した。fastxml の遷移表がある型は、子の開始時に順序と上限、親の終了時に不足を検査する。[順序を問わない xs:all](../tests/fixtures/XmlValidationAllProbe.java) は要素ごとに出現済みかを記録し、重複と不足を判定する。グループを丸ごと省略できる場合も、一つでも要素が出現すれば必須のメンバーを検査する。xs:all と通常の順序検査は5世代の計10件で一致した。無名の拡張型では基底型の要素を先に検査し、制限による派生では元の要素列を引き継がない。

**内容の種類ごとの通知位置**　[空の型・単純型・単純内容・混合内容・要素のみ](../tests/fixtures/XmlValidationContentProbe.java)の比較では、空の型では空白だけでもエラーを通知し、要素だけを許す型では XML の空白を受け入れる。混合内容で宣言のない子は子の開始時、空の型や単純型の違反は親の終了時に通知する。無名の拡張型を追加した順序検査、`xs:all`、`xsi:nil`、要素イベントと合わせて OpenJDK 8・11・17・21・25 の計25件で通知順、位置、メッセージを照合した。[基底型の参照](../tests/fixtures/XmlValidationBaseProbe.java)は、未定義、前方参照、`xs:anyType`、単純型、循環参照の5ケースでハンドラー作成までの成否が同じ5世代で一致した。文書全体の制約はルートの終了時に検査する。

**値を持たない要素**　[`xsi:nil` の比較](../tests/fixtures/XmlValidationNilProbe.java)、DOM、要素順序の3本は OpenJDK 8・11・17・21・25 の計15件で一致した。`nillable="true"` の宣言がある場合、`xsi:nil` の値が `true` または `1` なら既定のテキストを補わず、必須の子がなくても受け入れる。属性の型を boolean として通知し、元の表記を維持する。属性を許可しない宣言と不正な真偽値は開始時、値を持たないはずの要素に文字がある場合は終了時にエラーを通知する。

**検証時に選ぶ XSD**　引数なしの `SchemaFactory.newSchema()` では、文書要素の名前空間に対応する `xsi:schemaLocation` または `xsi:noNamespaceSchemaLocation` を読み、Validator の `LSResourceResolver` に解決を依頼する。参照先を自動取得しない。[動的解決の比較](../tests/fixtures/XmlValidationDynamicProbe.java)では文書の基準 URI、名前空間のない文書、入れ子の include、例外、reset() と検証器の独立性を扱う。

**✅ 子要素のスキーマ参照を比較済み**　[XmlValidationChildProbe](../tests/fixtures/XmlValidationChildProbe.java) を `tests/compare-xml-validation.sh` に追加した。引数なしの `newSchema()` で、文書要素と子要素の名前空間が異なる場合に、参照先を文書順に `LSResourceResolver` に問い合わせる。未使用の名前空間は問い合わせず、同じ文書内で取得済みの宣言は再利用する。`xs:any` の strict・lax・skip、型を省略した大域要素と明示的な `xs:anyType`、名前空間なし、ローカル要素の暗黙・明示の `xs:anyType`、名前付き・匿名の複合型、2 段の拡張を経て継承した要素とワイルドカード、同じ参照先を使う検証器の再利用と reset を含む各版 29 文書について、呼び出し順、引数、検証結果を OpenJDK 8・11・17・21・25 と比較した。skip は Java 8 だけが解決を依頼し、いずれの版でも子の値を検証しない。lax で解決できなかった場合は、コンパイル済みのスキーマを保持して次の要素を調べる。新しい名前空間の取得に成功するとスキーマ群を再コンパイルするため、名前空間の多い文書の処理負荷は未計測。

**✅ 動的 XSD の定義の再利用を比較済み**　[XmlValidationReuseProbe](../tests/fixtures/XmlValidationReuseProbe.java) の各版 30 文書で、同じ検証器、`reset()` 後、同じ `Schema` から作った別の検証器、別の `Schema` を区別した。OpenJDK 8・11・17・21・25 と解決依頼と検証結果が一致した。文書要素の定義は名前空間と文書の基準 URI から展開した参照先で共有する。解決器が返す `LSInput` のシステム ID は依存先の解決に使う。新しい検証器から解決を依頼した場合も、同じ参照先で既に取得した定義を再利用する。子要素ごとに別のスキーマが加わる場合、文書要素のスキーマ入力を保持し、前の文書で追加した子の定義を次の文書に固定しない。現在は参照先ごとの定義を `Schema` と検証器の生存中に強参照で保持するため、大量の異なる URI を扱う場合の保持メモリに注意が必要。

**SAXSource の XMLReader**　[明示したリーダーの比較](../tests/fixtures/XmlValidationReaderProbe.java)では、SchemaFactory と Validator が指定された XMLReader を呼び出す。XMLFilterImpl による有効値と不正値の双方向の変更、入力を読まずに生成した要素、属性、名前空間、UTF-16 のサロゲートペアを分割した文字通知、IOException と SAXException、ErrorHandler の有無で変わる診断を Java 8・11・17・21・25 で照合した。リーダーのイベントから検証用の木を構築する。[診断位置の比較](../tests/fixtures/XmlValidationLocationProbe.java)では、Locator が要素ごとに変更した公開 ID、システム ID、行、列を開始タグと終了タグでそれぞれ記録する。属性エラーは開始時、整数値のエラーは終了時の情報を返す。Locator の通知がなければ ID は null、行と列は -1 となる。これらを5世代で確認した。

**SAX の外部実体**　[独自リーダーからの実体解決](../tests/fixtures/XmlValidationEntityProbe.java)では Validator が EntityResolver2 を介して LSResourceResolver を呼び出す。SchemaFactory はリーダーに設定済みの実体リゾルバーを保持する。文字ストリーム、バイト列、空でない文字列の順で選択し、文字コードと公開 ID を渡す。返された基準 URI に対し、Java 8 は要求時のシステム ID、11・17・21・25 は返された ID を解決する。2引数と4引数の呼び出し、null 応答、例外と reset() 後の再利用も5世代で比較した。

**組み込み SAX リーダーの外部 DTD**　[Java 8・11・17・21・25 との比較](../tests/fixtures/SaxExternalEntityProbe.java)で、リゾルバーが返す外部 DTD とパラメーター実体、既定属性、Shift_JIS の一般実体、検証の有無、XMLReader と Validator の連携を確認した。宣言の解析と外部ストリームの復号を DOM と共有する。本文は一括で展開せず、要素開始後に参照された実体を解決する。未参照の宣言、コメント、CDATA、処理命令ではリゾルバーを呼ばない。循環、属性値中の外部実体、コールバック例外とリーダーの再利用も比較した。ホストによる暗黙の取得は行わない。DTD を含むプロローグ、個別のマークアップと実体の置換内容はバッファーに保持する。

**SAX の実体境界**　[LexicalHandler の比較](../tests/fixtures/SaxEntityEventsProbe.java)で Java 8・11・17・21・25 の通知順を照合した。解析開始時にハンドラーが登録されているときに限り、DTD、外部サブセット、宣言間のパラメーター実体、本文の一般実体と定義済み実体の境界を記録する。数値文字参照、属性値、CDATA では実体を通知しない。定義済み実体では Java 8 は文字通知の前に、比較した 11 以降は後に endEntity を呼ぶ。外部 DTD とその中から読み込むパラメーター実体は、リゾルバーの呼び出しと展開順に合わせて通知する。内部宣言でハンドラーが例外を投げた場合は以降の外部 DTD を読み込まない。実体末尾の文字列と後続テキストの連結、空の実体、置換中のタグ、リゾルバーを呼ぶ前の文字通知、ハンドラー例外後のリーダー再利用を比較した。fastxml のテキストを分割するために内部で処理命令を挿入し、同じ名前で始まる入力側の処理命令は退避して復元する。[位置の比較](../tests/fixtures/SaxEntityLocationProbe.java)では、展開前の文書と置換テキストを別々に数え、開始・終了タグ、名前空間、実体境界の行・列を確認する。

**SAX の入れ子の一般実体**　[外部実体の解決順の比較](../tests/fixtures/SaxNestedEntityProbe.java)で Java 8・11・17・21・25 と照合した。本文と置換テキストは次の一般実体の参照位置で読み取りを中断する。先行する文字列や要素、実体のイベントを通知してからリゾルバーを呼び、子の展開が終わると親の続きへ戻る。ハンドラーが例外を投げた後に子を取得しない。LexicalHandler の有無、名前空間を含む置換、循環参照、リゾルバー例外後の再利用を比較した。DOM と参照回数・深さ・展開量の制限を共有する。

**SAX の DTD 属性型**　[型、既定値、診断の比較](../tests/fixtures/SaxAttributeTypesProbe.java)で内部・外部 DTD、名前空間と検証の有効・無効を Java 8・11・17・21・25 と照合した。ID、IDREF、IDREFS、NMTOKEN、NMTOKENS、ENTITY、ENTITIES、NOTATION、列挙型を扱う。検証が無効でも空白を正規化し、Attributes.getType と Attributes2 の宣言・明示指定フラグを返す。型番号は既存フラグの上位ビットに格納する。ID と参照は名前ごとにまとめ、文書終了時に参照切れを報告する。Java 8 は最初の1件、11 以降の比較対象は重複を除いた全件を報告する。複数の ID 宣言、重複する列挙値、未宣言の記法、不正な既定値の診断も確認した。

**SAX の名前空間の既定宣言**　[内部・外部 DTD の比較](../tests/fixtures/SaxNamespaceDefaultsProbe.java)で、Java 8・11・17・21・25 の出力と照合した。DTD に `xmlns` または `xmlns:接頭辞` の既定値がある場合だけ、開始タグに不足する宣言を補って fastxml に渡す。明示指定を優先し、Attributes2 の宣言・明示指定フラグ、接頭辞の通知、子要素での既定名前空間の解除と親の束縛の復元を扱う。検証の有無、namespace-prefixes と xmlns-uris の切り替えも比較した。検証時は読み取ったプロローグを再利用する。

**SAX と StAX**　[SAX 入出力](../tests/fixtures/XmlValidationSaxProbe.java)では InputSource で指定した Shift_JIS の復号、名前空間イベント、既定の属性とテキスト、DOMSource と SAXSource を混在させたスキーマのコンパイルを比較した。[StAX 入出力](../tests/fixtures/XmlValidationStaxProbe.java)では、カーソルとイベントの読み取り・書き出しの4通り、部分木を読み終えた XMLStreamReader の位置、名前空間と特殊文字を含む属性値を確認した。SAX・StAX の結果は入力全体の検証後に送るため、途中で失敗した場合の通知順やイベントの位置は未検証。Java 8・11 の StAX 検証で不正な整数を渡すと OpenJDK は標準エラーにも診断を出す。通常の比較対象は標準出力。試験に `nested` 引数を渡した場合、途中の要素を指す XMLEventReader では5世代とも OpenJDK が SAXException を返す。javawc は検証に成功して次の兄弟要素に進む。入力はメモリに保持する。[残課題「XSD」](#todo-xsd)。

**✅ 型ミラーの例外を Java 8・11・17・21・25 で比較済み** [MirroredTypeException と MirroredTypesException](../tests/compare-mirrored-types.sh) で例外の継承、型ミラーの同一性、読み取り専用リストへのコピー、メッセージ、null 入力を照合した。ワイルドカードを含む型情報と TypeMirror.accept のジェネリック引数、Java 8・11 と 17 以降で異なる注釈取得メソッドの宣言クラスも確認した。

**✅ 言語モデルのビジターを Java 8・11・17・21・25 で比較済み** [ビジター比較](../tests/compare-model-visitors.sh) でアプリ側の要素と注釈値に対する二重ディスパッチ、既定値、プリミティブ値のボックス化、不明な注釈値の例外、リストと集合の抽出を確認した。[スキャナーの比較](../tests/compare-model-scanner.sh) では 5 世代で要素の走査順序と最後の戻り値、要素と型の種別ごとの呼び分け、ジェネリック型の反射を確認した。Java 17 以降ではモジュールとレコード要素の世代差も比較した。[Elements と Types の比較](../tests/compare-model-utilities.sh) では Java 11・17・21・25 の既定メソッド、Origin、可変長引数の反射を確認した。[モジュール指令の比較](../tests/compare-model-directives.sh) では Java 11・17・21・25 で種類ごとの抽出、ビジターの引数、不整合な型の検出と不明な指令の例外を確認した。コンパイラが生成するモデルと注釈処理の統合は引き続き必要。

<a id="scope-dom"></a>

**✅ SAX と DOM の公開宣言を Java 25 で照合済み。** [宣言集計](JAVA_SE_25.md) で `org.xml.sax`、`org.xml.sax.ext`、`org.xml.sax.helpers`、`org.w3c.dom`、`org.w3c.dom.ls`、`org.w3c.dom.ranges` の 78 型、596 メソッド・コンストラクター、71 フィールドが一致した。動作の比較範囲は以下のとおり。

**✅ SAX の 4 本を OpenJDK 25 と比較済み。** [比較スクリプト](../tests/compare-runtime.sh) の `--sax-api` で SAX1 と SAX2 のアダプター、例外の原因、属性とロケーターの拡張、名前空間、フィルターの連結、ドライバーの選択を確認した。fastxml が分離して渡す名前空間宣言は通常の属性より先に列挙する。

**✅ DocumentBuilder の設定と空白ノードを OpenJDK 25 と比較済み。** [比較アプリ](../tests/fixtures/DomBuilderOptionsProbe.java) で検証モードの保持、JAXP の `schemaLanguage` 属性、DTD の要素内容と混合内容の空白、空白ノードの複製と親のテキストを照合した。DTD 制約全体の検証と `schemaLanguage` からのスキーマ選択は残る。

**✅ DOM の追加項目を OpenJDK 25 と比較済み。** `--dom-api` に LS パーサー生成時のスキーマ言語と設定値、不明な URI の扱い、Range の比較方法が定義域外のときの動作を追加した。

**✅ DOM の 4 本を OpenJDK 25 と比較済み。** [比較スクリプト](../tests/compare-runtime.sh) の `--dom-api` で文書設定、基底 URI、ユーザーデータ、内部 DTD、LS フィルター、マウントしたファイルへの書き出しと再読み込み、Range の比較・抽出・削除・挿入・囲みを確認した。OpenJDK 25 で `writeToString()` 直後に同じシリアライザーで `writeToURI()` を呼ぶと文字コード未設定で失敗したため、URI の比較には別インスタンスを使用した。

**✅ DOM の追加対応を OpenJDK 21・25 と比較済み。** `--dom-api` の 4 本と [DOM 拡張比較](../tests/compare-dom-extensions.sh)の 2 本が各バージョンで一致した。コメント除外時の DTD と処理命令の順序、LS フィルターの開始時・終了時の中断と再利用、独立した文書フラグメントへの Range 境界の移動、不正なコンテナーの拒否を確認した。[LS 入出力](../tests/fixtures/DomLoadSaveProbe.java)ではマウント済みファイルを `systemId` で読み書きし、相対 URI の解決、空文字列の扱い、文字・バイトストリームの優先順位、ファイル欠落時の例外と再試行を比較した。

**✅ テキスト編集時の Range の境界補正を OpenJDK 21・25 と比較済み。** [Range の比較](../tests/fixtures/DomRangeEditProbe.java)で絵文字の挿入、削除、置換、追記、値の上書き、分割、複数ノードにまたがる選択、複製と切り離しを確認した。文書が保持する有効な Range を WasmGC 上で管理し、`detach()` で一覧から外す。

**✅ 子ノード編集時の Range の境界補正を OpenJDK 21・25 と比較済み。** [Range の比較](../tests/fixtures/DomRangeEditProbe.java)で挿入・削除・置換、同じ親の中での並べ替え、親をまたぐ移動、自己挿入、文書フラグメントの挿入、循環を作る操作の拒否を確認した。部分木を取り外すと内部の境界は元の親の削除位置に残る。

**✅ 正規化とテキスト一括置換時の Range の境界補正を OpenJDK 21・25 と比較済み。** [Range の比較](../tests/fixtures/DomRangeEditProbe.java)で `normalize()`、`normalizeDocument()`、コメント除去時に残るノードの同一性、CDATA の変換、`setTextContent()`、`replaceWholeText()` の通常値・空文字列・null を確認した。葉の `selectNodeContents()` は子の個数を使い、明示的な文字位置は UTF-16 単位で検査する。

**✅ 別の Range を介した編集への追従を OpenJDK 21・25 と比較済み。** [Range の比較](../tests/fixtures/DomRangeEditProbe.java)で削除、テキスト分割を伴う挿入、囲み、複数の枝をまたぐ抽出、フラグメントの再挿入、既存ノードの移動を確認した。切り離された要素内の抽出で例外が発生した場合も、移動済みのノードと他の範囲の境界を比較した。

**✅ NodeIterator の削除時の走査位置補正を OpenJDK 21・25 と比較済み。** [走査中の編集](../tests/fixtures/DomIteratorProbe.java)で現在位置の祖先と末尾の削除、走査ルートの切り離し、連続削除、移動、置換、Range による抽出、正規化、別文書への移管、フィルター内の `detach()` を確認した。Rust 側は走査位置を弱参照で登録し、元の親と兄弟を参照できる間に再開位置を決定する。

**✅ DOM の文書間移動とリスナー。** [OpenJDK 21・25 との比較](../tests/fixtures/DomAdoptEventProbe.java)で、`adoptNode()` の削除通知、移動元の Range、元の文書に戻したときの登録状態、イベント伝播中の移動を確認した。文書と文書型宣言はエラー 9、実体と記法はエラー 7 で移動を拒否する。

**✅ DOM Range の文書・属性・CDATA・コメント・処理命令。** [ノード種別の比較](../tests/fixtures/DomRangeNodeProbe.java)ではリスナーの有無で複製・抽出・削除・挿入と例外を確認する。文字列で保持する属性値を必要時に子ノードとして扱い、CDATA・コメント・処理命令は OpenJDK の兄弟ノード単位の編集に合わせる。

**✅ DOM Range の要素境界とテキスト境界。** [境界比較](../tests/fixtures/DomRangeBoundaryProbe.java)では、11 通りの境界に対して抽出・削除・囲み込みをリスナーの有無で比較する。抽出時には複製結果も検査し、空のテキストノードと部分的に選択した要素の構造を確認する。

**✅ DOM Range の変更通知。** [OpenJDK 21・25 との比較](../tests/fixtures/DomRangeMutationProbe.java)で、同一コンテナ内の抽出・削除・挿入・囲み込み、異なる枝のテキスト間の抽出・削除、分割後の別の Range の境界、例外と空範囲を確認した。残る境界の組み合わせは[互換性メモ](COMPATIBILITY.md)を参照。

**✅ DOM 正規化とテキスト置換の通知。** [比較用コード](../tests/fixtures/DomNormalizeMutationProbe.java)で、隣接テキストの結合、空テキストの削除、コメントと CDATA の設定、再度の正規化、Range の境界、`setTextContent()` の通知を確認する。

**✅ DOM 属性の接頭辞変更。** [OpenJDK 21・25 との比較](../tests/fixtures/DomAttributeEventProbe.java)で、取り外し、再追加、値の更新の各通知中に見える属性名、値、所有要素、ID フラグ、属性一覧とオブジェクトの同一性を確認した。

**✅ DOM LS とアプリの URL ハンドラー。** [OpenJDK 21・25 との比較](../tests/fixtures/DomHandlerProbe.java)で独自プロトコルの読み書き、接続設定、フィルター中の入力状態、読み取りの開始時・途中の失敗、入力のクローズと出力のフラッシュ、例外コードを確認した。入力のクローズ失敗時は内部実装の例外型に依存せず、原因の有無を比較した。

**✅ DOM LS の JAR・HTTP 入出力比較。** [OpenJDK 21・25 との比較](../tests/compare-dom-uri.sh)で元の JAR を退避した後のリソース取得、HTTP の相対 URI、404 後の再利用、`writeToURI` の戻り値とサーバーでの受信内容を確認した。OpenJDK と javawc の両方で HTTP 出力は成功を返しても PUT 本文が届かない場合がある。[互換性メモ](COMPATIBILITY.md)を参照。

**✅ XPath の InputSource 入力。** [OpenJDK 25 との比較](../tests/fixtures/XPathTypedProbe.java)で、XPath と XPathExpression の `evaluateExpression` が内部の DocumentBuilder を通して数値と文字列を返すことを確認した。

**✅ XML Schema のバイト入力と再帰的な要素の診断位置。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaEncodingProbe.java)で、UTF-8・UTF-16・UTF-16BE・UTF-16LE・ISO-8859-1 のテキストと入力・宣言エンコーディング、同名要素の入れ子で必須の子要素を欠く場合の終了位置を確認した。DocumentBuilder と Validator で [XML デコーダー](../src/runtime_cli/archive/structured/xml_input.rs)を共有する。

**✅ XML Schema の終了タグ位置と UTF-16 列番号。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaEndProbe.java)で、整数・列挙値のエラー通知回数、必須の子要素がない場合の親要素の終了位置、補助文字・CDATA・コメント・空要素・CRLF を含む入力を確認した。[位置の対応付け](../src/runtime_cli/archive/structured/validation/locations.rs)は StAX と同じ位置追跡処理を使う。

**✅ XML Schema の必須属性エラーの入力元と開始タグ位置。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaLocationProbe.java)で、DocumentBuilder と Validator が返す公開 ID・システム ID・行・列を確認した。DOM は検証用 XML の開始タグを元の入力順と照合し、コメントを除去しても元の位置を返す。

**✅ DOM 検証用 XML の接頭辞と複数のエラー通知。** OpenJDK 21・25 との[接頭辞の比較](../tests/fixtures/DomSchemaPrefixProbe.java)で、アプリが `xsi` を別の名前空間に使う場合に元の要素名と型指定を保持することを確認した。[通知の比較](../tests/fixtures/DomSchemaErrorsProbe.java)では、DocumentBuilder と Validator の両方で、必須属性の欠落が3件ある場合の通知、途中の例外による停止、同じインスタンスの再利用を確認した。

**実体展開と DOM の型検証**　[実体内の診断](../tests/fixtures/DomEntityLocationProbe.java)では展開前の文書の位置を保持し、置換テキスト内のエラーにはその実体の識別子と行・列を使う。外部実体のテキスト宣言を5世代で比較した。実体内でも不足した必須属性の通知は一度に統一する。[QName の比較](../tests/fixtures/DomSchemaQNameProbe.java)では、属性・要素・リストの接頭辞を元の DOM で解決する。文字列型と正規表現による制約には入力の表記を保つ。

**✅ DOM の入れ子の共用型、CDATA 境界、動的な型指定。** OpenJDK 21・25 と[型と子ノードの比較](../tests/fixtures/DomSchemaContentProbe.java)を行い、共用型のメンバー選択とテキストの確定位置、CDATA やコメントをまたぐ空白処理を確認した。[動的な型指定の比較](../tests/fixtures/DomSchemaOverrideProbe.java)では、別の接頭辞を使う `xsi:type`、必須属性、数値範囲、制限・拡張の禁止、元の DOM が保持する属性名を確認した。

**✅ DOM のリスト項目型、共用型の選択と空白処理。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaListProbe.java)で、リスト項目の基底型、数値の上限による共用型の選択、属性と要素の空白処理、既定属性、正規化後の ID 検索を確認した。[値処理](../src/runtime_cli/archive/structured/dom/schema/values.rs)は fastxml の基本型と制約の検証を利用する。

**✅ DOM の匿名型と制限・拡張による派生型。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaTypesProbe.java)で、匿名型名、`xsi:type` の名前空間解決、基底型から継承した属性、ID 派生型の検索、`isDerivedFrom` の制限・拡張の判定を確認した。今回の条件では XSD 由来の既定属性を削除しても復元されない。[型の派生判定](../src/runtime_cli/archive/structured/dom/schema/types.rs)

**✅ DocumentBuilder のローカル XML Schema 連携。** [OpenJDK 21・25 との比較](../tests/fixtures/DomSchemaProbe.java)で、ビルダー作成時のスキーマの保持、名前付き型と型の名前空間、属性の既定値と固定値、空要素の既定テキスト、`xs:ID` の検索、エラーハンドラーからの例外伝播を確認した。[DOM の型付け](../src/runtime_cli/archive/structured/dom/schema.rs)には fastxml のコンパイル済みスキーマを使う。

**✅ DocumentBuilder での本文中の外部一般実体の展開。** [OpenJDK 21・25 との比較](../tests/fixtures/DomGeneralEntityProbe.java)で、内部・外部 DTD で宣言した実体の入れ子、要素を含む置換、コメント・CDATA・処理命令内の参照の保持、循環や属性値内の外部実体の拒否を確認した。[展開処理](../src/runtime_cli/archive/structured/dom/dtd/parameters/content.rs)はパラメーター実体と参照回数・展開量の上限を共有する。

**✅ DocumentBuilder での外部パラメーター実体の解決。** [OpenJDK 21・25 との比較](../tests/fixtures/DomNestedDtdProbe.java)で、内部・外部 DTD からの入れ子の参照、リゾルバーが返した基準 URI、ISO-8859-1 のバイト入力、属性の既定値と ID 検索、例外の伝播を確認した。[ランタイム](../src/runtime_cli/archive/structured/dom/dtd/external.rs)はアプリが返したストリームを合計 16 MiB まで読み、システム ID だけでは外部へアクセスしない。

**✅ DTD 内で値を宣言したパラメーター実体と条件付きセクション。** [OpenJDK 21・25 との比較](../tests/fixtures/DomDtdSectionsProbe.java)で、内部宣言の優先、外部 DTD の宣言内の展開、入れ子の `INCLUDE` と `IGNORE`、不正な条件と循環参照の拒否を確認した。[展開処理と単体テスト](../src/runtime_cli/archive/structured/dom/dtd/parameters.rs)では参照回数と展開量の上限を内部・外部 DTD で共有している。

**✅ DocumentBuilder の外部 DTD リゾルバー。** [OpenJDK 21・25 との比較](../tests/fixtures/DomExternalDtdProbe.java)で、`EntityResolver` と `EntityResolver2` の引数、文字・バイトストリーム、属性の既定値と ID 型、一般実体、記法、内部宣言の優先、例外の伝播を確認した。ランタイムから外部識別子への自動アクセスは行わない。

**✅ DOM 複製先の移動と書き込み。** OpenJDK 21・25 で、[通知中の要素の移動](../tests/fixtures/DomCopyAdoptProbe.java)に伴う所有文書の変化と `WRONG_DOCUMENT_ERR` の発生順を比較した。[複製先の編集](../tests/fixtures/DomCopyWriteProbe.java)では、属性マップの有無による共有の違いと、空の複製先に追加した子の扱いを確認した。

**✅ DOM 複製中の変更と文書間のユーザーデータ。** [OpenJDK 21・25 との比較](../tests/fixtures/DomCopyMutationProbe.java)で、ハンドラーからの複製元の子の追加・削除、属性とテキストの変更、インポート先の編集、文書要素の競合時の例外を確認した。`adoptNode` で文書間を往復したときの先頭ノードと子孫のユーザーデータも比較した。

**✅ DOM 複製時の子孫へのユーザーデータ通知。** [OpenJDK 21・25 との比較](../tests/fixtures/DomCopyHandlerProbe.java)で、`cloneNode` と `importNode` の浅いコピー・深いコピー、文書・文書フラグメント・属性・属性値ノードの通知順と操作コードを確認した。通知内での再入、例外の伝播、再試行も比較した。

**✅ 内部 DTD の属性の既定値と固定値に含まれる一般実体参照。** [OpenJDK 21・25 との比較](../tests/fixtures/DomAttributeEntityProbe.java)で DOM、同期 LS、検証モードの SAX（CDATA 属性）による入れ子の展開と空白処理を確認した。DOM と同期 LS では未定義・循環・外部実体参照と、展開時に不正な `<` を含む値の拒否も確認した。

**✅ 内部 DTD の属性型と既定値。** [OpenJDK 21・25 との比較](../tests/fixtures/DomAttributeTypeProbe.java)で、名前空間処理の有無と同期 LS について、`TypeInfo` の同一性、ID 登録、空白の正規化、既定値と固定値、属性削除後の復元を確認した。属性単体と要素の複製、取り込み先の DTD が異なる文書へのインポートも比較した。

**✅ DOM LS の逐次入力と中断。** [OpenJDK 21・25 との比較](../tests/fixtures/DomStreamingProbe.java)で、文字・バイト入力の開始時と終了時の中断、`abort()`、末尾の入出力例外、フィルター例外の原因、親要素を別文書へ移したときの解析エラー、クローズ回数、パーサーの再利用を確認した。1 回に 1 バイトまたは UTF-16 の 1 コード単位を返す入力で、補助文字、内部実体、名前空間も比較した。

**✅ DOM LS の構文エラーと中断。** [OpenJDK 21・25 との比較](../tests/fixtures/DomFilterErrorProbe.java)で、開始時・終了時に中断した位置より後の構文エラー、除外した要素内のエラー、未宣言の接頭辞、複数ルート、エラー後の再利用を確認した。

**✅ DOM LS の保存フィルターを OpenJDK 25 と比較済み** [比較アプリ](../tests/fixtures/DomLoadSaveProbe.java)に元のノードと所有文書の参照、ユーザーデータ、複製通知、フィルター解除後の出力を追加した。保存時は元の木を走査し、除外するノードを出力ごとに記録する。

**✅ DOM LS フィルターの部分木。** [OpenJDK 21・25 との比較](../tests/fixtures/DomFilterProbe.java)で、要素の開始時と終了時、文書直下のコメント、テキスト、要素の除外と子の繰り上げを確認した。非同期モードは [OpenJDK と同じ例外](../tests/fixtures/DomServicesProbe.java)を返す。

**✅ DOM 文書直下の置換と通知中の Range。** [OpenJDK 21・25 との比較](../tests/fixtures/DomDocumentEditProbe.java)でルート要素と処理命令の置換、フラグメントの展開、無効な置換、通知中の子ノード一覧と `getDocumentElement()`、Range の境界と `detach()` を確認した。

**✅ DOM の子ノード編集の通知。** [JDK との比較](../tests/fixtures/DomChildMutationProbe.java) では、挿入・削除・移動・置換、フラグメントの展開、子孫への通知、無効な操作、リスナーからの再編集を扱う。[互換性メモ](COMPATIBILITY.md)も参照。

**✅ DOM の文字データと属性の変更通知。** 文字データの直接編集や、要素、`Attr`、`NamedNodeMap` からの属性編集で変更イベントを送る。[比較用の Java コード](../tests/fixtures/DomMutationProbe.java) で通知順、変更前後の値、伝播、リスナー解除後の動作を確認する。

**✅ QName の列挙制約を実装・比較済み。** [スキーマの列挙値](../src/runtime_cli/archive/structured/validation/qnames.rs)は宣言位置、文書の値は元の要素で名前空間を解決し、URI とローカル名の組で比較する。パターン制約は元の字句を使う。[DOM と Validator の比較](../tests/fixtures/DomQNameEnumerationProbe.java)で、別名の接頭辞、同じ接頭辞の再定義、名前空間のない値、未宣言の接頭辞、継承した制約、要素・属性の無名型を OpenJDK 8・11・17・21・25 と照合した。

**DOM 拡張の対応範囲。** [JDK との比較](../tests/compare-dom-extensions.sh) では、既存の Rust の木と WasmGC のノードを使い、`NodeIterator` と `TreeWalker` の双方向走査、フィルター、`Range` の境界・文字列、`DocumentView` と `AbstractView` のアプリ実装を検証する。同期 LS の文字列・ストリーム入出力、機能とバージョンによる実装検索、追加ソース、イベントの伝播・停止・取り消しも対象。Java 8 のプロバイダー件数と XML 宣言後の改行は別に扱う。[実装上の制約](COMPATIBILITY.md) も参照。

**✅ DOM のパーサー設定を Java 8・11・17・21・25 で比較済み** [バイト列と文字入力の比較](../tests/compare-dom-builder-options.sh) で名前空間、コメントの除去、CDATA のテキスト化と連結、ビルダー生成時の設定保持を確認した。[DOM の走査](../tests/compare-dom-navigation.sh) では Java 11・17・21・25 で要素の移動、ノードの等価性と文書内の位置を比較した。

**✅ XML の依存を fastxml に統一** 配備記述子、Web フラグメント、JSP、CDI の XML 読み込みを移行し、roxmltree を削除した。配備エラー、フラグメント順序、JSP、デコレーターを検証した。

JAXP の DOM は fastxml のイベントから可変ツリーを構築する。`newDocument()`、ノードの作成・移動・置換・削除、文書フラグメント、名前空間付きの検索を扱う。既存の `NodeList` と `NamedNodeMap` はツリーの変更に追随し、同じノードの Java オブジェクトを再利用する。`Attr` は所有要素と編集可能なテキスト子ノードを持ち、明示的に登録した ID 属性は `getElementById()` で検索できる。文字データのオフセットは UTF-16 コード単位とし、`splitText()` と `normalize()` を扱う。`cloneNode()` と `importNode()` は浅いコピーでも要素の属性とその値を複製する。`adoptNode()` は既存の参照と一覧の関連を保ったまま、対応するノードとその子孫・属性の所有文書を変更する。実体展開を含む入力の診断位置、通知中に共有される空でない子リストの編集と所有文書が変わった子の再編集、JAXP の残りのファクトリと設定は実装途上。[DOM ランタイム](../src/runtime_cli/archive/structured/dom.rs) · [DOM Level 3 Core](https://www.w3.org/TR/DOM-Level-3-Core/core.html)

JAXP の SAX は Java の `Reader` または `InputStream` を順次読み、fastxml のイベントから `SAXParser` と `XMLReader` のハンドラーを呼び出す。名前空間のスコープと属性の検索を扱い、Java の読み取り例外とハンドラーの例外を呼び出し元に伝える。XML の構文エラーは `fatalError` に通知する。バイト入力は `InputSource` の文字コード指定を優先し、指定がなければ UTF-8・UTF-16 の目印と ASCII 互換の XML 宣言から判定する。宣言が読み取り境界をまたぐ場合も対応し、未対応の文字コード名は `UnsupportedEncodingException` として返す。`LexicalHandler` をプロパティで登録すると、文書全体のコメントと空のセクションを含む CDATA の開始・終了を通知する。UTF-32 の自動判定は第49節の比較を参照。[外部 DTD と属性型](#scope-xsd)はアプリのリゾルバーによる展開と検証に対応する。DTD と実体の開始・終了通知は[実体境界の比較](../tests/fixtures/SaxEntityEventsProbe.java)を参照。その他の機能とプロパティの設定、StAX は実装途上。[SAX ランタイム](../src/runtime_cli/archive/structured/sax.rs) · [ストリーミングの比較](../tests/fixtures/SaxStreamingProbe.java) · [字句イベントの比較](../tests/fixtures/SaxLexicalProbe.java)

**Java の文字コード表を使う XML 入力** DOM と XSD のバイト入力を SAX と同じ復号処理に通す。文字入力や UTF-8 に変換済みのデータは `fastxml` の reader 経由で解析し、宣言に従って再び変換されるのを防ぐ。[比較アプリ](../tests/fixtures/XmlCharsetMappingProbe.java)で Shift_JIS の波ダッシュ、windows-31j の全角チルダ、EUC-JP、Big5、ISO-8859-1 の 0x80、UTF-16 の属性と本文、入力と宣言の符号化名、XSD の列挙制約を OpenJDK 8・11・17・21・25 と照合した。[XML カタログの公開識別子](../tests/fixtures/XmlCatalogProbe.java)は Java 25 と照合し、復号済みの配備記述子の文字が変化しないことを単体テストで確認した。

**✅ SAX・StAX の EBCDIC 自動判定を実装・比較済み。** [XML 入力](../src/runtime_cli/archive/structured/xml_input.rs) が先頭の `4C 6F A7 94` を認識すると、CP037 で XML 宣言だけを読み、宣言の指定に従い [CP037・CP500・CP1047](../src/runtime_cli/archive/structured/xml_input/ebcdic.rs) を使い分ける。指定がない場合は CP037 を継続する。SAX の InputSource による明示指定、StAX の文字コード名、未知の名前の拒否、1バイトごとに分割した入力を [比較テスト](../tests/fixtures/Utf32XmlProbe.java) の `--utf32` で OpenJDK 8・11・17・21・25 と照合した。対象は XML の読み取りに限る。

**✅ Java 8 の Properties.storeToXML の例外生成を修正。** [出力処理](../src/wasm/bytecode/collections/map/properties/xml/output.rs) で例外を包む際、`TransformerException` の追加フィールドに null の SourceLocator を設定する。従来の生成物はフィールド不足で Wasm 検証に失敗していた。 `bash tests/compare-runtime.sh --xml-streams` で [例外の連鎖、元の例外の同一性、位置情報](../tests/fixtures/PropertiesXmlStreamProbe.java) とストリームへの書き込みを OpenJDK 8・11・17・21・25 と照合した。

JAXP の SAX ファクトリとリーダーは `namespaces`、`namespace-prefixes`、`xmlns-uris` の参照と設定を提供する。リーダー側の変更は以降のコールバックに反映し、`SAXParser.reset()` は生成時の設定とハンドラーの初期状態を復元する。入力の名前空間の整形式性は、どちらの名前空間モードでも fastxml が検査する。[SAX の名前空間設定](../src/wasm/bytecode/documents/sax/features.rs) · [OpenJDK 比較用フィクスチャ](../tests/fixtures/SaxFeaturesProbe.java)

StAX の `XMLStreamReader` は、Java の `Reader`・`InputStream` から fastxml のイベントを取得する。現在のイベント、名前空間のスコープ、属性、文書宣言、UTF-16 単位の部分テキストを参照できる。要素と属性の `QName` はカーソルとは独立した値で、`NamespaceContext` は現在のスコープを参照する。`Location` は取得時の行・列、明示されたシステム ID、文字入力の UTF-16 オフセットを保持し、構文解析例外にも使う。`nextTag()`、`getElementText()`、テキストの結合を扱う。カーソルごとのワーカースレッドは次の要求まで待機し、Java の読み取りは Wasm ストアを所有する側で呼び出す。`close()` はワーカーを解放し、入力の管理は呼び出し側に残す。バイトオフセット、相対システム ID の解決、DTD・エンティティイベント、一部のファクトリ設定は実装途上。[StAX ランタイム](../src/runtime_cli/archive/structured/stax.rs) · [名前と位置の比較](../tests/fixtures/StaxMetadataProbe.java)

**StAX の委譲とイベント生成**　[リーダーの委譲とアロケーター](../tests/fixtures/StaxUtilProbe.java)、[入力フィルター](../tests/fixtures/StaxFilterProbe.java)、[イベント生成](../tests/fixtures/StaxFactoryProbe.java)を Java 8・11・17・21・25 で比較した。StreamSource は指定されたバイト列または文字ストリームを利用する。カーソル作成時のアロケーターを使い、peek() と次の読み出しで同じイベントを返す。XMLResolver と XMLReporter は設定値を保持する。外部実体の解決と解析時の警告通知への接続は残る。

**StAX の XML 出力**　`XMLOutputFactory` から `XMLStreamWriter` と `XMLEventWriter` を生成し、`Writer`、`OutputStream`、いずれかを指定した `StreamResult` に書き込める。[出力比較](../tests/fixtures/StaxOutputProbe.java)では UTF-8、名前空間の明示指定、エスケープ、文字配列の部分出力、空要素直後のコメント・CDATA・実体参照を確認する。名前空間の自動修復とコンテキスト参照、書き込み失敗時の例外変換には未対応のケースがある。システム ID だけの出力先には未対応。

**✅ StAX の位置付き例外を OpenJDK 25 と比較済み。** [StaxMetadataProbe](../tests/fixtures/StaxMetadataProbe.java) で `XMLStreamException` の位置付きコンストラクター 2 種類について、改行を含むメッセージ、位置と原因の同一性、メッセージや位置が null の場合を照合した。

**✅ XML のストリーム処理を Java 8・11・17・21・25 で比較済み** `bash tests/compare-runtime.sh --xml-streams` で SAX の分割入力、StAX のイベント・位置・名前空間、Properties の XML 入出力を照合した。[名前空間の比較](../tests/fixtures/StaxMetadataProbe.java) では親子で同じ接頭辞を異なる URI に割り当て、子要素を抜けた後の復元も確認した。参照した Temurin 17.0.21.1 は `NamespaceContext.getPrefixes` で内側の宣言に隠れた接頭辞を除外した。Java 17 ターゲットはこの動作に合わせた。他の4リリースでは外側の宣言も列挙する。

JAXP の恒等変換は `DOMSource` とストリーム付きの `StreamSource` を受け付ける。`DOMResult` には新規文書を返すか、指定先の既存ツリーへ複製したノードを挿入する。`StreamResult` は `OutputStream` または `Writer` に出力する。XML の名前空間、コメント、処理命令、CDATA を保ち、文字エンコーディングや XML 宣言の出力設定を扱う。署名済み DOM をこの経路で出力し、OpenJDK と javawc の間で相互検証する。XSLT は [JSTL XML](#scope-jstl) と同じ [Rust 実装](../src/runtime_cli/archive/structured/dom/transform/stylesheet.rs) を段階的に拡張する。出力設定の一括操作は設定済みキーを維持し、Properties の継承元を除外し、null で初期化する。xsl:output の標準キーと既定値の分離も [OpenJDK 25 と比較済み](../tests/fixtures/XmlStylesheetProbe.java)。システム ID のみを指定する入出力は実装途上。[JAXP 変換ランタイム](../src/runtime_cli/archive/structured/dom/transform.rs) · [Java TransformerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/TransformerFactory.html)

**✅** [KeyAgreement と ExemptionMechanism](../tests/fixtures/JceServicesProbe.java) のアプリ提供 SPI を、直接指定、名前指定、登録順検索で比較した。鍵に応じたプロバイダーの遅延選択、組み込み鍵共有アルゴリズムは未対応。

**✅** [SunJCE の選択](../tests/fixtures/CryptoProviderProbe.java)、明示的な NullCipher、暗号ストリーム、XML 署名の [KeyInfo](../tests/fixtures/XmlKeyInfoProbe.java) と [パラメーター](../tests/fixtures/XmlDsigSpecProbe.java)の構築を比較した。外部鍵の取得や未対応の変換パラメーターによる署名は対象に含まない。

`javax.crypto`、`javax.net.ssl`、`java.xml.crypto` の暗号処理は Rust ランタイムから `openssl` クレートを通じてプラットフォームの OpenSSL を使う。JAR 経路で `MessageDigest` と HMAC の状態を OpenSSL に保持し、バイト配列の範囲や NIO バッファーから順次読み込めるようにした。[OpenSSL ランタイム](../src/runtime_cli/archive/crypto.rs) · [Java XML 暗号 API](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/module-summary.html)

`XMLSignatureFactory` は fastxml ベースの DOM に XML 署名を追加し、既存の署名を検証する。埋め込み署名の変換、同一文書内の参照、包括的・排他的正規化を扱い、参照のダイジェストと署名値は OpenSSL で処理する。`KeyInfo` は RSA・EC・DSA の公開鍵のほか、`X509Data` の証明書チェーン、CRL、サブジェクト名、SKI、発行者名とシリアル番号を元の順序で読み書きする。検証鍵は Java が渡した鍵または `KeySelector` で選ぶ。外部 URI、`KeyInfo` の拡張要素、追加の変換は実装途上。[DOM 署名ランタイム](../src/runtime_cli/archive/structured/dom/signature.rs) · [XML Signature Syntax and Processing](https://www.w3.org/TR/xmldsig-core/)

証明書のシリアル番号は OpenSSL BIGNUM に保持し、Java 側に `BigInteger` として渡す。`BigInteger` は文字列・符号付きバイト列との変換、整数演算、剰余演算、ビット演算、整数平方根を扱う。`X500Principal` は文字列の識別名と DER を読み込み、CRL は DER と PEM から読み込み、発行者と失効の有無を照会できる。[BigInteger ランタイム](../src/runtime_cli/archive/big_integer.rs) · [CRL ランタイム](../src/runtime_cli/archive/crypto/trust.rs)

**✅ 実装済み** [BigInteger のバイト列変換](../src/runtime_cli/archive/big_integer.rs) は、符号と絶対値を別々に渡す場合と、2の補数で非負の値を渡す場合に、WasmGC 配列の指定範囲を直接 OpenSSL に渡す。負の2の補数だけを作業配列にコピーして絶対値へ変換する。ビット演算の結果など Rust 側が所有する配列はそのまま再利用する。2の補数への変換では末尾のゼロを飛ばし、最下位の非ゼロバイトを符号反転して上位のバイトを反転する。

`Cipher` は OpenSSL EVP で AES の ECB・CBC・CTR・CFB・CFB8・OFB・GCM を処理する。ECB と CBC は PKCS#5 パディングに対応する。バイト配列と NIO バッファーを使った分割処理、IV と GCM パラメーターの指定、秘密鍵のラップとアンラップを扱う。`AlgorithmParameters` で AES と GCM のパラメーターを ASN.1 DER に変換し、読み直したパラメーターを `Cipher.init` に渡せる。GCM の復号はタグの検証に成功してから出力を書き込み、同じインスタンスでの暗号化用の鍵と IV の再利用を拒否する。その他の暗号方式と JCE のプロバイダー API は実装途上。[Cipher ランタイム](../src/runtime_cli/archive/crypto/cipher.rs) · [Java Cipher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/crypto/Cipher.html)

**✅ 暗号処理の入力コピーと出力の再確保を削減。** [MessageDigest・HMAC](../src/runtime_cli/archive/crypto.rs) と [Signature](../src/runtime_cli/archive/crypto/signature.rs) の配列更新では 8 KiB の作業配列を廃止し、検査済みの WasmGC 配列の範囲をまとめて渡す。HMAC の鍵初期化、署名用の鍵の復元、署名検証でも入力を直接参照する。呼び出し後も必要な鍵や一括署名用のメッセージはランタイム側に保持する。

[Cipher](../src/runtime_cli/archive/crypto/cipher.rs) の転送処理は入力全体の一時コピーを省き、入力の参照を解放してから出力を書き戻す。最終出力には未出力分と今回の入力長に加えて AES の1ブロック分を予約する。64 KiB を一括暗号化する Rust の単独試験では、AES-CTR・AES-GCM ともに EVP の最終処理後の出力 `Vec` の容量が 131,072 B から 65,552 B になった。これは出力用の確保容量であり、プロセス全体のピーク RSS は未測定。

`bash tests/compare-runtime.sh --crypto-ranges` で [配列範囲の試験](../tests/fixtures/CryptoRangeProbe.java) を OpenJDK 21・25 と照合した。8 KiB 前後の更新、読み取り専用バッファ、重なった入出力、短い出力配列で失敗した後の再試行、分割した認証タグ、RSA 署名の検証を含む。

**✅ AES-GCM の認証失敗時の出力を OpenJDK 21・25 と照合済み。** 別の配列に復号する場合は、先行する `update` の入力も含めてタグを除いた平文の長さだけ、指定オフセットからゼロで消去して `AEADBadTagException` を投げる。入力がタグ長に満たない場合は消去しない。ヒープの `ByteBuffer` も同様に扱い、読み取り専用のヒープ入力とヒープ出力の組み合わせでは出力を保持する。直接バッファはビューの先頭から出力予定範囲の末尾まで消去し、スライスの外側と入出力位置を保つ。これらのバッファ種別の区別には更新後のコンパイラで生成した Wasm を使う。

同一配列に対しては未認証の平文を公開しないため、javawc は認証失敗時に書き戻さない。出力開始位置が入力開始位置より後で重なる場合は OpenJDK と一致した。同一位置からの上書きでは、試験した SunJCE が認証失敗時にも配列の内容を変える場合があり、この差は残る。

`Signature` は OpenSSL で RSA PKCS#1、RSA-PSS、ECDSA、DSA、Ed25519、Ed448 の署名と検証を行う。鍵ペアを生成し、PKCS#8 の秘密鍵、X.509 形式の公開鍵、X.509 証明書から得た公開鍵を扱う。RSA-PSS はハッシュ、MGF1 のハッシュ、ソルト長を設定できる。ECDSA と DSA は P1363 の固定幅表現を扱う。鍵生成と署名の乱数は OpenSSL から取得する。[署名ランタイム](../src/runtime_cli/archive/crypto/signature.rs) · [Java Signature](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/Signature.html)

`SSLContext` はプラットフォームの信頼ストアを読み込み、TLS 1.2 と 1.3 のクライアント・サーバー用 `SSLEngine` を作成する。NIO バッファーを通じてハンドシェイク、TLS レコードの暗号化と復号、終了通知を処理する。名前の照合は `SSLParameters` の `HTTPS` 設定で有効にする。暗号スイートと ALPN の設定を OpenSSL に渡し、ネゴシエーション結果を Java から参照できる。[TLS レコードの実装](../src/runtime_cli/archive/crypto/engine.rs) · [Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html)

`SSLEngine`、`SSLSocket`、`HttpClient` の `SSLSession` から、接続で交換した証明書チェーンと主体名を取得できる。チェーンは末端証明書を先頭にし、配列を呼び出しごとに作る。相手の証明書がなければ `SSLPeerUnverifiedException` を返し、自分の証明書を送っていなければ `null` を返す。`X509Certificate` の主体・発行者は、DER と RFC 2253・RFC 1779・正準形式で参照できる。[証明書チェーンの取得](../src/runtime_cli/tls/session.rs) · [Java SSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSession.html)

`SSLSessionContext` は各 `SSLContext` のクライアント・サーバー別にセッションを管理する。Java から ID、作成時刻、最終利用時刻、検索、列挙、容量、期限を扱える。OpenSSL は同じネイティブコンテキストと互換性のある設定で TLS 1.2・1.3 を再開し、最終利用時刻を更新する。サーバーは TLS 1.2 のセッション ID と TLS 1.3 のステートフルなチケットを使う。無効化、期限切れ、容量超過でキャッシュから外れたセッションは再開されず、確立済みの接続は通信を続けられる。[セッション管理](../src/runtime_cli/tls/session.rs) · [TLS の再開](../src/runtime_cli/tls/resumption.rs) · [Java SSLSessionContext](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionContext.html)

`SSLSession` は `putValue`・`getValue`・`getValueNames`・`removeValue` で Java オブジェクトを保持する。キャッシュからの取得や TLS 再開後のセッションで値を共有する。値の追加・置換・削除は `SSLSessionBindingListener` に通知する。HTTPS 応答からも同じ値を読み取れる。すでに取得したセッションは無効化後も値を保持する。[値の保持](../src/runtime_cli/archive/crypto/session/values.rs) · [Java SSLSessionBindingListener](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionBindingListener.html)

`ExtendedSSLSession` は OpenSSL のハンドシェイクで交換した署名方式、SNI のサーバー名、添付された OCSP 応答を公開する。クライアント証明書を要求しないサーバーは OpenSSL が求めた双方共通の署名方式をローカル側の候補として返す。HTTPS 応答も読み取り専用の拡張セッションを公開する。[TLS メタデータ](../src/runtime_cli/tls/metadata.rs) · [Java ExtendedSSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/ExtendedSSLSession.html)

Java 25 の `SSLEngine` と `SSLSocket` は TLS 1.2・1.3 の鍵素材をバイト配列または `SecretKey` として取得できる。導出に OpenSSL の HMAC と HKDF を使う。再開した接続は接続固有の鍵素材を保持し、同じセッション ID の検索結果は最新の接続を指す。HTTPS 応答経由のエクスポートは OpenJDK と同様に `UnsupportedOperationException` を返す。[TLS エクスポーター](../src/runtime_cli/tls/exporter.rs)

`SSLParameters.setServerNames` はリストをコピーする。クライアントのエンジンやソケットで `host_name` を明示したり、空リストで SNI を無効にしたりできる。`HttpClient` は URI の DNS 名を優先し、IP リテラルでは設定した名前を使う。セッション再開時は実際に送る名前も照合する。SNI の独自タイプの送信は実装途上。[OpenSSL の設定](../src/runtime_cli/tls.rs) · [Java SSLParameters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLParameters.html)

サーバー側の `SSLParameters.setSNIMatchers` は Java のマッチャーを保持する。OpenSSL は ClientHello の処理を中断し、`SSLEngine` の委譲タスクまたは `SSLSocket` の接続処理で判定を実行してから再開する。再開接続も判定する。`SNIHostName.createSNIMatcher` は `Pattern` と NIO の `PathMatcher` が使うエンジンで、ASCII 名と国際化ドメイン名の全体を照合する。新しい Wasm は対象 JDK を渡し、構文エラーの理由と位置を受け取る。旧形式は Java 25 の規則を使う。[Java 25 との比較](../tests/fixtures/SniPatternProbe.java)で先読み、後方参照、大文字小文字、構文エラーを確認した。[SNI コールバック](../src/runtime_cli/tls/matcher.rs) · [Java SNIMatcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SNIMatcher.html)

サーバー側の `SSLEngine` と `SSLSocket` は `setHandshakeApplicationProtocolSelector` で Java の ALPN セレクターを登録できる。接続オブジェクトとクライアントの提示順を保った変更不可リストを渡す。提示された名前を返すと選択し、空文字列を返すと ALPN を省略する。`null` または未提示の名前を返すと `no_application_protocol` で接続を拒否する。エンジンでは委譲タスク、ソケットではハンドシェイクを開始した操作が呼び出す。選択結果はサーバー側のセッション再開条件に含める。[ALPN コールバック](../src/runtime_cli/tls/alpn.rs) · [Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html) · [Java SSLSocket](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSocket.html)

エンジンとソケットで `getHandshakeSession()` を実装した。OpenSSL の交渉が進むにつれてプロトコル、暗号スイート、SNI、署名方式、証明書チェーンを Java 側のセッションへ反映する。完了時には同じ Java オブジェクトを `getSession()` から返し、登録済みの値を引き継ぐ。TLS 1.2 の ALPN コールバックは OpenJDK より早い段階で動作する。この時点で複数の暗号スイートが候補にある場合、OpenSSL が選択するまで暗号スイートは未確定となる。[交渉中のセッション](../src/runtime_cli/tls/session.rs) · [OpenSSL の暗号スイート取得](https://docs.openssl.org/master/man3/SSL_get_current_cipher/)

`KeyStore` は PKCS#12 の信頼済み証明書を読み込む。`CertificateFactory` で単一の DER・PEM 証明書を読み込み、初期化したストアへ登録することもできる。`TrustManagerFactory` の `PKIX` と `SunX509` は初期化時点の証明書を保持する。`SSLContext.init()` にそのマネージャーを渡すと、`SSLEngine` と `HttpClient` が指定したアンカーで検証する。空の信頼ストアは接続相手を拒否する。[信頼ストアの実装](../src/runtime_cli/archive/crypto/trust.rs) · [Java TrustManagerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/TrustManagerFactory.html)

PKCS#12 の秘密鍵はエントリー単位で保持し、`KeyStore.getKey()` または `KeyManagerFactory.init()` でパスワードを検証して復号する。`SSLContext.init()` に組み込みの鍵マネージャーを渡すと、`SSLEngine` と `HttpClient` が相互 TLS に使える。OpenSSL は相手が要求した認証局と署名方式に合う証明書チェーンを選ぶ。サーバー側 `SSLEngine` はクライアント証明書を要求または必須にできる。[鍵ストアの実装](../src/runtime_cli/archive/crypto/trust/keys.rs) · [TLS 証明書の選択](../src/runtime_cli/tls/identity.rs)

`SSLContext.init()` で Java 定義の `X509ExtendedKeyManager` を登録し、`SSLEngine` と `SSLSocket` のサーバー認証やクライアント認証に使える。ソケットは `X509KeyManager` も受け付ける。OpenSSL の証明書選択を中断し、接続、鍵種別、認証局を Java に渡す。Java が選んだエイリアスの鍵と証明書チェーンを OpenSSL に設定して再開する。OpenSSL にある鍵を再利用し、他の Java プロバイダーからは DER の証明書と PKCS#8 の鍵を取得する。エクスポートできない鍵は実装途上。[Java 鍵選択の実装](../src/runtime_cli/tls/identity/selection.rs) · [Java X509ExtendedKeyManager](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/X509ExtendedKeyManager.html)

クライアント・サーバー双方の `SSLEngine` と `SSLSocket` は、Java 定義の `X509TrustManager` と `X509ExtendedTrustManager` で接続相手の証明書を検証できる。OpenSSL の検証を一時停止し、チェーンと認証方式を Java に渡す。拡張マネージャーには接続も渡すため、交渉中のセッションを参照できる。エンジンでは委譲タスク、ソケットではハンドシェイクを開始する操作で検証し、拒否時には元の Java 例外を原因として保持する。通常の信頼マネージャーには、JSSE がコールバック後に `SSLParameters` で指定された HTTPS の接続先照合を適用する。独自の拡張マネージャーは照合を担当し、接続を受け取る組み込みの検証メソッドにも委譲できる。サーバーはクライアント証明書を要求するとき、`getAcceptedIssuers()` が返した証明書のサブジェクトを認証局一覧として提示する。[Java 証明書検証の実装](../src/runtime_cli/tls/verification.rs) · [OpenSSL 3.0 の検証再試行](https://docs.openssl.org/3.0/man3/SSL_set_retry_verify/)

バイナリアーカイブで TCP の `Socket` と `ServerSocket` を開き、ストリームから読み書きできる。`SSLContext` のファクトリは `SSLSocket` と `SSLServerSocket` を作成し、鍵・信頼ストア、暗号スイート、ALPN、クライアント認証を TCP 上の TLS に反映する。接続、読み取り、受け付けにタイムアウトを適用する。接続済みの TCP ソケットにはクライアントとサーバーの両方で TLS を重ねられる。サーバーはファクトリ呼び出し時に先読み済みの有限ストリームを読み切って閉じ、TCP の続きと合わせて TLS に渡す。読み取りタイムアウトは元のソケットと共有し、`autoClose=false` で TLS が正常に終了すれば元の接続を平文で再利用できる。TLS の多重化と独自ソケットへの対応は実装途上。[ソケットの実装](../src/runtime_cli/archive/crypto/socket.rs)

`Socket` と `SSLSocket` は入出力を個別に終了し、その状態を取得できる。TCP と TLS 1.3 では送信終了後も応答を受信できる。TLS 1.2 は相手の `close_notify` に応答して自分の送信側を閉じる。`autoClose=false` の TLS では終了通知を TLS 層で処理し、元の TCP 接続を再利用できる。[Java Socket](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/net/Socket.html#shutdownOutput())

バイナリアーカイブの `HttpClient` は、構築時の既定 `SSLContext` またはビルダーで指定したインスタンスを使う。ビルダーから受け取る `SSLParameters` はコピーし、指定された TLS バージョンと暗号スイートで接続する。同期・非同期送信とも、独自の信頼マネージャーや拡張鍵マネージャーが必要なときは OpenSSL のハンドシェイクを中断し、Java オブジェクトを所有する Wasmtime ストアで呼び出す。拡張マネージャーは接続ごとに同じ `SSLEngine` から交渉中のセッションを参照できる。既定の信頼設定では HTTPS の接続先名を照合する。リダイレクト前の応答も含め、`HttpResponse.sslSession()` で交渉結果を取得できる。WASI HTTP ホストの HTTPS 接続と CONNECT トンネルも OpenSSL を使う。[HTTPS トランスポート](../src/runtime_cli/http_tls.rs) · [Java へのコールバック](../src/runtime_cli/archive/http/handshake.rs) · [Java HttpClient.Builder](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.Builder.html)

バイナリ経路の HTTPS は ALPN で HTTP/2 を優先し、必要に応じて HTTP/1.1 を選ぶ。平文 HTTP では、HTTP/2 を優先する場合に最初の要求で `h2c` を提示し、受理後のストリーム 1 で同じ要求の応答を受け取る。サーバーが HTTP/1.1 で応答した場合は、その応答を返す。クライアントとリクエストの両ビルダーから優先バージョンを設定でき、応答と `BodyHandler` の `ResponseInfo` は実際のバージョンを返す。HTTP/2 接続は同じクライアントと接続先の間で再利用し、本文のフロー制御とキャンセルをストリームごとに扱う。プッシュの有無に応じて接続を分ける。[平文 HTTP/2 の実装](../src/runtime_cli/archive/http/cleartext.rs) · [h2c アップグレード](https://www.rfc-editor.org/rfc/rfc7540.html#section-3.2) · [HTTP/2 over TLS](https://www.rfc-editor.org/rfc/rfc9113.html#section-3.2)


### 実装順

1. `javawc-cli inspect` とアーカイブ入力で JAR・WAR・Spring Boot の構成、クラスファイルのバージョン、依存関係の順序を確認する。ここまで実装済み。
2. クラスファイルのデコード・検証と、基本命令から WasmGC へのコンパイルを通す。現時点では `compile --entry` が `tableswitch` と `lookupswitch` を含む分岐の型をスタックマップで検証し、WAR や Spring Boot の依存 JAR も含めて到達可能な呼び出しをリンクする。一つのゲストスレッドで `ConstantValue`、スーパークラスと対象インターフェースの初期化順序、`<clinit>` の再入と失敗を扱う。WasmGC 上でコンストラクター、インスタンスフィールド、継承、クラスとインターフェースへのキャスト、仮想呼び出しを実行する。インターフェースの既定メソッド、`Interface.super`、静的・非公開メソッド、ジェネリクスのブリッジをリンクする。例外テーブルに従って例外オブジェクトを受け渡す。プリミティブ配列と参照配列の読み書き、多次元配列、配列の共変性、`clone`、`System.arraycopy` を実装した。アーカイブ内の依存先が欠落または変更された場合に、フィールドアクセス、メソッド呼び出し、クラスリテラルから捕捉可能なリンク例外を送出する。その他のシンボル解決箇所、ランタイム生成メッセージの残り、Rust ランタイム内のフレーム、クラス初期化を待つ複数スレッドの処理は実装途上。[バイトコードコンパイラ](../src/wasm/bytecode.rs)
3. Rust 標準ライブラリのブートストラップと動的なクラス定義・リンクを接続する。バイナリ経路に UTF-16 の `String` とその基本コンストラクター、引数配列、標準出力・標準エラー、`System.exit` を接続した。リンク済みの型に対してメソッド・コンストラクター・フィールドの検索と列挙を実装した。リフレクションは通常の呼び出しと同じ実装とフィールドを使い、アクセス制御、ボックス化、拡大変換を行う。互換性と性能の基準を個別に記録する。[バイナリ経路のリフレクション](../src/wasm/bytecode/reflection.rs)
4. 通常 WAR と Spring Boot の起動経路を接続し、Servlet、HTTP クライアント、クラスパスリソース、サービスプロバイダーの統合を確認する。通常 JAR の `Main-Class` と Spring Boot の `Start-Class` を起点にアプリをコンパイルし、`javawc-cli run` の埋め込み Wasmtime で起動できる。`ClassLoader` と `Class` のストリーム API は、入れ子のライブラリ、親ローダーの優先、マルチリリースを反映したリソースを Wasm から読み取る。`.class` は仮想クラスとして提供する。`ClassLoader.loadClass` が配備物を名前で検索し、直接呼び出しと `Method.invoke` は対応する Rust ランタイムまたは WasmGC の本体を実行する。Servlet コンテナ、Spring Boot フレームワークの起動、動的クラス定義は実装途上。

**✅ 比較済み** [Linux の AOT キャッシュ](../tests/compare-aot-cache.sh) は既定の保存先が読み取り専用でも既存の成果物を読み、新規分を一時ディレクトリ内のユーザー専用領域に保存する。Java 25 の通常 JAR を直接実行した場合と変換済み Wasm を実行した場合で同じ `.cwasm` の再利用と OpenJDK との出力一致を確認した。`--no-aot-cache` と保存先に `off` を指定する場合も区別した。

**✅ 比較済み** [Spring Core 7.1.0](../tests/fixtures/boot/CoreProbe.java) の同一の実行可能 JAR を OpenJDK 25 と javawc-cli / Wasmtime で比較した。バージョン、リソースの存在確認、UTF-8 本文、相対パスの正規化結果が一致した。

**✅ Spring Core の AOT 再利用を計測済み** `findSpecial` 最適化を含む開発ビルドで [比較スクリプト](../tests/compare-spring.sh) を `core --measure` で実行した。Linux、Java 25、`RAYON_NUM_THREADS=2`、Wasm 78,364,000 B。空の専用キャッシュからの初回 `run` は 266.53 秒、最大 RSS は 4,345,568 KiB。再利用時は 2.36、2.35、2.01 秒で、最大 RSS の中央値は 402,732 KiB。4 回とも OpenJDK と出力が一致し、初回に作られたキャッシュの inode、更新時刻、サイズも維持された。JAR の変換時間は含まない。これは初回と再利用時の差であり、`findSpecial` 単独の短縮量は測っていない。

**✅ 比較済み** `inspect --resolve-class-path` と Wasm コンパイラは同じクラス索引を使う。通常の検査は外部依存先を走査しない。オプション指定時はマニフェストのローカル依存先を解決し、同名クラスの候補と物理パスを探索順に表示する。候補が 1 件の名前は索引内に位置を直接保持し、複数候補だけにリストを確保する。通常 WAR の公開ルート除外を単体テストで確認した。`--inspect-multi-release` で OpenJDK 25 の `jdk.util.jar.version` を切り替え、8・11・17・21・25 の選択結果と表示を照合した。[Spring Boot の比較](../tests/compare-boot.sh) では OpenJDK 21・25 の JAR・WAR で親ローダー・外部依存先・ネストした JAR・アプリ本体の候補順を確認した。

**✅ 比較済み** [通常の実行可能 JAR](../tests/fixtures/ArchiveLayoutProbe.java) に `WEB-INF/`・`BOOT-INF/` の片方または両方を含めた場合、内部のディレクトリや JAR をクラスパスに追加せず、マニフェストの `Class-Path` を解決する。`--archive-layout` で OpenJDK 8・11・17・21・25 と比較した。[Spring Boot Loader 4.2.0](../tests/compare-boot.sh) では両方のディレクトリがある場合も `JarLauncher` と `WarLauncher` に応じて探索対象を切り替え、OpenJDK 25 と照合した。

**✅ PropertiesLauncher の標準プロパティ展開を比較済み。** [起動設定の比較](../tests/compare-boot-profile.sh)で Spring Boot Loader 4.2.0 と OpenJDK 21・25 を使用した。`Loader-Config-Name` から対象 Java バージョン別の設定を選択し、`loader.main`、`loader.system`、`loader.args` に反映した。JAR の直接実行、元の JAR と設定を移動した後の Wasm 実行、起動時の上書きを確認した。OpenJDK 25 では既存の [PropertiesLauncher 比較](../tests/compare-boot-properties.sh) 23 件も通過した。

**✅ PropertiesLauncher の別名パスを比較済み** [URL 別名の比較](../tests/compare-boot-aliases.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で各15件実行した。同一のファイルを指す別の URL は検索順を維持し、同一 URL の再指定は重複を除く。シンボリックリンク経由の JAR ではリンクの位置を基準にマニフェストの相対依存を解決する。クラス選択、URL 件数、リソース列挙順、元の JAR と依存先の移動後の単体 Wasm 実行を確認した。 外部 JAR の有無による埋め込みパスの前方一致、入れ子の JAR とディレクトリの別名、検索範囲が重なる場合の重複除去も含む。OpenJDK 25 では [入れ子パス](../tests/compare-boot-nested-paths.sh) 10件と [ディレクトリ探索](../tests/compare-boot-directory.sh) 9件も比較した。

**✅ PropertiesLauncher の親クラスローダー設定を比較済み** [マニフェスト依存先の起動設定](../tests/compare-boot-parent-config.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で各 4 ケース照合した。推移的な依存 JAR、外部ディレクトリ、明示的な `classpath:` 指定、外側の JAR の優先を確認した。設定で選択した `loader.path` と `loader.main` での直接起動、配備物を移動した後の Wasm 実行、`inspect --resolve-class-path` の依存先表示も確認した。

**✅ PropertiesLauncher のマルチリリース設定を比較済み** [バージョン別の起動設定](../tests/compare-boot-versioned-config.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で各 4 ケース照合した。外側の JAR のルート、`BOOT-INF/classes/`、明示的な `classpath:` で対象リリース以下の最新の設定から起動クラスと引数を選び、マルチリリース無効時は基本版を使う。元の JAR を移動した後の Wasm で確認した。Java 25 では既存の [JarLauncher と WarLauncher の比較](../tests/compare-boot-versions.sh) も通過した。

**✅ PropertiesLauncher のホーム設定を比較済み** [ホームのマニフェストと起動設定](../tests/compare-boot-home.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で各 9 ケース比較した。`loader.home`、`loader.config.name`、`loader.config.location` は設定ファイルを探す前に起動時のプロパティと明示された環境変数から展開する。ホームの `META-INF/MANIFEST.MF` は属性ごとに実行 JAR の値に優先する。通常の `inspect` はホームを読まず、`--resolve-class-path` で外部クラスを検出する。ホームが指定した外部起動クラスは元の配備物を移動した後も Wasm 単体で実行できた。

**✅ 比較済み** [PropertiesLauncher のアーカイブ内設定](../tests/compare-boot-properties.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で比較した。ルートと `BOOT-INF/classes/` の探索順、設定ファイル名・場所の指定、`loader.main`、`loader.args`、設定値の参照、既定値を確認した。`loader.path` はアーカイブ内の追加ディレクトリと配下の JAR・ZIP を対象に、同名クラスの選択、URL の重複排除、リソース列挙順を比較した。[実装](../src/java/binary_archive/boot.rs)

**✅ 比較済み** [PropertiesLauncher の実行時設定](../tests/compare-boot-properties.sh) で OpenJDK 17・21・25 と各18ケースを比較した。コンパイル済み Wasm では `loader.args` の実行ごとの上書き、`-D` と `--env` の優先順位、入れ子の既定値、`loader.system` によるクラス初期化前の反映を確認した。JAR 直接実行では起動クラス、アーカイブ内の設定ファイルと探索先の変更も反映する。これら3項目は Wasm 生成時に固定する。[共通化した Properties デコーダー](../src/java/properties.rs) は `--properties-load` で Java 8・11・17・21・25 の読み込みと例外を比較できる。

**✅ 外部 JAR の共有を実装・比較済み** 配備物の解析中は、親・子ローダーと内部ディレクトリが同じ外部 JAR のバイト列と ZIP 索引を共有する。非圧縮の入れ子ライブラリは範囲と CRC を検証して参照する。論理名と物理名のリソースは同じ格納項目を参照し、Boot の URL 生成時に区別する。`java::binary_archive::tests` の 8 件と OpenJDK 17・21・25 の入れ子探索の比較に合格した。[48 MiB の格納データを含む測定例](../tests/measure-boot-index.sh) では、この環境の開発ビルドで `inspect --resolve-class-path` の出力を維持し、最大 RSS は 224,052 KiB から 110,424 KiB になった。コンパイルやアプリ実行時の測定は含まない。

**✅ 解析時の依存 JAR の共有を比較済み** 同じサイズの外部 JAR と入れ子の JAR を 16 KiB ずつ最後まで比較し、完全一致した場合はバイト列と ZIP 索引を共有する。[Java 25 の比較](../tests/compare-archive-copies.sh) で同サイズの 3 種類・計 6 個の JAR を使い、CRC が一致する異なる内容を区別し、URL の列挙順と個別の読み取り位置を維持し、破損した複製を拒否することを確認した。[ピーク RSS 測定](../tests/measure-archive-copies.sh) では 16 MiB の依存先を 1 個から 6 個にしたとき、今回の Linux デバッグビルドの `inspect --resolve-class-path` で通常 JAR は 68,496 → 68,952 KiB、Boot は 66,728 → 65,980 KiB、WAR は 65,864 → 65,924 KiB だった。変更前は通常 JAR で 70,076 → 86,976 KiB だった。

**✅ 依存 JAR のリリース別索引を共有・比較済み** 同一内容の JAR は配備物の解析中にマニフェストと対象 Java 版のエントリー一覧を共有し、部分ディレクトリの索引は独立させた。[比較テスト](../tests/compare-boot-shared-jar.sh) で 6 個の別 URL、版別リソース、独立した読み取り位置を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で確認した。`bash tests/measure-archive-copies.sh --entries` と同じ構成で、開発版の `inspect --resolve-class-path` のピーク RSS を各 3 回測定した。中央値は 6,001 項目の JAR を 24 個含む WAR で 85,936 から 61,368 KiB、60,000 項目の単独 JAR で 83,524 から 71,112 KiB に減り、出力は変更前と一致した。実行時や AOT のメモリはこの測定に含まない。

**✅ プロバイダーの宣言検索を最適化・比較済み** クラスパスの索引を二分探索し、サービス宣言の有無を確認する。Java 25 の `tests/compare-runtime.sh` で `--charset-provider` のアプリ内・マニフェスト依存・名前付きモジュールと `--bundle-control-provider` を OpenJDK と照合した。

**✅ 署名付き JAR の複数 URL を比較済み** `bash tests/compare-runtime.sh --jar-class-resources --signed` で署名付きの同一 JAR を別名で 2 個配備し、両方の URL でクラスの読み取り前は証明書が未取得、読み切った後は取得可能になることを OpenJDK 8・11・17・21・25 と照合した。

**✅ 同一 JAR のリソース範囲を共有・比較済み** [6 URL の比較](../tests/compare-boot-shared-jar.sh) で OpenJDK 17・21・25 と照合した。単一 Wasm の生成時、同じリソース名に一致する同一 JAR の同じ項目は展開と仮想クラス生成を 1 回にまとめる。URL・モジュール・アクセス権・読み取り位置は個別に保持する。Java 25 の比較例で 131,071 バイトのリソースへの表内参照が 6 件から 1 件に減り、参照表の総量が 31,084 から 25,808 バイトになった。分割出力では所属を追跡するため従来どおり個別に処理する。[分割 JAR・WAR](../tests/compare-split-jar.sh) と [CRC 衝突・破損](../tests/compare-archive-copies.sh) も確認した。

**✅ 同一内容の依存 JAR の格納を共通化・比較済み** 異なる URL にある同一内容の依存 JAR は仮想化を 1 回にまとめ、Wasm に同じブロック参照表を重複して格納しない。[6 個の JAR を列挙する比較](../tests/compare-boot-shared-jar.sh) で、元の JAR を移動した後の Wasm でも URL 数、各ストリームの読み取り位置とメソッドの戻り値が OpenJDK 17・21・25 と一致した。Java 25 の比較例では参照表の重複が 5 件から 0 件に減り、参照表の合計は 40,616 バイトから 30,256 バイトになった。

**✅ PropertiesLauncher の外部ディレクトリ探索順と重複パスを修正・比較済み** [比較テスト](../tests/compare-boot-directory.sh) で Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 の各 8 ケースを照合した。ディレクトリで見つけた JAR を後から明示した場合にも内部ライブラリを探索する。通常の JAR と `!/` 付きのルートは別 URL として列挙し、同一 URL は初出位置に保つ。兄弟名は UTF-16 順に比較し、深さ優先で探索する。クラス選択、リソース列挙順、URL 数、元の配備物を移動した後の Wasm 単体起動を確認した。

**✅ 比較済み** [PropertiesLauncher の外部 JAR 内の探索](../tests/compare-boot-nested-paths.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で各 6 ケース比較した。`tools.jar!/lib` と `jar:file:/…/tools.jar!/lib/` のディレクトリ・入れ子の JAR と ZIP、重複パス、`tools.jar!/` と `tools.jar` の探索順、アーカイブ移動後の Wasm 単独起動を確認した。マルチリリース JAR のクラス選択とリソースの論理名・物理名、`URL.openStream()` と `JarURLConnection.getJarFile()` の内容も照合した。入れ子のライブラリは非圧縮で格納する。

**✅ 外部 JAR ごとのマニフェストを比較済み** [PropertiesLauncher の比較](../tests/compare-boot-nested-paths.sh)を拡張し、Spring Boot Loader 4.2.0 と OpenJDK 21・25 で各 7 ケースを照合した。同一内容の依存 JAR を 3 つの外部アーカイブに格納し、外側のマニフェストの有無、タイトル、マルチリリース設定を変えた。ディレクトリは外側のマニフェストを返し、依存 JAR は自身のマニフェストを返す。両者の `isMultiRelease()` は格納元の設定に従う。`tools.jar` と `tools.jar!/` はルートの Java 21 用リソースを選び、元の配備物を退避した後もディレクトリのマニフェストを取得できた。Java 25 では JarLauncher と WarLauncher のバージョン別リソース比較も再実行した。

**✅ PropertiesLauncher のディレクトリのパッケージ属性と封印を比較済み** [探索テスト](../tests/compare-boot-nested-paths.sh)を拡張し、Spring Boot Loader 4.2.0 と OpenJDK 21・25 で各 10 ケースを照合した。ディレクトリごとの探索範囲とコードソースを維持し、格納元の解析済みマニフェストを共有する。`tools.jar!/probe` ではメイン属性の実装名と `sample/` セクションのバージョン・封印を取得し、別のコードソースから同じパッケージにクラスを追加すると `SecurityException` になる。封印のない外部 JAR、マニフェストなし、アプリ内ディレクトリでは同じ Package インスタンスを共有した。Java 25 で[読み込み順の比較](../tests/compare-boot-packages.sh)も 6 構成 × 3 順序の全 18 ケースが一致した。

**✅ 比較済み** [PropertiesLauncher のローカル file URL](../tests/compare-boot-file-paths.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で検査した。`loader.path` と `loader.config.location` の相対・絶対パスで、空白、日本語、プラス記号、カンマを含む外部 JAR・ディレクトリ・設定ファイルを解決する。起動クラス、依存クラス、重複 URL の除外、同名リソース列挙順、元の配備物を移動した後の Wasm 単独実行を比較した。アーカイブ由来の探索先は復号後にも `loader.home` 配下に制限する。

**✅ PropertiesLauncher の設定名と既定値を比較済み** [起動設定の比較](../tests/compare-boot-properties.sh) で Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 の各 37 件を確認した。`${region:local}` は `region:local`、`region`、既定値の順で解決する。起動クラス、依存 JAR の探索順、起動引数、システムプロパティへの反映、環境変数名の大文字化、循環参照による起動失敗を検証した。 未使用の設定にある循環参照と、設定名末尾のカンマも対象に含む。

**✅ PropertiesLauncher のアーカイブルートを比較済み** `loader.path` の `/`、`./`、空の値、先頭の空要素で実行 JAR 内の JAR・ZIP を探索する。`.` は先に `loader.home` を探索する。末尾の空要素の除外と、カンマのみの場合の `lib` 選択を含め、クラスの選択結果、URL 件数、リソースの列挙順を確認した。

**✅ 比較済み** [PropertiesLauncher の外部依存と設定ファイル](../tests/compare-boot-properties.sh) を Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で検証した。`loader.home` 配下のディレクトリ、JAR・ZIP、アーカイブ内の同名パスを指定順に解決し、重複を除外する。通常の `inspect` は外部ファイルを走査せず、`--resolve-class-path` でコンパイル時の探索先を確認できる。既定の `loader.properties`、設定名とファイル指定、外部クラスからの起動、リソースの列挙順、元の JAR と外部ファイルの移動後の Wasm 実行を比較した。外部依存の URL は仮想パス `@external/` を使う。外部リソースと選択した設定値が Wasm に含まれるため、機密情報を含むファイルは入力に含めない。

**✅ 比較済み** [PropertiesLauncher の外部 JAR が参照するマニフェスト依存](../tests/compare-boot-manifest.sh) を、Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 で比較した。参照元 JAR を基準として `Class-Path` をたどり、循環・重複・欠落・空白を含むパスを扱う。親と子の重複判定は独立しており、暗黙の依存先は `getURLs()` に追加しない。検査時の候補順、実行時のクラス選択とリソース列挙、元のファイルを移動した後の Wasm 単独実行を確認した。

**✅ 比較済み** [Spring Boot Loader 4.2.0 のクラスパス](../tests/fixtures/boot/BootPathProbe.java) について、ZIP にディレクトリ項目がない `classes/` と圧縮された入れ子の JAR をアプリの探索先から除外した。外側からのリソース取得、ローダーの URL 件数、同名クラスの選択を OpenJDK 25 と実行可能 JAR・WAR の両方で確認した。

**✅ アプリが生成する Boot 子ローダーの検索と委譲を比較済み** [子ローダー比較](../tests/compare-boot-child-loader.sh)の `--constructed` で Boot Loader 4.2.0 と OpenJDK 17・21・25 の実行可能 JAR・WAR 計 6 件を照合した。`LaunchedClassLoader` の両コンストラクターと `JarUrlClassLoader` の派生クラスで、URL ごとの検索範囲、クラスの同一性、空の検索パス、親への委譲を確認した。

**✅ Boot 子ローダーのパッケージ属性を比較済み** [子ローダー比較](../tests/compare-boot-child-loader.sh)の `--archive-package` で、Boot Loader 4.2.0 と OpenJDK 17・21・25 の JAR・WAR 計 6 件を照合した。展開済みフラグが有効な場合の `Archive.getManifest()`、明示したマニフェストと依存 JAR の属性の優先、シーリング、`IOException` 時の既定値、その他の例外後の再試行を確認した。ホスト上の展開済みディレクトリからの直接起動は未検証。

**✅ Spring Boot の JAR キャッシュとローダー終了処理を比較済み** [Boot Loader 4.2.0 の比較](../tests/compare-boot-loader-close.sh)で OpenJDK 17・21・25 と照合した。`JarUrlClassLoader.clearCache()` 後は外側の JAR と取得済みのファイルを維持し、`nested:` の再接続時に新しい `JarFile` を共有する。`close()` によるストリーム取得元の解放、繰り返し呼び出し、終了後のリソース検索とロード済みクラスの同一性も確認した。

**✅ Spring Boot の起動クラス名を比較済み** [起動名の比較](../tests/compare-boot-entry-names.sh)で Boot Loader 4.2.0 の JarLauncher・WarLauncher・PropertiesLauncher を OpenJDK 17・21・25 と照合した。外側の `Main-Class` はスラッシュ区切りも受け付け、`Start-Class` と `loader.main` で同じ表記を使うと初期化前に失敗する。各バージョンで 8 件ずつ、ローダーのクラス名と定義元、`Class.forName` の同一性、リソース取得、終了コードと標準出力・標準エラーを確認した。配備物のクラス定義に従って `JarUrlClassLoader` を WasmGC の継承階層に含め、親クラスの名前・修飾子・定義ローダー、`isInstance`・`isAssignableFrom` の結果、ローダーのコード取得元が存在することも比較した。

**✅ 比較済み** [親ローダーが定義した Start-Class](../tests/fixtures/boot/BootMainProbe.java) でも起動できる。Boot Loader 4.2.0 の宣言メソッド検索順、非公開 static メソッド、戻り値の破棄、引数の受け渡しを確認した。[起動メソッドの比較](../tests/compare-boot-main.sh)では、継承メソッドしかないときはクラス初期化前に `NoSuchMethodException` が発生し、インスタンスメソッドを選んだときは初期化後に `NullPointerException` が発生することを確認した。いずれも Wasm の実行時に発生し、`InvocationTargetException` には包まない。初期化が例外で失敗した場合は `ExceptionInInitializerError` と原因の例外が先に報告される。Loader 2.7.18（Java 8・11・25）、3.5.0（17・21）、4.2.0（25）で標準出力、標準エラー、終了コードを比較した。

**✅ PropertiesLauncher の起動プロパティ**　[起動時の比較](../tests/compare-boot-startup-properties.sh)で Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 を使用した。明示した `loader.*` の保持、引数と設定値の展開、実行時の上書き、`System.setProperties(null)` による復元を照合した。設定ファイルから公開した値はリセット後に残らない。Java 25 では[通常 JAR](../tests/compare-jar-view.sh)のマルチリリース指定の復元も5設定で一致した。

**✅ PropertiesLauncher の外部設定 JAR**　[Spring Boot Loader 4.2.0 の比較](../tests/compare-boot-jar-config.sh)で、OpenJDK 17・21・25 と通常の JAR URL、`#runtime`、上限 17、強制有効化、無効化、設定の欠落、環境変数による指定を照合した。設定 JAR を移動した後も Wasm から起動できた。各バージョンで通常の `inspect` と外部参照を許可した検査の違いを確認した。Java 25 では `jwc.config.json` と CLI 引数で起動クラス、依存ディレクトリ、設定名を選択し、[既存のファイル URL 比較](../tests/compare-boot-file-paths.sh)も再実行した。

**✅ マルチリリース JAR の起動設定**　[通常 JAR](../tests/compare-jar-view.sh) で OpenJDK 8・11・17・21・25 と `jdk.util.jar.version` の 16・7・99、`jdk.util.jar.enableMultiRelease` の false・force を比較した。アプリと依存 JAR のクラス、論理名と物理名からのリソース取得、元ファイルを移動した後の Wasm 起動を確認した。[Spring Boot Loader 4.2.0](../tests/compare-boot-versions.sh) では Java 25 の実行可能 JAR・WAR を 17 指定と無効化の両方で照合した。

**✅ マウントしたディレクトリの検索**　[URLClassLoader の比較](../tests/compare-mounted-manifest.sh)で OpenJDK 8・11・17・21・25 と照合した。直接指定とマニフェストの相対 URL の両方で、クラス初期化、コードソース、特殊文字を含むリソース、JAR と混在する検索順が一致した。親ディレクトリを参照する名前の拒否と、ローダーを閉じた後のストリームの読み取りも比較した。

**✅ 実行時に追加した JAR の Class-Path**　[マウントした JAR の比較](../tests/compare-mounted-manifest.sh)で OpenJDK 8・11・17・21・25 と照合した。マニフェストの継続行、相対 URL、空白のエスケープ、重複と循環、欠落した JAR、不正な URL を含む JAR の除外、推移的依存先からのクラス初期化、リソースの検索順と `getURLs()` の出力が一致した。

**✅ 実行時に追加したマルチリリース JAR**　[URLClassLoader の比較](../tests/compare-loader-jar-view.sh)で、Wasm 生成後に作った2つの JAR をマウントし、OpenJDK 8・11・17・21・25 の既定値、上限 16、無効化、強制有効化の全20通りで出力が一致した。クラス初期化、バージョン別にのみ存在するリソース、特殊文字を含む実エントリ名、列挙順、通常の `jar:` URL のキャッシュとの分離を確認した。

**✅ 起動後の JAR 設定変更**　[URLClassLoader の比較](../tests/compare-loader-jar-view.sh) の `changed`・`changed-force`・`changed-disabled` で OpenJDK 11・17・21・25 の計12ケースを確認した。`main` がシステムプロパティを書き換えても、新たに開く JAR のクラスとリソースには起動時のバージョン上限と有効化設定を適用する。[通常 JAR](../tests/compare-jar-view.sh) では全角の `１６` を指定し、依存 JAR の選択、直接実行、元 JAR を退避した後の Wasm 実行を OpenJDK 25 と照合した。

**✅ Spring Boot のバージョン別リソースを比較済み** [実行可能 JAR と WAR の比較](../tests/compare-boot-versions.sh) で、Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 の計6ケースを照合した。`BOOT-INF/classes/` と `WEB-INF/classes/` の仮想 JAR にも `META-INF/versions/` 配下の物理エントリを元の ZIP 順で含める。クラスディレクトリと依存 JAR の順を変え、選択クラス、同名リソースの列挙順、`JarEntry.getRealName()`、URL と JarFile からの読み出しを確認した。元の配備物を移動した後も Wasm 単体で動作し、Java 17・21 でも Java 25 用のファイルを物理名で取得できた。クラスファイルは仮想化するため、バイト列の比較は先頭バイトに限った。

**✅ 入れ子 JAR のディレクトリ選択を比較済み**　[Spring Boot Loader 4.2.0 の比較](../tests/compare-boot-versions.sh)で、OpenJDK 17・21・25 の JAR・WAR 計 6 ケースを照合した。Java 25 でもファイルを含むリリースからディレクトリを選び、ディレクトリしかないリリースを除外する。元の配備物を移動後、リソース列挙、スラッシュの有無による直接検索、論理エントリの列挙を確認した。通常 JAR は `tests/compare-runtime.sh --directory-resources` で OpenJDK 8・11・17・21・25 のマルチリリース有無を計 10 ケース比較した。

**✅ Spring Boot の JarFile とバージョン選択を比較済み** 同じ[比較テスト](../tests/compare-boot-versions.sh)を拡張し、Spring Boot Loader 4.2.0 と OpenJDK 21・25 の JAR・WAR 計 4 ケースで照合した。依存 JAR は `Multi-Release` が true、false、未指定の 3 種類を含む。Boot は属性があれば false でもバージョン別エントリを選択する。通常の JAR の選択条件は true のまま維持した。入れ子の `JarFile.getVersion()` は 8 を返し、`isMultiRelease()` は外側の設定を反映する。各マニフェスト、`getJarEntry`、`versionedStream`、URL と JarFile から取得したテキスト全文も比較した。通常の JAR は Java 25 で `--jar-runtime-fragment` を再確認した。

**✅ 比較済み** [Spring Boot の実行可能 JAR・WAR](../tests/compare-boot.sh) では、外側のマニフェストの `Class-Path` が参照するローカル JAR とディレクトリを親ローダーの探索対象に含める。外側の本体、マニフェスト依存先、アプリ側の順でクラスとリソースを探索する。OpenJDK 21・25 の実ランチャーと、同名クラスの選択、リソースの列挙順、重複・循環参照、外部 JAR からのディレクトリ参照を比較した。元の実行ファイルと外部依存先を移動してから生成済み Wasm を実行し、直接実行とも出力が一致した。

**✅ JAR のキャッシュを使った繰り返し実行を確認済み。** [リンク処理](../src/wasm/bytecode/link.rs)で、共有された JarFile、エントリ、ストリーム、マニフェストなどのクラスと Wasm 型が一致すればリンク済みのメソッドを使う。`bash tests/compare-runtime.sh --jar-runtime-fragment --measure` で OpenJDK 21・25 と出力を比較し、Linux 上でそれぞれ約 2.26 MB の AOT ファイル 1 個を生成、別プロセスで同じファイルを更新せずに再利用することを確認した。署名付き・署名なしの `--jar-class-resources` と `--jar-relative-resources` も両バージョンで比較した。

**✅ OpenJDK 21・25 と比較済み** `JarURLConnection` のキャッシュを Wasmtime ストアごとに管理し、埋め込み JAR とマウント先の JAR で共有処理を使う。配備物の URL と Spring Boot の nested: 別名を[索引](../src/wasm/archive_runtime/resources/jar_urls.rs)に格納し、Wasm 側の検索をホスト呼び出し 1 回にまとめた。Rust 側は既存のブロックキャッシュを使って二分探索する。6,000 件の依存 JAR を想定した索引テストを追加した。接続時に取得した JarEntry は接続ごとに保持し、サイズ変更が同じ接続の getContentLengthLong に反映されるようにした。ルートのサイズは接続時に保持し、JAR を閉じた後も参照できる。ストリームを閉じるたびに useCaches の現在値を確認する。`--jar-runtime-fragment` で異なるエントリ間の同一性、存在しない項目へのアクセス、キャッシュを無効にしたストリームの終了、明示的な close 後の再取得を比較する。

**✅ OpenJDK 21・25 と比較済み** `JarURLConnection` は Java 9 以降で `#runtime` をアーカイブ URL に引き継ぎ、マルチリリース JAR の実行バージョンを選択する。埋め込み JAR のキャッシュを基本版と実行版で分けた。[比較用 JAR](../tests/fixtures/JarRuntimeFragmentProbe.java) と `tests/compare-runtime.sh --jar-runtime-fragment` でアーカイブの同一性、選択した内容、キャッシュの再利用、マウントしたファイルの読み出しを確認する。

**✅ 追加ケースを OpenJDK 21・25 と比較済み** `JarURLConnection` のエントリ名をパーセント符号化の連続区間ごとに UTF-8 として検証する。不正なバイト列が U+FFFD を含む実在のエントリを指すことを防ぎ、途中で切れたエスケープは Java 8、11・17、21・25 で例外型とメッセージを切り替える。`--jar-relative-resources` に二重エスケープ、非 ASCII、壊れたエスケープを追加した。

**✅ [JAR のエントリ名](../tests/compare-jar-entry-names.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 記号・日本語・補助文字の URL 表現、文字列から再構築した URL、`Class`・`ClassLoader` のストリーム取得を元の JAR 移動後に検証した。補助文字を含む URL の復号時に発生する例外も一致。

**✅ 実装・比較済み** [JAR リソースの相対 URL](../tests/fixtures/JarRelativeResourceProbe.java) は、同名のエントリを含む 2 個の JAR で列挙順と読み出し元を保持する。親ディレクトリ、JAR ルート、空のパス、フラグメント、パーセント符号化、`sameFile`・`equals` とハッシュ値の整合性、キャッシュ利用時の `FileNotFoundException` を検証した。`bash tests/compare-runtime.sh --jar-relative-resources` でコンパイル後に元の JAR を移動し、OpenJDK 8・11・17・21・25 と Wasmtime の出力が一致した。[Spring Boot の比較](../tests/fixtures/boot/BootProbe.java) でも Java 25 の JarLauncher・WarLauncher で相対 URL の読み出しと `sameFile` を確認した。

**✅ 動的クラスからのシステム・プラットフォームローダー検索を比較済み** [LookupLoaderProbe](../tests/fixtures/LookupLoaderProbe.java) で通常クラスと隠しクラスの初期化中に `ClassLoader.getSystemResource`・`getSystemResources`・`getSystemResourceAsStream` を呼び出した。通常 JAR は OpenJDK 17・25 と一致した。`bash tests/compare-boot-loader.sh <loader.jar> --lookup` では Spring Boot Loader 4.2.0 の fat JAR・WAR で、システムローダーが外側のルートにあるファイルのみを返し、アプリ側の同名ファイルを列挙しないことを OpenJDK 25 と比較した。プラットフォームローダーがアプリのファイルを除外し、`java/lang/Object.class` を返すことも確認した。

**✅ Lookup で定義したクラスのリソース検索を比較済み** [LookupLoaderProbe](../tests/fixtures/LookupLoaderProbe.java) では同じバイト列を `MethodHandles.Lookup.defineClass` と `defineHiddenClass` に渡す。アプリの既存ローダーを引き継ぎ、静的初期化中にローダーからの検索とクラス相対の検索で同じパッケージ内のファイルを読み取れることを確認した。`bash tests/compare-boot-loader.sh <loader.jar> --lookup` で通常 JAR・Spring Boot Loader 4.2.0 の fat JAR・WAR の出力が OpenJDK 25 と一致した。リソース検索の関数表は Wasm インスタンスごとに一度だけ解決し、ローダー間で共有する。

**✅ 動的に定義したクラスからリソース URL を開く処理を比較済み** [SelfLoaderProbe](../tests/fixtures/SelfLoaderProbe.java) で、列挙した URL のプロトコル・パス・外部形式・`openStream()` と、直接取得した URL の `openConnection()`・接続先の同一性・32/64 ビットのファイル長・ストリーム読み取りを確認した。ローダー、列挙、URL、接続を区別して元の配備物に処理を戻す。通常 JAR は OpenJDK 8・25、Spring Boot Loader 4.2.0 の fat JAR・WAR は OpenJDK 25 と一致した。既存の Wasm は再コンパイルが必要。

**✅ 動的に定義したクラスの静的初期化中のリソース検索を比較済み** [SelfLoaderProbe](../tests/fixtures/SelfLoaderProbe.java) で、定義元のローダーからのストリーム取得、URL 列挙と終端、別クラスのロード、クラス相対の URL 検索を確認した。ローダーと列挙オブジェクトの弱参照に元の Wasm の呼び出し先を関連付ける。`bash tests/compare-runtime.sh --url-loader-initializer` と `bash tests/compare-boot-loader.sh <loader.jar> --initializer` が OpenJDK 25 と一致した。Spring Boot Loader 4.2.0 の fat JAR・WAR では、外側のクラスディレクトリに同名ファイルを置き、元の配備物を移動した後も入れ子のライブラリのデータだけが返ることを確認した。新しい呼び出し先を含めるには既存の Wasm の再コンパイルが必要。

**✅ URLClassLoader 継承時の検索と Spring Boot 内のクラス定義を比較済み** [独自ローダー](../tests/fixtures/UrlLoaderOverrideProbe.java) が `Class.getClassLoader()` の後も同じ配備物からリソースを検索・列挙し、別のクラスを定義できることを確認した。`Closeable` 経由で呼ばれたオーバーライドからも `super.findResource()` を利用できる。`bash tests/compare-runtime.sh --url-loader-close` の 2 件は OpenJDK 8・11・17・21・25 で一致した。

**✅ Spring Boot の入れ子の JAR の URL 再構築を比較済み** [子ローダーのテスト](../tests/compare-boot-child-loader.sh) で、`getJarFileURL()` の文字列表現から再構築した URL の等価性、hashCode()、読み取ったバイト列を Spring Boot Loader 4.2.0、OpenJDK 17・21・25 の JAR・WAR で照合した。相対参照、空白と `%20`、クエリ、フラグメント、存在しない JAR の例外も確認した。[通常 JAR](../tests/compare-loader-root.sh) は OpenJDK 8・11・17・21・25 と同様に `nested:` を未知のプロトコルとして拒否する。

**✅ Spring Boot の子ローダーと依存 JAR の読み取りを比較済み** [比較テスト](../tests/compare-boot-child-loader.sh) で Spring Boot Loader 4.2.0 の JarLauncher と WarLauncher を OpenJDK 17・21・25 で照合した。元の JAR・WAR を移動してから、検索時のフラグメントの重複排除、クラスの初期化と取得元、nested: URL からの ZIP 読み取りを確認した。ZIP 内の .class はクラスリソースと同じ仮想宣言を返す。

**✅ Spring Boot のローダー初期化を修正し、入れ子の JAR で比較済み** Boot 用のローダーを生成する際、検索パス以外の URLClassLoader フィールドは型定義に合わせて初期化する。[Boot の比較スクリプト](../tests/compare-boot-loader.sh) に Spring Boot Loader 4.2.0 を指定し、`BOOT-INF/lib` と `WEB-INF/lib` のライブラリ内で上記の独自ローダーを起動した。コンパイル後に元の fat JAR・WAR を移動してから Wasm を実行し、OpenJDK 17・21・25 と出力が一致した。

**✅ クラス定義後の URLClassLoader の再利用とクローズを比較済み** `bash tests/compare-runtime.sh --url-loader-close` で OpenJDK 8・11・17・21・25 と出力が一致した。[比較プログラム](../tests/fixtures/UrlLoaderCloseProbe.java) は `Class.getClassLoader()` の後も元の JAR からリソースと別のクラスを検索できること、クローズ時にストリームも閉じること、定義済みクラスの同一性、再クローズを確認する。別の Wasm で `close()` を実行する場合にも、ハンドルを管理する WeakHashMap と内部の ReferenceQueue のメソッドをリンクする。修正前のコンパイラで生成した Wasm でも、3 個のローダーを順次使ったリソース取得・反射呼び出し・クローズの出力が修正後のランタイムで OpenJDK 25 と一致した。

**✅ URLClassLoader の URLStreamHandlerFactory を比較済み** `bash tests/compare-runtime.sh --url-loader-handler` で OpenJDK 8・11・17・21・25 と比較した。名前付きコンストラクターは 11 以降で確認した。ローダーごとのハンドラー生成、null、リソースの列挙と読み取り、解析失敗時の検索を対象にした。Java 25 の `--url-loader-class-handler` では、内部クラス名の `$` がそのまま渡り、クラス定義時にはハンドラーの `openConnection` を経由せず元の JAR から読み取ることも確認した。

**✅ 比較済み** [URLClassLoader.newInstance の両オーバーロード](../tests/fixtures/UrlLoaderFactoryProbe.java) で、親ローダーの選択、実際に返る型、URL 配列のコピー、null の扱い、JAR ルートと内部ディレクトリからのリソース検索、クローズ後の検索を確認した。`bash tests/compare-runtime.sh --url-loader-factory` で OpenJDK 8・11・17・21・25 と出力が一致した。

**✅ 比較済み** [JAR 内の URL エンコードされたディレクトリ](../tests/fixtures/UrlLoaderPathProbe.java) は `JarURLConnection` と同じ Rust 処理で一度だけデコードし、検索するファイル名はそのまま使う。空白、日本語、プラス記号、パーセント記号、無効なエスケープを含む URL の後の検索と列挙順を `--url-loader-factory` で OpenJDK 8・11・17・21・25 と比較した。Java 8 の拡張 JAR を誤って参照しないよう、比較用クラス自身の URL を検索の起点にした。

**✅ Java 8・25 で比較済み** [独立ローダーでのクラス定義](../tests/fixtures/Isolated.java) では、同じ JAR を対象にアプリケーションローダーとの型の違い、同じローダーでの再検索、初回インスタンス生成時のクラス初期化、`Runnable.run()` の呼び出しを確認した。再現用の `bash tests/compare-runtime.sh --isolated-class` は動的なクラス定義を含むため通常のリソース比較と分けた。

**✅ 比較済み** [Spring Boot のアプリケーションローダー](../tests/compare-boot.sh) は `URLClassLoader` を継承する。OpenJDK 17・21・25 と Spring Boot Loader 4.2.0 で、実行可能 JAR・WAR の `getURLs()` の順序、`jar:nested:` のプロトコル、クラスパスの各ルートからの相対エントリー名、同名リソースを `JarFile` と `URL.openStream()` で読んだ先頭バイトを比較した。元のファイルの絶対パスは仮想パス `/deployment` に置き換える。比較は直接実行と元ファイルを退避した Wasm 単体実行の両方で行った。

**✅ 比較済み** [Spring Boot の親ローダー](../tests/compare-boot.sh) は実行可能 JAR・WAR の直接実行と変換済み Wasm の実行を OpenJDK 17・21・25 と比較した。各バージョンで生成された AOT は JAR・WAR それぞれ 1 件だった。外側の同名クラスを優先し、21 以降では外側のマルチリリース版を選択する。配列の定義ローダーと無名モジュール、子側にしかないクラスへの親側からのアクセス（`ClassNotFoundException` と `NoClassDefFoundError`）、ローダーをまたぐパッケージ限定メソッドの `IllegalAccessError` を確認した。起動は `Start-Class` を直接使用する。

**✅ 通常の JAR の起動失敗を実装・比較済み** [起動処理](../src/wasm/bytecode/command.rs) は、起動クラスやその親クラス・インターフェースの欠落、起動メソッドの不一致、引数なしのコンストラクターが使えない場合を Wasm 実行時に報告する。英語の診断文を標準エラーに出力し、終了コード 1 を返す。Java 21 プレビューでは抽象クラスの初期化後に `InstantiationException` を報告し、Java 25 では初期化前に起動を拒否する。[依存クラスの比較](../tests/fixtures/LaunchLinkageProbe.java) では未使用のフィールドやメソッドの型が欠けていても起動できることを確認した。`bash tests/compare-runtime.sh --launch-selection` で元の JAR を移動後に標準出力、標準エラー、終了コードを OpenJDK 8・11・17・21・25 と比較し、計70件が一致した。

**✅ インターフェース実装のアクセス変更を比較済み** [比較テスト](../tests/compare-default-dispatch.sh) で依存 JAR の公開メソッドを protected、パッケージ限定、private、static に変更した。Java 8 での private メソッド選択、後続リリースでのデフォルト実装への移行、サブクラスでの再実装を確認した。呼び出し元クラスごとに解決前後の `IllegalAccessError` の詳細を照合し、OpenJDK 8・11・17・21・25 と一致した。Java 25 では [通常の呼び出し](../tests/compare-dispatch.sh) も JAR・WAR・Spring Boot fat JAR で再確認した。

**✅ Method.invoke 経由の依存 JAR 更新を比較済み** `bash tests/compare-default-dispatch.sh --reflect` で [13 通りの呼び出し](../tests/fixtures/ReflectDefaultDispatchProbe.java) を OpenJDK 21・25 と照合した。競合、再抽象化、実装の欠落、可視性変更を含め、戻り値、原因例外と `InvocationTargetException` の全フレームが一致した。通常の呼び出しも両バージョンで、初期化時の例外は Java 25 で再確認した。

**✅ デフォルトメソッドの例外フレームを比較済み** [依存 JAR の差し替え](../tests/compare-default-dispatch.sh) で競合、再抽象化、未実装、アクセス違反を発生させ、先頭フレームを OpenJDK 21・25 と照合した。Java 25 の [起動比較](../tests/compare-inherited-main.sh) ではハンドラーを登録しない場合の標準エラーも含めて 12 件が一致した。

**✅ デフォルトメソッドの競合と抽象メソッドの呼び出しを比較済み** [比較テスト](../tests/compare-default-dispatch.sh) で依存 JAR の更新による競合、抽象メソッドへの変更、実装クラスでの上書き、ダイヤモンド継承を確認した。クラス経由とインターフェース経由での例外の種類、競合する宣言の表示順とメッセージが OpenJDK 8・11・17・21・25 と一致した。

**✅ 依存 JAR の差し替え後のメンバー解決を比較済み** [比較テスト](../tests/compare-member-resolution.sh) でフィールド・メソッド・コンストラクターの削除、static とインスタンスの変更、継承メンバー、クラスとインターフェースの変更を確認した。null レシーバーの検査に先立つ解決エラーや Java 8 で成功する静的呼び出しを含め、OpenJDK 8・11・17・21・25 と一致した。Wasm への変換後にマニフェストの `Class-Path` に指定した依存 JAR を移動して実行した。

**✅ メンバーのアクセス制限と final フィールドの更新を比較済み** [比較テスト](../tests/compare-member-access.sh) でコンパイル後に公開範囲が狭まったフィールド、メソッド、コンストラクターへのアクセス、子クラスからの protected 呼び出しを確認した。宣言クラス自身による初期化メソッド外の final フィールド更新はクラスファイルのバージョンに従う。Java 8・11・17・21・25 の通常 JAR と 11・17・21・25 の名前付きモジュールで、例外の詳細と更新後の値が OpenJDK と一致した。

**✅ 親クラス・親インターフェースへのアクセス違反を比較済み** [比較テスト](../tests/compare-supertype-access.sh) でコンパイル後に依存型が非公開になった場合の `IllegalAccessError`、クラス検索・生成、クラスリテラル・静的フィールド参照、起動時の診断を検証した。Java 11 以降では名前付きモジュールの非公開パッケージと `--add-exports` による公開も確認した。標準出力・標準エラー・終了コードが OpenJDK 8 の 2 ケースと 11・17・21・25 の各 6 ケースで一致した。

**✅ 依存クラス差し替え後の継承エラーを比較済み** [比較テスト](../tests/compare-hierarchy-change.sh) で親クラスと継承メソッドの `final` 化、クラスとインターフェースの変更、循環継承、Java 17 以降の `sealed` 許可リスト違反を検証した。アプリ内で捕捉した例外、`final` 化と循環継承での起動失敗について、通常 JAR の標準出力・標準エラー・終了コードが OpenJDK 8・11・17・21・25 の全 20 ケースで一致した。

**✅ final メソッドの上書きをクラス定義時に検出・比較済み** 祖父クラスの protected メソッド、同一パッケージ内のメソッド、`Object.notify()` の上書きを検出する。private・static・別パッケージから見えないメソッドやオーバーロードも検証した。動的ロードでは組み込みクラスのメソッド情報を共有のクラス ID で検索する。`bash tests/compare-runtime.sh --final-override` で別ローダーや定義失敗後の再試行も含めて OpenJDK 8・11・17・21・25 と一致した。

**✅ クラス定義の入力検査を実装・比較済み** [比較テスト](../tests/compare-define-input.sh) で OpenJDK 8・11・17・21・25 と照合した。`ClassLoader.defineClass` は名前の形式と禁止パッケージを検査してからバイト配列の null と範囲を検査する。各バージョンで配列入力 30 件の例外型とメッセージ、通常・読み取り専用のヒープおよびダイレクトバッファのスライス 4 種で失敗時と成功時の位置、仮想クラスから定義したメソッドの戻り値を確認した。既存の Wasm には再コンパイルが必要。

**✅ JAR 内のクラス名不一致を実装・比較済み** [比較テスト](../tests/compare-wrong-name.sh) で、パスと `this_class` が異なるクラスを起動クラスまたはその親に指定した場合と、実行中に参照した場合を検証した。クラスリテラル、静的フィールド、子クラスの生成、`Class.forName`、`loadClass`、`defineClass` での `NoClassDefFoundError` のメッセージと原因、標準出力・標準エラー・終了コードが OpenJDK 8・11・17・21・25 の全 15 ケースで一致した。

**✅ 旧形式のクラス初期化を比較済み** [比較テスト](../tests/compare-legacy-initializers.sh) で Java 8・11・17・21・25 の計 12 組を照合した。クラスファイルのメジャーバージョン 50 では static 指定のない `<clinit>()V` も初期化時に実行する。引数付きの同名メソッドは実行しない。Java 8 でメジャーバージョン 52 の場合も、初期化対象にならない宣言を読み込めることを静的フィールドの値で確認した。

**✅ フィールド初期値とメソッド属性を比較済み** [比較テスト](../tests/compare-class-format.sh) で ConstantValue の型・長さ・参照、非 final の静的フィールドへの byte と String の初期値、インスタンスの定数を無視する動作、Exceptions の参照と長さ、MethodParameters の長さと重複、Signature の重複に対する Java 8 と 11 以降の違いを照合した。ジェネリック型の構文と引数名の検査はリフレクションで必要になるまで保留する。

**✅ クラスの継承と入れ子の属性を比較済み** [比較テスト](../tests/compare-class-format.sh) に配列の継承、重複インターフェース、SourceFile・InnerClasses・EnclosingMethod の重複や不正な長さと参照、NestHost と NestMembers の競合、レコード構成要素の名前と型、PermittedSubclasses と final の矛盾を追加した。対象バージョンで有効な属性を使い、名前を渡さない defineClass も比較した。正常な [ジェネリック型とレコード](../tests/fixtures/GenericRecordClassTextProbe.java) は Java 17・21・25、[パターンマッチ](../tests/fixtures/PatternSwitchProbe.java) は Java 21・25 で一致した。

**✅ 例外処理表とデバッグ情報を検証済み** [比較テスト](../tests/compare-class-format.sh) に Code の長さ、例外処理の範囲・ハンドラー位置・catch 型、行番号表、ローカル変数表とジェネリック型情報の 26 ケースを追加した。Java 25 では Spring Boot Loader 4.2.0 の JAR パスも渡し、BOOT-INF/lib と WEB-INF/lib に依存 JAR を配置。元の配備物を移動して Wasm を実行し、JAR・WAR ともに全 196 ケースで OpenJDK の結果と一致した。[独自クラスローダーの比較](../tests/fixtures/handler-verification/build.sh) でも、catch 型の欠落、Throwable を継承しない型、ローダーによる拒否、正常な型の初期化タイミングを Java 25 で照合した。

**✅ HTTP クラスの公開範囲を版別に比較済み** [版別テスト](../tests/compare-release-types.sh) の `--http` で OpenJDK 8・11・17・21・25 の Class.forName と比較した。Java 8 では既存の Authenticator と HttpCookie を維持し、Java 11 から利用できる HttpClient と WebSocket およびクライアントの内部実装を除外する。

**✅ 注釈の重複と Code 属性長を比較済み** [クラス形式の比較](../tests/compare-class-format.sh) で、可視・不可視の注釈、型注釈、引数注釈、AnnotationDefault の重複、空の MethodParameters と Code の宣言長の過不足を確認。通常の JAR は OpenJDK 8 で 196 件、11 で 213 件、17・21・25 で各 227 件が一致した。Java 8 が受け入れる重複や、版 48 のクラスで無視する属性も含む。Spring Boot Loader 4.2.0 の fat JAR と実行可能 WAR は OpenJDK 25 で各 227 件が一致した。

**✅ BootstrapMethods と StackMapTable の形式エラーを比較済み** [クラス形式の比較](../tests/compare-class-format.sh) で BootstrapMethods の重複・長さ・引数不足、StackMapTable の重複を検証した。クラスファイルの版が 49 の場合は StackMapTable を無視し、50 以上では重複時に ClassFormatError を送出する。通常の JAR は OpenJDK 8 で 176 件、11 で 193 件、17・21・25 で各 203 件が一致。各版で起動クラスが不正な場合の終了コードと標準出力・標準エラー出力も、元の JAR を移動して Wasm 単体で比較した。Spring Boot Loader 4.2.0 の fat JAR と実行可能 WAR は OpenJDK 25 で各 203 件が一致。

**✅ 破損した依存クラスの読み込みを比較済み** [比較テスト](../tests/compare-class-format.sh) で Java 8 の 169 ケース、Java 11 の 186 ケース、Java 17・21・25 の各 196 ケースを照合した。ヘッダーと本体の破損、定数タグのバージョン制約、未使用の定数の参照先と名前・型記述子、配列の次元数、動的定数と呼び出しサイトの型の取り違え、コンストラクターのメソッドハンドル、クラス修飾子、継承先とインターフェースのインデックス、BootstrapMethods の欠落や引数不正、フィールドとメソッドの修飾子・名前・型記述子・重複、Code 属性と引数スロットの検査を含む。未参照時の起動と、参照時・継承時・名前指定ありとなしの defineClass で捕捉した ClassFormatError が OpenJDK と一致した。宣言の構造を復元できない場合の仮想リソースは先頭の最大 8 バイトだけを公開する。

**✅ Java 版による標準型とメソッドの解決を比較済み** [比較テスト](../tests/compare-release-types.sh) で新しい API を参照する Java 8 形式の JAR を OpenJDK 8・11・17・21・25 と照合した。CRC32C、HexFormat、SequencedCollection、ClassFile を対象に、起動前のメソッド探索・インターフェース解決、メソッド・フィールド・コンストラクターのリフレクション、クラスリテラル、生成・静的呼び出しでの `NoClassDefFoundError` とその原因を確認した。`String.isBlank`・`String.stripIndent`・`List.of`・`List.getFirst` は導入前の版で実行時に `NoSuchMethodError` を捕捉でき、例外のメッセージも一致した。各版 6 件。判定はランタイムに宣言がある型とメソッドを対象とする。

**✅ 異なるクラスファイルバージョンの混在を比較済み** [比較テスト](../tests/compare-class-versions.sh) で Java 8・11・17・21・25 の通常 JAR 10 件、Java 11・17・21・25 のプレビュー有効時 8 件、Java 25 と Spring Boot Loader 4.2.0 の実行可能 JAR・WAR 4 件を OpenJDK と照合した。依存クラスを参照しない場合の起動、クラスリテラル・静的フィールド・継承・動的ロード・リフレクションからの反復参照、起動メソッド検索時の失敗、defineClass のバージョン検査を確認した。OpenJDK 8u402 では起動エラーの JVM 内部フレームも照合した。起動クラス自体の非対応バージョンはコンパイル時に診断する。

**✅ 起動時とリフレクションの型定義エラーを比較済み** [比較テスト](../tests/compare-signature-definitions.sh) でコンパイル後に依存クラスを差し替え、親型のインターフェース化、循環継承、クラス名と格納パスの不一致を再現した。Java 8・11・17・21・25 の通常 JAR とメソッド・コンストラクター・フィールドの反復検索で計 30 件、Java 25 と Spring Boot Loader 4.2.0 の実行可能 JAR・WAR で 6 件を比較した。元のアーカイブを移動後に Wasm を実行し、初期化前の失敗、例外の型・メッセージ・原因、終了コードを確認した。Java 8 の通常起動では OpenJDK 8u402 の JVM 内部フレームを含めて標準エラー全体を照合した。

**✅ 通常 JAR の起動時の型解決を比較済み** [起動時の探索](../src/wasm/bytecode/command/lookup.rs) で、対象メソッドの引数・戻り値・宣言例外と、インスタンス起動で参照するコンストラクターの型を確認する。フィールドと型消去後に残らない型引数は対象外。欠落した型を参照するクラスを含む [比較用 JAR](../tests/fixtures/LaunchLinkageProbe.java) を使い、`bash tests/compare-runtime.sh --launch-signatures` で OpenJDK 8・11・17・21・25 の計 55 件を照合した。Java 21 のプレビュー起動も含む。Java 8 では親クラスに公開 main があれば子クラスのインターフェースを探索しない。配列の要素型と間接的に欠落した親クラスについても、JNI エラーの原因の `ClassNotFoundException` まで比較した。追加の比較では親クラスとインターフェースをまたぐ探索、間接的な型定義失敗を含めて OpenJDK 8u402 のスタックフレームと共通フレームの省略数を照合した。行番号は更新版によって異なる。探索規則を共有する `Class.getMethod` は同スクリプトの `--reflect-linkage` で Java 8・25 と照合した。

**✅ 完了** [起動メソッドの選択](../tests/fixtures/LaunchSelectionProbe.java) は OpenJDK 8・11・17・21・25 で比較した。Java 21 の `--enable-preview` では起動クラスに近い宣言を優先し、同一クラスでは静的メソッド、次に `String[]` 引数を優先する。Java 25 では継承したデフォルトメソッドを含めて `String[]` 引数を優先する。[クラス宣言を省略したアプリ](../tests/fixtures/CompactLaunchProbe.java) は JDK 21 のプレビューと JDK 25 の javac でそれぞれ JAR を作成し、直接起動と Wasm への事前変換で初期化順と引数を照合した。再検証には `tests/compare-runtime.sh` の `--launch-selection` と `--compact-launch` を使う。

<a id="scope-templates"></a>

**✅ 通常・大規模テンプレートを比較済み** [Java 21 プレビューの文字列テンプレート](../tests/fixtures/StringTemplateProbe.java) は `--java-version 21 --enable-preview` で `RAW`、`STR`、独自プロセッサー、`Processor.of`、`FMT`、`FormatProcessor.create` に対応した。`bash tests/compare-runtime.sh --string-templates` で同じ JAR の直接実行と変換済み Wasm の出力を OpenJDK 21 と比較する。プリミティブ 8 型、null、変更禁止リスト、結合、等価性、書式指定と例外、`long` 110 個を配列で渡す `newLargeStringTemplate` を含む。[残課題「文字列テンプレート」](#todo-templates)。

**Java 21 の標準書式プロセッサー** [直接リンクの比較](../tests/fixtures/TemplateLinkageProbe.java) では、`javac` の `processStringTemplate` から定数の断片と引数型を取得する。文字列やプリミティブの単純な補間は直接連結し、桁指定やロケールに依存する書式では組み立て済みの書式を `String.format` に渡す。書式エラーは式の評価後に `BootstrapMethodError` として送出し、初回と再実行時の原因の違いを維持する。

[明示的な linkage 呼び出し](../tests/fixtures/FormatHandleProbe.java) は作成時に書式と引数の数を検査し、断片リスト変更後も元の書式とロケールを保持する。`JAVAWC_REFERENCE_JAVA` に JDK 21 の java を指定して `tools/low-load bash tests/compare-template-linkage.sh` を実行し、JAR 直接実行と変換済み Wasm で `invokeExact`、`invokeWithArguments`、`bindTo`、例外、sealed の反射情報を OpenJDK 21 と比較した。

**測定範囲** 書式エラーを拡充する前の同一 JAR を Java 21 プレビュー向けに変換し、Wasm は 176,799 バイトから 154,399 バイトになった。開発用 CLI で変換前後の Wasm を交互に各4回起動し、1回につき100件を5組測定した。最初の組を除いて各起動の中央値を取り、さらに4回の中央値を取った。1件あたりの補間とハッシュ計算は単純な補間で 640.0 µs から 9.8 µs、桁指定と16進表記で 317.3 µs から 159.4 µs になった。起動時間を含まず、各組の合計値は OpenJDK 21 と一致した。

**✅ 完了** [Java 25 の標準入出力](../tests/fixtures/StandardIoProbe.java) は初回の `IO.readln` で `InputStreamReader` と `BufferedReader` を作成し、同じリーダーを再利用する。アプリが差し替えた入出力ストリームのメソッド呼び出し、読み取り例外後の再開、バッファー境界の改行、UTF-8 と Latin-1 を OpenJDK と比較した。[Charset.forName の既定値付き検索](../tests/fixtures/CharsetFallbackProbe.java) は Java 21・25 で不正な名前、未知の名前、null の扱いを照合した。`bash tests/compare-runtime.sh --standard-io` で再検証できる。

<a id="scope-charset"></a>

**共通の変換処理**　[Cargo のパッチ](../Cargo.toml)で `encoding_rs` 0.8.44 を[リポジトリ内の実装](../third_party/encoding_rs/JAVAWC.md)に統一した。javawc、fastxml、wasmtime、yaml-rust2 が同じパッケージを使う。バージョン指定のない Rust のラベル検索は Java 25 を優先する。Java の Charset API は対象リリースごとに登録を分ける。共通表の初期化では元の索引を直接読み、Java の検索へ再入しない。単バイト・2バイト系の TSV はビルド入力とし、実行バイナリには数値に変換した範囲・補正と名前を格納する。[Rust 側の試験](../tests/encoding_rs_java.rs)は Java の別名、分割変換、出力不足時の再試行と fastxml に直接渡した XML 宣言の解釈を検査する。

**IBM 系の追加**　[ホスト用8種](../tests/fixtures/HostCharsetProbe.java) は既存の変換表を参照し、連続区間と差分を格納する。変換データと索引は計48,709バイト。混合 EBCDIC は入出力ごとにシフト状態を保持する。x-IBM33722 と Java 11 以降の x-IBM29626C は EUC-JP を基準に復元し、0x8F から始まる3バイト列のエラー長と種別を個別に扱う。

**Big5-HKSCS 系**　Big5-HKSCS と x-MS950-HKSCS の補助文字1,713件、x-Big5-HKSCS-2001 の1,651件は既存の Big5 表を参照する。逆引きは補助文字の初回符号化時に構築して共有する。x-MS950-HKSCS-XP は補助文字を持たない。Java 8 固有の U+FFFD 等の逆変換は個別に扱う。

**JIS X 0213**　[x-SJIS_0213 と x-MS932_0213](../tests/fixtures/Jis0213Probe.java) は結合文字25組と補助文字303件の符号化を共有する。MS932 の復号では Windows-31J の2バイト対応を優先するため、直接復号できる補助文字は36件。結合候補を次の入力または最終出力まで保持する。元表を初期化時だけ参照するように変更し、単独プロセスで名前検索後から「か゚日」の初回変換結果を破棄するまでの Rust アロケータの割当残高の増分を測定した。開発ビルドの x-MS932_0213 符号化は350,080 → 72,768バイト、復号は94,400 → 32,320バイト。初期化中の最大値と JVM 全体のメモリ量は含まない。

**ISCII91**　[x-ISCII91](../tests/fixtures/IsciiProbe.java) は上位128バイトの復号とデーヴァナーガリー文字128個の符号化に計512バイトの表を用いる。直前の文字に応じて Nukta、Halant、ATR、EXT の処理を切り替える。OpenJDK に合わせ、復号時の文脈は reset() で保持し、flush() 成功時に消去する。

**比較範囲**　OpenJDK 8・11・17・21・25 で [文字コード11件](../tests/compare-runtime.sh)（`--charset-tables`）、[XML の文字宣言](../tests/fixtures/XmlCharsetMappingProbe.java)、[XML 検証](../tests/fixtures/XmlValidationProbe.java)を比較した。登録数は名前の対応範囲を示す。[全登録名の比較](../tests/fixtures/CharsetInventoryProbe.java)で Linux 版 OpenJDK の正式名、全別名、符号化の可否、別名による取得時の同一性を照合した。差は Java 8 の x-COMPOUND_TEXT の未登録だけだった。

**[ISO-2022-JP 系5種と ISO-2022-KR](../tests/fixtures/Iso2022Probe.java)**　[抽出ツール](../tools/JapaneseCharsets.java)で各面の94×94位置と BMP 全体の逆変換を比較した。ISO-2022-JP と ISO-2022-JP-2 は5世代で同一の JIS X 0208 面を使い、後者はさらに JIS X 0212 の6,067文字に対応する。x-windows-50220 と x-windows-50221 は両面の復号が等しく、符号化の違いは半角カナ63件。x-windows-iso2022jp は Java 8 と11以降で復号10件・符号化7件が異なる。既存の JIS 面を参照し、差分と半角カナのデータに計6,606バイトを使う。韓国語は EUC-KR の表を共有する。分割入力、出力不足後の再開、置換、改行とストリーム終了時の状態を `--iso2022` で比較する。

**✅ 台湾向け2種の変換を実装・比較済み。** [抽出ツール](../tools/TaiwanCharsets.java)で x-EUC-TW と x-IBM964 の単バイト、各面の94×94位置、U+0000～U+10FFFF の逆変換を調べ、OpenJDK 8・11・17・21・25 の抽出結果が一致した。[共通表](../third_party/encoding_rs/src/java/taiwan.rs)は 125,522 バイト。第1面は先頭9行以外、第2面は全体を共有し、IBM の第12面は連続値として計算する。逆変換表は必要になった時点で構築する。[比較テスト](../tests/fixtures/TaiwanCharsetProbe.java)で文字列、ストリーム、NIO の分割入力、出力不足、エラー長、Java 11 以降の別名 ibm-euctw を5世代で確認した。

**✅ 取得済み Charset の変換 ID を直接利用。** `Charset.availableCharsets()` から取得した ISO-2022-JP などの ID を単バイト表の添字として解釈すると、`String.getBytes(Charset)` が失敗していた。[既知の ID による変換](../src/runtime_cli/archive/structured/output.rs)は ID の有効性を検査し、[共通の変換処理](../src/runtime_cli/archive/decoder.rs)に渡す。[比較テスト](../tests/fixtures/CharsetRegistryProbe.java)で ISO-2022、IBM ホスト系、ISCII、CESU-8、BOM 付き UTF、台湾向けの計11種について、符号化したバイト列と範囲指定の復号結果のハッシュを OpenJDK 8・11・17・21・25 と照合した。

**✅ ISO-2022-CN 系3種を実装・比較済み。** [共通の復号処理](../third_party/encoding_rs/src/java/iso2022_cn.rs)は既存の GB2312 と EUC-TW の第1～3面を参照する。ISO-2022-CN は復号専用とし、Java の `canEncode()` は false、エンコーダー作成、文字列の符号化、出力ライターの作成は `UnsupportedOperationException` とする。x-ISO-2022-CN-GB と x-ISO-2022-CN-CNS は符号化にも対応する。[比較テスト](../tests/fixtures/Iso2022CnProbe.java)で、別名参照後の動作、エスケープ列とシフト状態、分割入力、エラー長、出力不足時の再試行とストリームを OpenJDK 8・11・17・21・25 と照合した。

**✅ x-JISAutoDetect の復号を実装・比較済み。** [日本語の判定](../third_party/encoding_rs/src/java/jis_auto.rs)では先頭の ASCII を直接出力し、最初の ESC または非 ASCII バイトから入力窓の末尾までを検査する。ISO-2022-JP でエラーが出た場合は EUC-JP と Shift_JIS の消費長と仮名の出現数から選ぶ。判定用の文字列は作らず、既存の表を参照する。[比較テスト](../tests/fixtures/JisAutoDetectProbe.java)で判定前の例外、判定結果の保持と reset、入力の分割、出力不足、文字列とストリーム、符号化の拒否を Linux 上の OpenJDK 8・11・17・21・25 と照合した。出力が満杯のとき Java 8 だけ判定を保留する。Windows では実行時に windows-31j を選ぶ処理を入れたが、Windows 実機での比較は未実施。

**残りの文字セット**　Linux 版 OpenJDK の `availableCharsets()` は Java 8 が171種、11・17・21・25 が173種。未登録は Java 8 の1種のみ。対象は[文字コード変換](#scope-charset)にまとめた。名前だけの登録は行わない。

**✅ 文字セットの包含関係とコンストラクター**　[比較テスト](../tests/fixtures/CharsetContainmentProbe.java) で Java 8 の 170 種類（X11 用の x-COMPOUND_TEXT を除く）と Java 11・17・21・25 の各 173 種類について、登録済み文字セット同士の全組み合わせ、独自 Charset、null、表示名、登録状態を OpenJDK と照合した。CharsetDecoder と CharsetEncoder の protected コンストラクター、CoderMalfunctionError の例外を受け取るコンストラクターをリフレクションで確認した。Java 25 の仮想クラスは 12 型・92 メソッドとコンストラクター・14 フィールドが一致した。再検証は `bash tests/compare-runtime.sh --charset-containment`。

**✅ 比較済み** [文字セット一覧と別名検索](../tests/fixtures/CharsetRegistryProbe.java) で基本の40種（Java 11 以降は41種）を照合する。登録総数は Java 8 が170種、Java 11・17・21・25 が173種。登録された名前と別名から取得したオブジェクトの同一性、ASCII 文字列の変換、Java 8 固有の比較順を OpenJDK と照合した。[変更禁止のソート済みマップ](../tests/fixtures/UnmodifiableSortedMapProbe.java) は元のマップの変更を反映し、範囲ビューやエントリーを経由する書き込みを拒否する。`bash tests/compare-runtime.sh --charset-registry` で検証する。[残課題「文字コード変換」](#todo-charset)。

**単バイト文字コードの基準** [OpenJDK からの抽出](../tools/SingleByteCharsets.java) は各 JDK の復号256通りと UTF-16 コード単位65,536通りの符号化を調べる。未定義バイト、複数のバイトが同じ文字に対応する場合の逆変換、符号化だけ可能な別名を保持する。ASCII と Latin-1 の専用処理を除く Java 8 の100種、以降の102種を [一括変換、NIO、ストリームの比較](../tests/fixtures/SingleByteProbe.java) に含める。名前と別名の検索、変換表はランタイム側に集約する。

**格納と実行** [ビルド時の照合](../third_party/encoding_rs/build/single_byte.rs) で `encoding_rs` に対応表がある場合は差分だけを収め、他は UTF-16 の8単位ごとに同じブロックを共有する。MacRoman、MacCyrillic、ウクライナ語およびタイ語の別名も候補表と全件照合する。復号データは40,305バイトから18,125バイト（共通ブロック12,976バイト、索引・差分5,149バイト）へ、名前・別名・逆引き補正などは15,299バイトから15,093バイトへ減った。初回利用時に [Java の表](../third_party/encoding_rs/src/java/single_byte.rs) を復元し、以降は復号表と16文字単位の逆引き表を直接参照する。ASCII 省略経路は双方向で128文字がすべて一致する場合に限る。多バイト文字コードは対応表とエラー時の消費量を独立に照合し、単バイトの結果から性能を推定しない。

**表参照の試測** x86-64 Linux の単体計測で、同一バイナリ内で全件格納と差分復元を切り替えた。Rust の表操作は `rustc -O`、`encoding_rs` は開発ビルド。各方式2回、各回9組の中央値。windows-1252 の初期化（逆引き構築と前回の表の破棄を含む、各組500回）は全件格納0.73～0.75 µs、差分復元3.90～3.93 µs。変換可能バイトを繰り返した4,096要素の参照は両方式とも復号0.24～0.25 ns/要素、符号化0.77～0.78 ns/要素。Wasm の呼び出し、出力の確保、アプリの実行時間は含まない。

**多バイトの事前調査** 2バイトの全65,536通りについて、入力をすべて消費し UTF-16 の1コード単位に復号できる組だけを OpenJDK 8・11・17・21・25 と `encoding_rs` 0.8.44 で比べた。5世代で下表の件数は同じだった。3・4バイト列、補助文字、状態遷移、符号化、エラー消費量はこの比較に含まない。

| 文字コード | 同じ文字 | 異なる文字 | encoding_rs 側のみ1単位 | Java 側のみ1単位 |
|---|---:|---:|---:|---:|
| Shift_JIS | 6,872 | 7 | 2,725 | 0 |
| EUC-JP | 6,935 | 7 | 457 | 0 |
| EUC-KR | 8,226 | 0 | 8,822 | 1 |
| Big5 | 13,445 | 263 | 3,169 | 0 |
| GBK | 23,839 | 101 | 0 | 0 |
| GB18030 | 23,939 | 1 | 0 | 0 |

**2バイト文字コードの対応表** Shift_JIS、windows-31j、EUC-KR、Big5、GBK、GB2312、x-windows-949、x-windows-950 は [OpenJDK の抽出結果](../tools/DoubleByteCharsets.java) と [encoding_rs の表](../tools/double-byte-base.rs) を [同じ順で照合](../tools/double-byte-charsets.py) する。両方向が同じとは限らないので復号の有効範囲、復号と符号化の補正を個別に格納する。8種と後述の EUC-JP 系3種を合わせて [26,069バイト](../third_party/encoding_rs/data/double-byte.tsv)。ビルド時に全件復元して Java 側の両方向のハッシュと照合する。実行時は [ランタイム](../third_party/encoding_rs/src/java/double_byte.rs) が初回復号時に復号表の有効な行を展開する。逆引きは初回符号化時に構築する。既存の復号表を再利用し、未作成なら一時的に展開して逆引きの構築後に解放する。符号化の後で初めて復号する場合は再展開が1回発生する。x-windows-950 は Java 8 の U+2550、U+255E、U+2561、U+256A の逆引きが異なり、復号表は共有する。

**連続変換の試測** x86-64 Linux、Rust と encoding_rs 0.8.44 の両方を `rustc -O` でコンパイルした。双方で同じ2バイト列に戻る文字を符号順に1回ずつ並べ、出力を確保して変換した。復号80回、符号化10回を各9組測定し、各中央値を ns/文字で示す。表の初期化、Wasm 境界、エラー処理を含まない。ベンダー拡張は基準の encoding_rs が往復できる部分に限る。アプリでの計測は[第49節のフォーム送信](#charset-retention)に記載した。

| 文字コード | 文字数 | 復号 encoding_rs | 復号 Java 表 | 符号化 encoding_rs | 符号化 Java 表 |
|---|---:|---:|---:|---:|---:|
| Shift_JIS | 6,872 | 1.58 | 1.06 | 90.15 | 3.10 |
| windows-31j | 7,326 | 1.62 | 1.07 | 93.50 | 2.95 |
| EUC-KR | 8,226 | 1.98 | 1.07 | 60.53 | 2.94 |
| Big5 | 13,438 | 1.43 | 1.06 | 206.63 | 2.98 |
| GBK | 23,838 | 6.71 | 1.06 | 147.77 | 3.00 |
| GB2312 | 7,443 | 1.73 | 1.06 | 94.42 | 2.96 |
| x-windows-949 | 17,048 | 5.63 | 1.06 | 44.17 | 3.03 |
| x-windows-950（8） | 13,487 | 1.44 | 1.06 | 207.66 | 2.93 |
| x-windows-950（11以降） | 13,491 | 1.46 | 1.06 | 201.49 | 3.00 |

**✅ 比較済み** [2バイト変換の比較](../tests/fixtures/DoubleByteProbe.java) は `tools/low-load bash tests/compare-runtime.sh --double-byte` で実行する。8種について全2バイト列をゼロで区切った入力、UTF-16 の全コード単位、NIO の分割入力とエラー時の位置、入出力ストリームを Java 8・11・17・21・25 と照合した。独自リーダーの終端リセットも Java 17.0.21.1 に合わせ、`--input-reader` と `--custom-writer` を含む20件が一致した。[JSP 変換](../tests/check-jsp.sh) で 0x8740 を windows-31j で受け入れ、Shift_JIS で拒否することと、windows-1252 の未定義バイトを拒否することを確認した。

**✅ EUC-JP 系を比較済み** 先頭が 0x8F の3バイト列65,536通りを各 JDK で調べた。EUC-JP は6,067通りが1文字に復号でき、x-euc-jp-linux は全件を変換不能とする。両者は2バイトの復号表が一致するが、デコーダーの平均文字数とエンコーダーの最大バイト数が異なる。x-eucJP-Open は 8F F4 AC を Java 8 で変換不能、Java 11 以降で U+2116 とする。Java 8 の名前指定による文字列生成、バイト出力ストリームの文字列化とリーダー作成を Java 11 と区別する。3バイトの対応を2バイト表の未使用領域に格納し、8F の後に1バイトだけ残った場合は入力確定まで消費しない。

上記と同じ連続変換の条件で、EUC-JP の共通2バイト文字6,935個は復号1.28 → 0.95 ns/文字、符号化96.88 → 3.18 ns/文字、共通3バイト文字6,067個は復号1.36 → 1.21 ns/文字だった。3バイト列の符号化は encoding_rs と対応範囲が違うため比較から除いた。

**変換表の重複調査** 開発用 CLI の ELF シンボルで `encoding_rs::data` の静的データは124,497バイト。128バイト以上の28個の配列を単バイト変換テストのアプリ Wasm 内で照合し、同一のバイト列は見つからなかった。大きな表は Java 用の変換表の復元にも使う。`encoding_rs` 0.8.44 は単バイト27種を1個の静的配列にまとめ、文字コード別の Cargo feature は提供していない。`fastxml` はバイト列の API で XML 宣言を解釈するために同ライブラリを参照している。Java の Shift_JIS と windows-31j を区別し、Reader の文字を再変換しないよう、上記の XML 入力経路では復号を javawc 側で完了する。`encoding_rs` 自体は差分表の復元にも必要で、依存関係は残る。

**独自実装との比較** 11種の Java 25 の復号表だけを独立して収録する試算では、64バイト単位で内容を共有し、各ブロックを16ビットの索引で参照すると226,880バイト。これをさらに zlib レベル9で圧縮した場合は167,368バイト。逆引き補正・名前・別名は別途必要。全件を別に収録する案は採用せず、Java との差分を使う。初期化後のキャッシュとバイナリの格納量は区別して測る。

**展開後の保持量** Java 25 の11種の表を単体で初期化し、Rust アロケーターへの割り当て要求と解放の差を測定した。文字セット一覧の構築後から測り、RSS、静的データ、初期化中のピークを含めない。符号化だけ使う場合は11種合計1,201,664 → 623,616バイト、Shift_JIS のみ69,120 → 48,128バイト。復号のみ、双方向は変更なし。別の試作では256要素単位で同じ行を共有すると双方向の11種合計は917,312バイトになったが、Shift_JIS のみでは74,848バイトに増えたため保留した。`tools/low-load bash tests/compare-runtime.sh --charset-tables` で初回符号化後の復号を含む比較を Java 8・11・17・21・25 で実施した。

**✅ GB18030 を比較済み** 4バイトの構文を満たす1,587,600通りを5世代で調べた。先頭39,420通りは BMP に対応し、189,000から始まる1,048,576通りは補助文字に連続して対応する。残る499,604通りは4バイトの不正入力。各 JDK で BMP の復号範囲、補助文字の対応、未割当範囲および BMP の符号化結果のハッシュが一致した。

2バイトの構文から有効範囲を生成し、`encoding_rs` と異なる A3 A0 だけを U+E5E5 に補正する。4バイトの BMP は221個の連続範囲から復元し、変化点が途中にあるページだけ個別の値を格納する。逆引きは復号表から初回符号化時に生成する。生成データは11種の26,069バイトから12種の28,377バイトに増えた。差分の2,308バイトには名前や検証用ハッシュも含む。実行時に展開するキャッシュの容量は別途必要。

[GB18030 の比較](../tests/fixtures/Gb18030Probe.java) は `tools/low-load bash tests/compare-runtime.sh --gb18030` で実行する。全4バイト候補の一括復号と再符号化、UTF-16 の全コード単位、NIO の入力分割・出力不足・不正な入力長、置換文字列、ストリームを扱う。Java 8 では変換器のクラス名に `ext` が入る。Java 8・11・17・21・25 で `--charset-tables` と `--input-reader` の計25件が一致した。

一覧を構築した後の Rust アロケーターの差分で、GB18030 は復号のみ90,592バイト、符号化のみ128,064バイト、双方向218,656バイト。JIS 2種と EUC-JP の復号表は面ごとに遅延展開する。従来は片面でも76,352バイト、変更後は JIS X 0208 のみ41,536バイト、JIS X 0212 のみ35,904バイト、両面77,440バイト。両面利用では索引などが1,088バイト増える。EUC-JP の復号では先頭が 0x8F の3バイト列で第2面が必要になるまで展開しない。逆引き表は両面で共通の49,728バイト。符号化から始める場合は未展開の面を一時的に復元し、逆引き表の構築後に解放する。

復号で有効な JIS の組が連続する区間をまとめて処理し、EUC-JP の3バイト符号化では書き込み幅を固定した。初期化済みの Rust 単体で従来版と結果を突き合わせ、100回ずつ測定順を交替した20組の中央値を3回求めた。下表はその中央値で、単位は ns/文字。混在入力は ASCII、2バイトの「あ」、3バイト文字を順に繰り返した。初期化や Wasm 境界の時間は含まない。

| 入力 | 復号 変更前 | 復号 変更後 | 符号化 変更前 | 符号化 変更後 |
| --- | ---: | ---: | ---: | ---: |
| JIS X 0208 | 2.657 | 2.222 | 2.475 | 2.405 |
| JIS X 0212 | 2.640 | 2.223 | 2.450 | 2.380 |
| EUC-JP 2バイト | 1.994 | 1.970 | 1.883 | 1.849 |
| EUC-JP 3バイト | 2.942 | 2.852 | 3.189 | 2.078 |
| EUC-JP 混在 | 2.260 | 2.109 | 2.188 | 1.568 |

初期化後の Rust 単体で、両方式の出力が一致する連続入力を比較した。各値は9回の中央値で、単位は ns/UTF-16 コード単位。復号25回、Java 互換の符号化25回、`encoding_rs` の符号化3回の平均を1回の測定とした。混在入力、初回の表の構築、Wasm との転送時間は含まない。

| GB18030 の入力 | 復号 encoding_rs | 復号 Java 互換 | 符号化 encoding_rs | 符号化 Java 互換 |
| --- | ---: | ---: | ---: | ---: |
| ASCII 16,384文字 | 0.114 | 0.068 | 0.175 | 0.103 |
| 2バイト 23,939文字 | 5.572 | 2.024 | 167.120 | 3.988 |
| BMP の4バイト 39,402文字 | 5.706 | 2.245 | 28.754 | 5.836 |
| 補助文字 40,000文字 | 1.133 | 0.826 | 1.544 | 1.311 |

GB18030 と JIS の追加後は入力単位で復号処理を選択する。従来の11種の共通2バイト文字を再測定したところ、Shift_JIS は1.758 → 1.285、Big5 は1.441 → 1.314、EUC-JP は1.331 → 1.292 ns/文字だった。11種ともこの測定では `encoding_rs` を直接使う場合を下回ったが、特に EUC-JP の差は小さい。いずれも初期の試測と同一環境での同時比較ではない。

**✅ JIS 面の共有を比較済み** `x-JIS0208` の6,879文字と `JIS_X0212-1990` の6,067文字は、EUC-JP の対応する面と双方向で一致した。両面の名前・別名・照合用ハッシュなどの追加は計560バイト。EUC-JP の表を参照し、別の復号表や逆引き表は作らない。ASCII に見えるバイト列も2バイトずつ処理する。Java 8 は先頭バイトの有効範囲に応じて不正入力1バイトと変換不能2バイトを区別し、Java 11 以降は未定義の組を変換不能2バイトとする。全2バイト列、全 UTF-16 コード単位、ASCII に見える列、変換器の名前と置換バイト、ストリームを含む `--charset-tables` が5世代で一致した。`--charset-registry` では [Java 21 の既知の更新版差](COMPATIBILITY.md) があり、21.0.2 で独自 Charset の別名配列の変更が見える点だけが基準の21.0.13.1と異なる。

**IBM と Solaris の派生文字セット** `x-IBM1381`、`x-IBM950`、`x-IBM942`・`x-IBM943`・`x-IBM949` と各 C 付き、`x-Big5-Solaris` を追加した。[生成ツール](../tools/double-byte-charsets.py)で OpenJDK から抽出した名前・別名・順逆の差分などの追加は計23,241バイト。Java 11 以降の `cp932` は `x-IBM942C` の別名。C なしの3種は ASCII 範囲内の変換にも表を使う。Big5 と Solaris の差は7文字、IBM 各組の差は1〜5文字で、異なる256要素のページだけを複製し、変換開始時に索引を選択する。

Java 25 の双方向の保持量は IBM 942 の組が85,120バイト、943 が87,680バイト、949 が137,856バイト、Big5 と Solaris が103,552バイト。各組の片方を使った時点で差分も初期化し、2種類目の増分は復号のみ・符号化のみ・双方向のいずれもゼロ。Big5 単独では差分のため復号に1,024バイト、符号化に4,096バイトを追加する。測定は上記と同じアロケーターの差分。

**簡易 EUC と PCK・MS936**　`x-IBM970` は EUC-KR、`x-IBM1383` は GBK、`x-PCK` は Shift_JIS を基に OpenJDK の差分を適用する。IBM 2種では `8E`・`8F` を先頭の1バイトで不正入力と判定し、その他の未定義の2バイト列は2バイト分の変換不能として扱う。Java 8 と 11 以降では `x-IBM970` の `A2 C1` と逆変換、`x-IBM1383` の別名が異なる。`x-mswin-936` は GBK と復号3か所・符号化4か所が異なるため、差のあるページだけを複製する。GBK のみでも両方向の初期化後は追加の7ページと索引2個で4,608バイト増える。4種の追加で生成 TSV は4,995バイト増えた。

`x-IBM948` は漢字2区間のバイト位置を[初期化時に Big5 に変換](../third_party/encoding_rs/src/java/ibm948.rs)する。1行188位置を157位置に換算し、OpenJDK の復号結果と一致した部分だけを採用する。通常の変換では他の2バイト文字セットと同じ索引を使う。生成 TSV の追加は7,809バイト。追加5種を含む `--double-byte` は OpenJDK 8・11・17・21・25 と一致した。Java 21.0.2 での `--charset-registry` は独自 Charset の別名配列を変更する試験に21.0.13.1 との既知の差がある。

[変換表とストリームの比較](../tests/fixtures/DoubleByteProbe.java)で全2バイト列、全 UTF-16 コード単位、別名、ASCII 範囲の制御文字・バックスラッシュ、Solaris の7組を検査した。`--charset-tables` と `--input-reader` は OpenJDK 8・11・17・21・25 で全25件が一致した。

索引を選んだ後、復号は定義済みの2バイト列と単バイトを連続処理し、未定義の列や EUC-JP の3バイト列では従来の判定に戻る。Rust 文字列の符号化は1・2バイトの書き込み幅を固定した。初期化済みの Rust 単体で、従来の直接索引と変換ループを使う比較版、共有索引と新ループを使う版の順に示す。`rustc -O` で両版の変換結果の一致を確認し、100回ずつ順番を交替して20組の中央値を測定した。単位は ns/文字。Wasm 境界、初期化、逐次変換は含まない。

| 入力 | 復号 比較版 | 復号 共有版 | 符号化 比較版 | 符号化 共有版 |
| --- | ---: | ---: | ---: | ---: |
| Big5 の2バイト列13,708組 | 2.611 | 2.028 | 3.274 | 1.760 |
| Big5 と ASCII を交互に配置 | 1.852 | 1.402 | 2.859 | 1.311 |
| Shift_JIS の2バイト列6,879組 | 2.578 | 2.007 | 3.245 | 1.779 |
| Shift_JIS と ASCII を交互に配置 | 1.846 | 1.392 | 2.822 | 1.329 |

**✅ 比較済み** [文字セットプロバイダーの検索と列挙](../tests/fixtures/CharsetProviderProbe.java) は JAR 内のサービス設定、マニフェストの依存 JAR、名前付きモジュールの `provides` 宣言を利用する。組み込み文字セットの優先、重複する名前の選択、直近 2 件のキャッシュ、スレッド単位の再帰防止、例外後の再検索を `bash tests/compare-runtime.sh --charset-provider` で比較する。変換テストではプロバイダーが UTF-8 の変換器を返す。

**✅ 比較済み** [アプリ独自の文字コード変換器](../tests/fixtures/CustomCoderProbe.java) は `CharsetDecoder` と `CharsetEncoder` を継承し、JAR 内の `decodeLoop` と `encodeLoop` を実行する。出力不足からの再開、エラー時の停止・置換・読み飛ばし、末尾の不完全な入力、`flush`・`reset`、`canEncode` の設定復元、`Charset` を渡す `String` の生成とバイト列への変換を Java 8・11・17・21・25 で比較した。再実行には `bash tests/compare-runtime.sh --custom-coder` を使用する。組み込み変換器は `--charset-coders` で比較できる。

**✅ 比較済み** [文字セット名を指定した文字列変換](../tests/fixtures/CharsetStringProbe.java) と [バイト出力の文字列化](../tests/fixtures/CharsetOutputProbe.java) は `String` のバイト配列コンストラクター、`getBytes`、`ByteArrayOutputStream.toString` を対象とする。Java の別名、独自プロバイダーの検索、変換範囲、未登録名と不正名の `UnsupportedEncodingException`、プロバイダー由来の例外を `--charset-strings`、`--custom-coder`、`--charset-provider` で比較する。`toString(Charset)` は Java 11 以降が対象。

**✅ System.arraycopy の例外を比較済み** [比較テスト](../tests/compare-arraycopy-failures.sh) は Java 8・11・17・21・25 で各 58 行が一致。負の位置・長さ、int の上限を超える終端、全プリミティブ配列と参照配列、型不一致が起きるまでの部分コピー、同一配列内の重複範囲、PushbackReader.unread の不正な範囲を検査した。Java 8 では詳細文を付けず、11 以降は失敗時にのみ詳細文を組み立てる。

**✅ LineNumberInputStream を実装・比較済み** [比較テスト](../tests/compare-line-number-input.sh) で Java 8・11・17・21・25 の各 31 行が一致した。CR・LF・CRLF の正規化、行番号と先読みを含む mark/reset、skip、部分読み込み後の IOException を確認した。

**✅ Files.setAttribute の時刻と Unix 権限を比較済み** [比較テスト](../tests/compare-named-attributes.sh) で Java 8・11・17・21・25 の更新時刻、アクセス時刻、unix:permissions、独自プロバイダー、値の型検査を照合した。シンボリックリンク自体の時刻変更は Linux 版 OpenJDK 8・11 で失敗し、17 以降で成功する。作成時刻の指定は受け付けるが変更しない。

**✅ Files の属性名指定による読み込みを比較済み** [比較テスト](../tests/compare-named-attributes.sh) で Java 8・11・17・21・25 の Files.readAttributes、Files.getAttribute、FileSystemProvider.readAttributes を検証した。basic、posix、unix、owner、dos の属性選択、変更不可のマップ、シンボリックリンクの追跡、独自プロバイダーへの委譲を照合した。

**✅ 異なるファイルシステムプロバイダー間のコピーと移動を実装・比較済み** [比較テスト](../tests/compare-foreign-files.sh) でファイルの双方向転送、ディレクトリ、置換、時刻・アクセス権、移動元の削除、属性設定失敗時の後始末を OpenJDK 8・11・17・21・25 と照合した。

<a id="scope-zipfs"></a>

**ZipFS の読み取り**　[組み込みプロバイダー](../src/wasm/bytecode/filesystem/path/system/zip.rs) は、WASI で許可されたローカル ZIP・JAR を開く。`jar:file:` のマウントは URI で再検索でき、同じ ZIP を `Path` から開くと独立したファイルシステムになる。閉じると、そのマウントの登録とディレクトリー索引を解放する。リモート JAR は引き続き拒否する。

[ファイルの読み取り](../tests/fixtures/ZipFileSystemProbe.java) は既存の `ZipFile` の索引と展開処理を再利用する。後方シークではエントリーを開き直す。[ディレクトリー一覧](../tests/fixtures/ZipDirectoryProbe.java) や暗黙の親ディレクトリーの確認が必要になったときだけ子の名前を索引化する。[基本属性と ZIP 固有属性](../tests/fixtures/ZipAttributesProbe.java) は中央ディレクトリーから取得し、サイズ、圧縮後のサイズ、CRC、圧縮方式の取得に本文の展開は不要。Java 8 でもシークは 11 以降と同じく利用できる。比較には [ZipFS の比較スクリプト](../tests/compare-zip-filesystem.sh) を使用する。

**✅ ZipFS の比較**　OpenJDK 8・11・17・21・25 を対象に、上記 3 件と [ファイルストア](../tests/fixtures/ZipStoreProbe.java)、[例外とパスの正規化](../tests/fixtures/ZipPathErrorsProbe.java)、[URI の往復](../tests/fixtures/ZipUriRoundTripProbe.java) を検証した。8u514 のシークは逐次読込で得たバイトを期待値とし、[空白を含む ZIP 名の URI](ISSUES_OpenJDK.md#zip-uri-8) は Java 8 設定でも 11 以降の動作に合わせる。ZIP 名を二重にエスケープせず、元のマウントとパスに戻す。メンバー名の `?`、角括弧、空白、非 ASCII 文字、`#`、`%` も照合した。Java 8 のディレクトリー列挙ではフィルターに絶対パスを渡し、ディレクトリー名末尾のスラッシュを保持する。全版で [読み取り専用の制限](../tests/fixtures/ZipReadOnlyProbe.java) とリモート JAR の拒否を別途確認し、各試験の前後で ZIP 全体のバイト列を照合した。既存の独自プロバイダーの探索テストも全版で通過した。

**✅ ZipFS の文字コード指定（OpenJDK 8・11・17・21・25 と比較済み）**　マウント時に環境マップの `encoding` を `Charset.forName` で解決し、同じ文字コードを `ZipFile` の検索と列挙で使う。省略時は UTF-8。版ごとの変換表は Charset API と共有する。[比較コード](../tests/fixtures/ZipEncodingProbe.java) は Windows-31J の日本語名、別名 MS932、無効な指定、失敗後の再マウントを扱う。

**✅ ZipFS の複数リリース JAR（同 5 版と比較済み）**　[マウント設定](../src/wasm/bytecode/filesystem/path/system/zip/release.rs) は Java 8 で版指定を無視し、11 で `multi-release`、17・21・25 で優先キー `releaseVersion` も扱う。指定があり、かつ主属性の `Multi-Release` が真なら、[版別の索引](../src/runtime_cli/archive/filesystem/zip_file/release.rs) をそのマウントだけに作る。[比較コード](../tests/fixtures/ZipReleaseProbe.java) は上書き、版別にしかないファイル、物理パス、指定の優先順位と例外を扱う。

**✅ ZipFS の版ディレクトリ選択を OpenJDK 8・11・17・21・25 と比較済み**　`ZIP_PROBE=ZipReleaseProbe tools/low-load bash tests/compare-zip-filesystem.sh` で、版指定が有効なときに `versions/8` のファイルも選択し、空ディレクトリを論理パスに追加しないことを確認した。`9` と `09`、`010` と `10` は先に現れたディレクトリだけを選び、選択外のファイルも物理パスで読み取れる。Java 8 では引き続き版指定を無視する。

**✅ ZipFS の URI とパス同一性を OpenJDK 8・11・17・21・25 と比較済み**　[ZipReleaseProbe](../tests/fixtures/ZipReleaseProbe.java) で Java 21・25 の `toUri()` は正規化したパスから選択済みの物理名を返し、8・11・17 は元の絶対パスを保つことを確認した。閉じたマウントでの URI 生成、空白・`#`・`%` のエスケープ、`toRealPath()` の論理名、別マウント上の存在しないパス同士の `Files.isSameFile` も比較した。

**✅ ZIP 内の権限の読み取り（同 5 版と比較済み）**　[zip:permissions](../tests/fixtures/ZipPermissionsProbe.java) は Java 17・21・25 で ZIP の中央ディレクトリーに記録された Unix 権限を返す。権限ビットがすべてゼロなら空集合、DOS 形式や暗黙のディレクトリーなら `null`。8・11 では属性名を返さない。アーカイブを格納するホスト側の権限とは独立している。

**✅ ZipFS の POSIX ビュー（同 5 版と比較済み）**　[型別の属性と名前付きビュー](../tests/fixtures/ZipPosixProbe.java) は Java 17・21・25 で `enablePosixFileAttributes` に `Boolean.TRUE` または文字列 `"true"` を指定すると有効になる。8・11 はこの設定を無視する。所有者とグループはアーカイブから、既定の権限は `rwxrwxrwx` から取得する。`defaultOwner`、`defaultGroup`、`defaultPermissions` を指定できる。既定の権限セットはマウント時にコピーし、ZIP に Unix 権限が記録されている場合はそちらを優先する。

**✅ マウント時の圧縮方式指定（同 5 版と比較済み）**　[比較コード](../tests/fixtures/ZipCompressionOptionProbe.java) で `compressionMethod` と `noCompression` の同時指定を扱う。Java 17・21・25 では既存 ZIP の読み取りでも `STORED` と `DEFLATED` 以外は拒否する。英字の大小は区別しない。

[ZipFS の比較スクリプト](../tests/compare-zip-filesystem.sh) で 12 件を 5 版ずつ実行し、60 件が通過した。例外は呼び出し側で捕捉した型を比較する。OpenJDK 8u514 が不正な文字コード名のときに標準エラーへ出す内部例外のスタックトレースは再現していない。読み取り専用の検査は javawc の制限を対象にし、実行前後のアーカイブがバイト単位で一致することも確認する。

**✅ ZipFS の属性の返却順と暗黙のディレクトリー**　[`ZipAttributesProbe`](../tests/fixtures/ZipAttributesProbe.java) で属性名の指定順、単独の `*` の列挙順、未知の名前の無視、重複した名前の位置を OpenJDK 8・11・17・21・25 と比較した。ルートと暗黙のディレクトリーでは圧縮方式は `STORED`、サイズ・圧縮サイズ・CRC は 0 で、データの展開は不要。マウントごとに 1 つの属性を共有する。OpenJDK 8 では更新時刻はエポックから −1 ミリ秒、作成・アクセス時刻は `null`。11・17・21・25 ではマウント時刻が 3 項目に使われる。

**ZipFS の更新方針を確認中**　現在は読み取り専用。既存 ZIP の変更を確定する場合、同じディレクトリーへの一時ファイル作成と置換の権限、追加のディスク容量が必要になる。新規作成、変更と削除、属性や圧縮方式の書き込みは残課題。

**読み取り専用 JRT の公開範囲**　[OpenJDK の再現試験](../tests/probe-jrt-filesystem.sh)では、起動レイヤーにないモジュールも JRT で参照できた。javawc は既存の[仮想リソース](../src/wasm/bytecode/resource.rs)に含まれる範囲だけを公開し、ホストの JDK や外部イメージを検索しない。[Java 11 の URI 変換の差異](ISSUES_OpenJDK.md#jrt-uri-11)は再現せず、Java 11 以降で `jrt:/java.base/java/lang/String.class` と `/modules/java.base/java/lang/String.class` を相互変換する。[比較テスト](../tests/compare-jrt.sh)で Java 11・17・21・25 設定を OpenJDK 25 と照合した。基本属性、逐次読み取り、ディレクトリ列挙、`/packages` からモジュールへのリンク、存在しない項目、共有・個別マウントの動作を確認した。

**✅ JRT の属性ビューと実体パス**　[属性の比較](../tests/fixtures/JrtAttributesProbe.java)で OpenJDK 11・17・21・25 の結果が一致し、[比較スクリプト](../tests/compare-jrt.sh)で javawc の 4 設定とも OpenJDK 25 と一致した。`BasicFileAttributeView`、名前指定の `basic:`・`jrt:`、指定順、重複、`FileStore`、存在しないパスの例外、`toRealPath` と `isSameFile` を確認した。パッケージリンクに対する [NOFOLLOW_LINKS の差](ISSUES_OpenJDK.md#jrt-attributes)も反映した。仮想リソースの時刻は Unix エポック、圧縮イメージがないため `compressedSize` は 0、ファイル識別子には正規化した仮想パスを用いる。

**✅ Path からファイルシステムを開く 4 種のオーバーロードを実装・比較済み** [比較テスト](../tests/compare-file-system-path.sh) で OpenJDK 8・11・17・21・25 の公開範囲、登録済みプロバイダーと指定クラスローダーの探索順、環境マップの受け渡し、例外を照合した。[残課題「ファイルシステムのプロバイダー」](#todo-zipfs)。

**✅ StringReader と CharArrayReader の読み取りを比較済み** [比較テスト](../tests/compare-array-reader-dispatch.sh) で 1 文字の読み取り、例外時の位置、リフレクションによる宣言確認を OpenJDK 8・11・17・21・25 と照合した。1 文字の読み取りでは一時配列の確保を省き、Java 17 以降では `CharArrayReader.read(CharBuffer)` に対応した。

**✅ Writer と PrintWriter の append を修正・比較済み** [比較テスト](../tests/compare-writer-append.sh) で部分列処理、サブクラスの仮想呼び出し、戻り値型の違いを補うブリッジメソッドを OpenJDK 8・11・17・21・25 と照合した。

**✅ PrintWriter の仮想呼び出しと同期を修正・比較済み** [比較テスト](../tests/compare-print-writer-dispatch.sh) でサブクラスの print と println、オブジェクトの文字列変換とロックの順序、例外時のロック解放を OpenJDK 8・11・17・21・25 と照合した。各バージョンで標準と指定した改行文字の両方を検証した。

**✅ Writer の作業配列と BufferedWriter の書き込みを修正・比較済み** [文字列の保護](../tests/compare-writer-buffer.sh) と [分割書き込み・改行](../tests/compare-buffered-writer.sh) を OpenJDK 8・11・17・21・25 と照合した。Jakarta と javax の Servlet 出力もコア Wasm とコンポーネントの計 44 リクエストで Tomcat と一致した。

**✅ BufferedInputStream の一括転送を実装・比較済み** [比較テスト](../tests/compare-buffered-transfer.sh) で大きな配列への直接読み取り、mark/reset、サブクラス、出力失敗時の未読データ、転送量のオーバーフローを OpenJDK 8・11・17・21・25 と照合した。21・25 は条件を満たせばバッファ内の残りを出力後、入力元へ転送を委譲する。

**✅ ファイルストアの列挙を実装・比較済み** [FileSystem.getFileStores](../tests/compare-file-stores.sh) は WASI で公開したディレクトリのマウントを重複なく返し、公開先がなければ空になる。OpenJDK 8・11・17・21・25 と比較し、25 では ext4 と tmpfs の同時公開も確認した。

<a id="scope-watch"></a>

**✅ Linux のファイル監視を実装・比較済み** [比較テスト](../tests/compare-watch-service.sh) で `WatchService`・`Path.register` のキー再登録、作成・変更・削除、相対パス、リセット、キャンセル、割り込み済みの待機、クローズを OpenJDK 8・11・17・21・25 と照合。WASI で公開したディレクトリを開き、その記述子を通じて inotify で監視する。Java 25 では公開範囲外へのリンク拒否と外部プロセスによる作成も確認。待機は 1 ms ごと。[残課題「ファイル監視」](#todo-watch)。

**✅ 監視キューの待機とイベント保持を比較済み** [キューの比較](../tests/fixtures/WatchQueueProbe.java) で `take` と時間指定 `poll` の待機中のクローズ・割り込み、別のファイルへの書き込みを挟む変更の集約、キャンセル・終了後のイベント取得、例外の優先順位を全 5 版で確認。Java 25 では初回登録時の `jdk.nio.file.WatchService.maxEventsPerPoll` と `OVERFLOW` を検証。旧コンパイラが生成した Wasm でも再コンパイルなしで利用でき、上限は従来の 512 件。

**✅ Linux の登録時の例外を比較済み** [独自の修飾子](../tests/fixtures/ExtendedWatchProbe.java) が組み込みと同じ名前を返しても拒否する。独自のイベント種別では `name()` を呼び、例外のメッセージに使う。イベント種別、監視サービスの終了、修飾子、対象パスの順でエラーを判定する。`tools/low-load bash tests/compare-watch-service.sh` と `tools/low-load bash tests/compare-extended-watch.sh` を Java 8・11・17・21・25 で実行し、計15件が一致した。

**✅ Linux のカーネルキューあふれを検証済み** [負荷試験](../tests/check-watch-overflow.sh) は Java 25 のキーごとの上限を inotify の上限より高くし、初回取得前に同じファイルを交互に改名する。カーネル上限16,384件で、変更のない監視先を含む有効な2キーに `OVERFLOW` が各1件届き、`context()` は null、キャンセル済みキーには通知なし。リセット後も作成通知を受け取れた。`tools/low-load bash tests/check-watch-overflow.sh` はホストの上限を変更せず、65,536件を超える環境では負荷を抑えるため実行を省略する。javawc が取得時にキューを読むことを利用した試験で、OpenJDK との発生タイミングの比較は行わない。

**✅ Path の既定メソッドと可変長引数を比較済み** [比較テスト](../tests/compare-path-defaults.sh) で独自ファイルシステムへの委譲、Java 8 の抽象メソッド、Java 25 の `resolve` の両オーバーロードなどを全 5 版で計 10 件確認。

**✅ Files 経由の入出力と割り込み済みスレッドを比較済み** [比較テスト](../tests/compare-provider-input.sh) で `newInputStream`・`readAllBytes`・`newBufferedReader`・`readAllLines`・`newOutputStream` を OpenJDK 8・11・17・21・25 と照合した。既定プロバイダーでは Java 8 で割り込みを検出し、11 以降ではフラグを維持して処理する。明示的な Channels アダプターとの違い、独自プロバイダーのサイズ報告と実際の読み取り量の差、短い読み込みとクローズ回数を確認した。

**✅ 独自ファイルシステムへの出力を比較済み** [比較テスト](../tests/compare-provider-output.sh) で `FileSystemProvider.newOutputStream` から `newByteChannel` への委譲、部分書き込み、クローズ、既定オプションと READ 拒否を OpenJDK 8・11・17・21・25 と照合した。存在・読み書き・実行権限の照会と例外も確認した。

**✅ ファイル種別のプロバイダー委譲を比較済み** [比較テスト](../tests/compare-file-type-provider.sh) で `Files.isDirectory`・`isRegularFile`・`isSymbolicLink` の独自プロバイダーへの委譲を OpenJDK 8・11・17・21・25 と照合した。21・25 では `FileSystemProvider.readAttributesIfExists` のリンク追跡設定、ファイル不在、親が通常ファイルの場合、アクセス拒否も確認した。

**✅ ACL 属性ビューとエントリーを比較済み**　[ACL の比較](../tests/compare-acl-view.sh) で OpenJDK 8・11・17・21・25 と照合した。Linux の標準プロバイダーは ACL ビューを返さず、独自プロバイダーには型と `NOFOLLOW_LINKS` を渡す。[AclEntry と Builder](../src/wasm/bytecode/filesystem/path/acl.rs) は権限とフラグをそれぞれ整数に保存し、取得時に独立した集合を生成する。設定中に例外が起きても元の値を維持する。`hashCode()` は 8・11・17・21 で 127 を乗じる計算、25 で `Objects.hash` に相当する計算とし、ゼロ以外の結果を再利用する。権限の別名 3 個は既存の列挙値を指す通常の静的フィールドとし、列挙値の一覧から除く。Java SE 25 の `java.nio.file.attribute` は公開型 25、メソッド・コンストラクター 86、フィールド 34 の宣言がすべて一致した。

**✅ Linux の DOS 属性ビューを比較済み** [比較テスト](../tests/compare-dos-view.sh) で DosFileAttributeView と DosFileAttributes を OpenJDK 8・11・17・21・25 と照合した。同じ記述子で基本属性と user.DOSATTRIB を取得し、4 フラグの変更とスナップショット、時刻変更、NOFOLLOW_LINKS、破損値の IOException を確認した。Linux のユーザー拡張属性に対応したファイルシステムが必要。

**✅ Linux のユーザー定義拡張属性を比較済み** [比較テスト](../tests/compare-user-attributes.sh) で Java 8・11・17・21・25 の Files.getAttribute、readAttributes、setAttribute の user: 指定を検証した。属性の列挙、バイト配列、ByteBuffer の位置、シンボリックリンクを確認し、WASI の公開範囲外への書き込みも拒否された。

**✅ Linux の UserDefinedFileAttributeView を比較済み** [型付き API のテスト](../tests/compare-user-view.sh) で OpenJDK 8・11・17・21・25 と name、list、size、read、write、delete の結果を照合した。属性名の一覧は値を読み込まず、変更不可のスナップショットで返す。直接バッファ、読み取り専用バッファ、容量不足、存在しない属性のサイズ取得・読み取り・削除を含む。例外メッセージと FileSystemException の理由、失敗時のバッファ位置も比較した。

**✅ Files.probeContentType の内容判定・拡張子判定・SPI を比較済み** [比較テスト](../tests/compare-file-types.sh) で Java 8・11・17・21・25 の FileTypeDetector の呼び出し順、インスタンス再利用、例外伝播、標準判定を照合した。Java 8 の Linux 向けでは [GIO による判定](../src/runtime_cli/archive/filesystem/path/mime.rs) を SPI の後、MIME 表の前に行う。WASI で公開されたファイルを記述子で固定し、ディレクトリと空ファイルを先に判定する。名前で確定できない通常ファイルだけ先頭 16 KiB までを調べる。GIO がない場合は拡張子の表を使う。拡張子のない画像、PDF、ZIP、クラス、テキスト、リンクを比較し、公開範囲外とパイプから内容を読まないことも確認した。Java 11 以降にはこの内容判定を追加しない。

**✅ ユーザー別の MIME 設定を比較済み** [比較テスト](../tests/compare-user-mime-types.sh) で Java 8・11・17・21・25 の user.home/.mime.types の優先順位、複合拡張子、継続行、重複、初回読み込み後のキャッシュを照合した。ユーザー設定は WASI で公開した範囲から読む。システム共通の /etc/mime.types は従来どおりホスト側を参照する。

**✅ Files のテキスト書き込みを比較済み** [比較テスト](../tests/compare-write-files.sh) で Java 8・11・17・21・25 の Files.write(Iterable) と Java 11 以降の Files.writeString の計 4 形式を検証した。標準出力とファイル内容を照合し、文字変換エラー時に既存ファイルを維持すること、行の反復中に失敗した場合の書き込み内容も確認した。writeString は全体をエンコードした後、既定の UnixPath と組み込み文字セットでヒープバッファの有効範囲を直接書き込む。独自の文字セットやプロバイダーではコピーを維持する。

**✅ 非同期チャネルとストリームの変換を比較済み** [非同期チャネル比較](../tests/compare-async-channel-streams.sh) で Java 8・11・17・21・25 の AsynchronousByteChannel に対する Channels.newInputStream と newOutputStream の部分書き込み、割り込み後の待機再開とフラグ復元、例外の変換、クローズを確認した。[同期チャネル比較](../tests/compare-stream-channels.sh) には呼び出し前から割り込まれている場合を追加した。

**✅ Channels の文字変換を比較済み** [比較テスト](../tests/compare-text-channels.sh) で Java 8・11・17・21・25 の newReader と newWriter を確認した。Charset 引数は 11 以降。バッファ容量、先読み、不正な入力、エンコーダーとデコーダーのリセットを比較した。具象型は既存の InputStreamReader と OutputStreamWriter を使用。21 以前の書き込みはマルチバイト文字で停止しないよう最小容量を 4 バイトとした。

**✅ ストリームと NIO チャネルの相互運用を比較済み** [Channels.newChannel の比較](../tests/compare-stream-channels.sh) で Java 8・11・17・21・25 の標準出力とファイル内容が一致した。部分読み取り、直接・読み取り専用バッファ、分割書き込み、ファイルチャネルの同一性、クローズの伝播を確認した。

**✅ 待機中のチャネルへの割り込み** [比較テスト](../tests/compare-blocking-adapters.sh) で、入力と出力をそれぞれ `Channels.newChannel` で包む場合と、独自プロバイダーからストリームに戻して `Files` 経由で使う場合を確認した。別スレッドの `interrupt()` が戻るまでにストリームを1回閉じ、待機中の処理が割り込みフラグを消しても `ClosedByInterruptException` を返す。4ケースとも OpenJDK 8・11・17・21・25 と一致した。対象はゲストの待機を伴う処理で、ホスト OS のシステムコールの強制中断は含まない。

**✅ ByteBuffer.asCharBuffer を比較済み** [比較テスト](../tests/compare-byte-char-views.sh) で Java 8・11・17・21・25 のヒープ、直接、ファイルマッピングの各バッファについて、バイト順、共有領域への書き込み、読み取り専用、compact とファイル内容が一致。重複し得る領域への一括転送には一時的な char 配列を使う。

**✅ MappedByteBuffer の数値ビューを比較済み** [比較テスト](../tests/compare-mapped-numeric-views.sh) で Java 8・11・17・21・25 の short、int、long、float、double ビューを確認した。チャネルを閉じた後の読み書き、バイト順、重複する範囲の転送、compact、force を含め、保存した 8,192 バイト全体が一致した。

**✅ ShortBuffer・FloatBuffer・DoubleBuffer を比較済み** [比較テスト](../tests/compare-numeric-buffers.sh) で Java 8・11・17・21・25 のヒープと直接バッファのビュー、読み取り専用、NaN と符号付きゼロ、比較とハッシュを確認した。mismatch と絶対位置指定の転送を含めて計 12 組が一致。

**✅ NIO バッファとファイルの比較を確認済み** [比較テスト](../tests/compare-nio-mismatch.sh) で Java 8・11・17・21・25 の ByteBuffer の等価性、順序、ハッシュ値、文字列表現を確認した。ByteBuffer.mismatch は Java 11・17・21・25、Files.mismatch は Java 17・21・25 で比較した。

**✅ FileFilter と FilenameFilter を比較済み** [比較テスト](../tests/compare-file-filters.sh) で Java 8・11・17・21・25 の各 21 行が一致。File.list と listFiles のフィルター付き呼び出し、親と子の参照同一性、ラムダとメソッド参照、null、例外、Java 25 の空パスからの相対名を確認した。

**✅ FilterWriter と Writer の保護フィールドを比較済み** [比較テスト](../tests/compare-filter-writer.sh) で Java 8・11・17・21・25 の各 19 行が一致。書き込み・flush・close の委譲、例外の伝播、FilterWriter.out の差し替え後の Writer.lock の同一性、PrintWriter.out を確認した。

**✅ Writer の同期を比較済み** [ロック確認用のテスト](../tests/fixtures/WriterMonitorProbe.java) で、書き込み・flush・close の委譲中、例外後、再入時に `Thread.holdsLock` が返す値と、StringWriter・PipedWriter のロック対象を確認した。CharArrayWriter はサブクラスが変更した `lock` も使用する。OutputStreamWriter は出力先と独立して同期する。Java 21 の標準クラスに限り非公開のロックを使い、サブクラスと他の対象版では Writer 自身を使う。OpenJDK 8・11・17・21・25 でFilterWriter、WriterMonitor、BufferedWriter、WriterBuffer、PrintWriterDispatch の計 25 件が一致した。Java 21 の CustomWriter、FileWriter、CharArrayWriter も一致した。複数 CPU での競合は並列実行の課題で扱う。

**✅ StringBufferInputStream を実装・比較済み** [比較テスト](../tests/compare-string-buffer-input.sh) で Java 8・11・17・21・25 の各 26 行が一致した。UTF-16 の各コード単位の下位 8 ビットの読み出し、スキップとリセット、終端、引数エラー、サブクラスによる buffer・pos・count の変更を確認した。

**✅ バイトパイプを実装・比較済み** [比較テスト](../tests/compare-piped-bytes.sh) で `PipedInputStream` と `PipedOutputStream` の出力が Java 8・11・17・21・25 で各 32 行一致。循環バッファーの折り返し、一括転送、protected の receive の呼び分け、書き込み待機中の割り込み、送信スレッドの終了、閉じた後の動作を確認した。共通の待機処理を使う文字パイプも Java 25 で比較した。

**✅ FilterReader と PushbackReader の代表例を比較済み** [比較テスト](../tests/compare-pushback-reader.sh) で Java 8・11・17・21・25 の各 44 行が一致。継承先での in の差し替え、lock、mark と reset、単一文字と文字列範囲の読み戻し、skip、終端と close、StringReader を閉じた後の読み込みを確認。

**✅ OutputStream.nullOutputStream() を実装・比較済み** [比較テスト](../tests/compare-null-output-stream.sh) で Java 11・17・21・25 を照合。範囲検査、閉じた後の write と flush、BufferedOutputStream と DataOutputStream 経由の書き込み、transferTo、Writer と OutputStream の破棄用ストリームが宣言する例外を確認した。

**✅ Writer.nullWriter() を実装・比較済み** [比較テスト](../tests/compare-null-writer.sh) で Java 11・17・21・25 の出力各 40 行が一致。write、Appendable 経由の append、flush、複数回の close、閉じた後の null 引数と範囲外エラーの優先順位、独自 CharSequence、StringReader.transferTo を確認した。

**✅ 比較済み** [InputStreamReader の独自デコーダー](../tests/fixtures/CustomReaderProbe.java) と [OutputStreamWriter の独自エンコーダー](../tests/fixtures/CustomWriterProbe.java) はサービスで登録した名前、`Charset`、変換器インスタンスを受け付ける。分割入力、読み取り失敗後の再試行、`ready()`、入力終端でのリセット回数、出力バッファーを超える書き込み、変換失敗後の再利用を比較する。再検証には `bash tests/compare-runtime.sh --input-reader` と `bash tests/compare-runtime.sh --custom-writer` を使用する。

**✅ 標準ファイル記述子**　[比較テスト](../tests/compare-standard-descriptors.sh) で OpenJDK 8・11・17・21・25 の `FileDescriptor.in/out/err` を照合した。入力位置の共有、直接バッファによるチャネル転送、共有記述子のクローズとエラー状態、20,003 バイトの入力から標準出力・標準エラーへのバイナリ出力を確認した。標準記述子はシーク不可で、入力の `available()` は未読データを先読みせず 0 を返す。

**✅ ファイル転送・文字出力・空の直列化フィールド**　[入出力比較](../tests/compare-write-files.sh) の `--stream-overrides` で Java 8・11・17・21・25 の公開コンストラクター、File.toURL、OutputStreamWriter の呼び出し先を照合した。11 以降は転送先のバイト列とチャネル位置も確認した。[空配列の比較](../tests/fixtures/EmptyStreamFieldsProbe.java) は `tests/compare-runtime.sh --empty-stream-fields` で全 5 バージョンを照合した。

**✅ java.io の例外フィールドと原因**　[例外比較](../tests/fixtures/IoExceptionProbe.java) で `classname`、`detail`、`bytesTransferred` の読み書きを OpenJDK 8・11・17・21・25 と照合した。21・25 では [原因付きコンストラクター](../tests/fixtures/IoExceptionCauseProbe.java) も検証した。再実行は `tools/low-load bash tests/compare-runtime.sh --io-exceptions`。[Externalizable](../tests/compare-externalizable.sh) のプロトコル 1・2 では OpenJDK 25 と出力バイト列を比較し、無効なコンストラクターによる例外のクラス名と、その変更前後のメッセージを確認した。

**✅ 入力バッファの保護フィールド**　[比較テスト](../tests/fixtures/InputFieldsProbe.java) で BufferedInputStream の 5 フィールドと CharArrayReader の 4 フィールドを OpenJDK 8・11・17・21・25 と照合した。サブクラスの直接操作と標準メソッドは同じ WasmGC フィールドを参照する。修飾子、マークを保持した拡張、配列の差し替え、範囲外アクセス後の位置、close 後の状態を確認した。再現は `tools/low-load bash tests/compare-runtime.sh --input-fields`。

**✅ ByteArrayInputStream の一括読み込みと転送**　[メソッド宣言と基本操作](../tests/fixtures/ByteInputMethodsProbe.java) を OpenJDK 8・11・17・21・25、[一括操作](../tests/fixtures/ByteInputBulkProbe.java) を 11・17・21・25 と比較した。残りの範囲を直接コピーする readAllBytes、オーバーライドした read を 1 回呼ぶ readNBytes、転送失敗後の再試行、128 KiB 境界、出力先からの配列書き換えを確認した。Java 25 では指定の標準出力ストリーム 3 クラス以外に一時配列を渡す。再現は `tools/low-load bash tests/compare-runtime.sh --byte-input`。

**✅ ByteArrayOutputStream の呼び出し先と同期を比較済み** [比較テスト](../tests/compare-byte-output-dispatch.sh) で writeBytes・writeTo・toString(int) を検証した。[内部配列の比較](../tests/compare-byte-output-storage.sh) では Java 8・11・17・21・25 で保護フィールド `buf` と `count`、容量の拡張、転送先との配列共有を確認した。Java 21 の仮想スレッドではコピーを渡す。

**✅ InputStreamReader.read(CharBuffer) を比較済み** [比較テスト](../tests/compare-input-reader-buffer.sh) で Java 8・11・17・21・25 の宣言元、部分バッファ、読み取り位置と例外時の動作を照合した。

**✅ 実装済み** [InputStreamReader の配列読み込み](../src/runtime_cli/archive/decoder/input_reader.rs) はデコード済みの連続した UTF-16 コード単位を Java の `char[]` に一括転送する。出力範囲の末尾でサロゲートペアを分割せず、不正入力を報告する場合は直前までの出力を残す。[比較用フィクスチャ](../tests/fixtures/InputStreamReaderProbe.java)

**✅ 比較済み** [PrintWriter と Formatter のファイル出力](../tests/fixtures/PrintFileProbe.java) はパス名と `File`、名前で選んだ独自エンコーダー、不正な文字セット名を指定した場合のファイル内容の維持、`Files.newBufferedWriter` の変換エラーとファクトリーの失敗を対象とする。Java 11 以降では [Charset 指定の出力と追記](../tests/fixtures/PrintCharsetProbe.java) も含む。`bash tests/compare-runtime.sh --print-files` で Java 8・11・17・21・25 の標準出力と出力ファイルのバイト列を OpenJDK と比較した。`--print-writer` でストリーム出力と書式設定を確認できる。

**✅ 完了** [クラスパスのディレクトリ取得](../tests/fixtures/DirectoryResourceProbe.java) は ZIP に明示的に格納されたディレクトリを末尾スラッシュの有無にかかわらず検索する。同名ファイルの優先、暗黙の親ディレクトリの不在、`JarURLConnection` のエントリ名とストリームを Java 8・11・17・21・25 で比較した。マルチリリース JAR のバージョン別ディレクトリは、Java 11 ではそのバージョンにディレクトリしかない場合も、17・21 では同じバージョンにファイルが存在する場合だけ選択する。Java 25 ではベースディレクトリを使用する。通常 JAR とマルチリリース JAR の両方で、対象リリースより新しいパスを含む `META-INF/versions/...` の直接指定を Java 8・11・17・21・25 で比較した。再検証は `bash tests/compare-runtime.sh --directory-resources`。Spring Boot の JAR・WAR ではアプリと依存 JAR 2 個の同一パッケージを列挙し、システムローダーとの分離を Java 21・25 で照合した。

**✅ 実装・比較済み** [組み込み JAR の仮想クラス](../tests/fixtures/JarClassResourceProbe.java) を `ClassLoader`、元の URL、相対 URL、`JarURLConnection`、`JarFile` から取得すると同じ宣言バイト列を返す。サイズと CRC は宣言に合わせ、署名検証には元のバイト列を使う。`bash tests/compare-runtime.sh --jar-class-resources` で本体と依存 JAR のクラスを別のローダーで定義し、OpenJDK 8・11・17・21・25 とクラス名が一致した。Java 25 では `--signed` を追加し、読み出し前後の証明書の有無も検証した。

**✅ 完了** [バージョン付きクラスリソースの比較](../tests/fixtures/VersionedClassResourceProbe.java) では、通常 JAR の `META-INF/versions/26/` だけに置いた Java 8 形式のクラスを、明示パスで取得して独自ローダーで定義する。仮想クラスの宣言から元の実装を呼び出し、OpenJDK 25 と javawc-cli の戻り値が一致した。アーカイブのクラス ID は仮想呼び出し用の予約値 0 と -1 を避けて割り当てる。再検証は `bash tests/compare-runtime.sh --versioned-class-resource`。

**✅ 完了** Spring Boot の実行可能 JAR・WAR では、依存 JAR とアプリケーションの classes ディレクトリを ZIP の中央ディレクトリに並ぶ順に検索する。展開用の `classpath.idx` はパッケージ内の検索順を変更しない。Spring Boot Loader 4.2.0 の `JarLauncher`・`WarLauncher` と javawc-cli で同一アーカイブを使い、Java 17・21・25 で重複クラスの選択、リソース列挙順と内容、システムローダーとの分離、コンテキストローダーを照合した。[比較スクリプト](../tests/compare-boot.sh) · [比較用アプリ](../tests/fixtures/boot/BootProbe.java)

**✅ 比較済み** Spring Boot の `BOOT-INF/lib/`、実行可能 WAR の `WEB-INF/lib/` と `WEB-INF/lib-provided/` では、拡張子にかかわらず ZIP として開けるライブラリを検索する。[比較スクリプト](../tests/compare-boot.sh) では `.zip`、`.jar`、拡張子なしのライブラリに同名のクラスとリソースを収録した。テキストの `README` と `broken.jar` は子ローダーの検索順に影響せず、親ローダーから読み取れる。OpenJDK 17・21・25 で両ランチャーの出力と Wasm 単体、アーカイブ直接実行の出力が一致した。通常の WAR では `inspect` で `WEB-INF/lib/A.jar` だけを依存ライブラリとして認識することも確認した。

**✅ 完了** Spring Boot Loader 4.2.0 の fat JAR に Spring Core 7.1.0 と Commons Logging 1.4.0 をそのまま同梱し、OpenJDK 25 と javawc-cli が生成した Wasm を Wasmtime で比較した。`SpringVersion.getVersion()`、`ClassPathResource` のパス正規化・存在確認・UTF-8 読み出し、`StringUtils.cleanPath()` が一致した。[比較用アプリ](../tests/fixtures/boot/CoreProbe.java) · [再検証手順 `bash tests/compare-spring.sh core`](../tests/compare-spring.sh)

**✅ 完了** `ForkJoinPool` の基本コンストラクター、共通プールの取得、ワーカー生成、`Runnable`・`Callable` の送信、結果の取得、終了待ち、終了後の拒否を Java 21・25 の OpenJDK と比較した。Java 25 の `ScheduledExecutorService` 経由の遅延実行と取り消しも一致した。Java 8・11・17 設定は Java 8 向けクラスを実行し、OpenJDK 25 の結果と照合した。[基本動作](../tests/fixtures/ForkJoinPoolProbe.java) · [予約実行](../tests/fixtures/ForkJoinScheduleProbe.java) · [再検証 `bash tests/compare-runtime.sh --fork-join`](../tests/compare-runtime.sh)

**✅ ワーカー単位の両端操作と再帰・静止待ちを比較済み** [実行キュー](../src/wasm/bytecode/concurrent/thread_pool/fork_queue.rs) はプールの連結リストを共有し、ワーカーごとに両端と件数を保持する。ローカルの件数取得と先頭参照は定数時間。別ワーカーの投入が挟まると端の削除時に走査が必要になる。ローカルが空のときの他ワーカーからの取得と、交互に投入した場合の順序を [比較テスト](../tests/fixtures/ForkQueueProbe.java) に含めた。再帰処理、静止待ちなどを含む Java 8・11・17・21・25 の延べ48件が一致した。実行の割り当ては引き続きゲストの既存の executor が担う。

開発ビルドで単一非同期ワーカーの `getQueuedTaskCount` と `peekNextLocalTask` を連続して1,000回呼んだときの1組あたりの中央値は、2,048件で8,287 ns から1,242 ns、4件で1,266 ns から1,609 ns。各3実行、各実行の初回を除く5標本で比較した。測定用 Wasm は345,982 B から346,037 B。小規模キューでの改善は確認できていない。

**✅ 完了** JMX の `MBeanServer` と `MBeanServerConnection` で通知リスナーを直接または登録済み ObjectName で指定し、個別・一括解除、通知元の置換、例外を確認した。[比較テスト](../tests/fixtures/JmxServerListenerProbe.java) を含む `tests/compare-runtime.sh --jmx` の3件が OpenJDK 21・25 と一致した。

**✅ 完了** ストリーム単位の `ObjectInputFilter` でクラス記述子、配列長、参照、`readResolve` の置換先を検査する。深さ・参照数・読取バイト数、拒否や例外の扱いを [比較テスト](../tests/fixtures/ObjectInputFilterProbe.java) で確認した。OpenJDK 21・25 と出力が一致し、Java 11・17 向けの実行結果も OpenJDK 25 と一致した。再現は `bash tests/compare-runtime.sh --object-filter`。

**✅ Java 17 以降のデシリアライズフィルターの合成と登録**　[許可・拒否と合成](../tests/fixtures/ComposedFilterProbe.java) で全 9 通りの判定、拒否時の短絡、配列の要素型とストリーム情報の引き渡しを確認した。[ファクトリーの登録](../tests/fixtures/SerialFactoryProbe.java) と [空のストリーム生成後の登録拒否](../tests/fixtures/SerialFactoryLockProbe.java) を含め、OpenJDK 17・21・25 と比較した。同一のクラスと確認できる共有フィルターとファクトリーは呼び出し元の Wasm 内で実行する。再現は `tools/low-load bash tests/compare-runtime.sh --composed-filter`。

**✅ デシリアライズフィルターの起動時設定**　`-Djdk.serialFilterFactory` を優先し、未指定ならセキュリティプロパティからシステムクラスローダーで読み込むクラスを選ぶ。[比較テスト](../tests/compare-serial-factory.sh) で、同じ Wasm の起動設定を変えて OpenJDK 17・21・25 と各 6 ケースの標準出力を比較した。クラス不在、コンストラクター内の例外、公開の引数なしコンストラクターの欠如、型不一致を含む。17 では Config の初期化失敗後の再アクセスを拒否する。21・25 では静的フィルターへのアクセスを維持し、ファクトリーの取得・登録とストリーム生成時に失敗理由を返す。標準エラーの診断ログは比較対象外。

**✅ 共通フィルターの設定優先順と不正な値**　[比較テスト](../tests/compare-serial-filter-settings.sh) で OpenJDK 11・17・21・25 と各 10 ケースの標準出力を照合した。`ObjectInputFilter.Config` の初回利用時に起動オプション `-Djdk.serialFilter` を優先し、未指定の場合だけセキュリティプロパティを参照する。不正な値は 11・17 では設定なしとして扱い、21・25 では診断内容を保持して共通フィルターの取得・登録とストリーム生成を拒否する。個別のパターン作成は引き続き利用できる。既存の Wasm は再コンパイルすると変更が反映される。

**✅ 共通フィルター・パターン式・コレクションの配列検査を比較済み** ゲストごとに起動時の `-Djdk.serialFilter` と `ObjectInputFilter.Config.getSerialFilter/setSerialFilter` を共有する。既存ストリームの設定を変えず、起動後の `System.setProperty` も反映しない。個別設定で共通フィルターを null に置き換える動作は Java 11 と17以降で区別する。

- [パターンの解析](../src/runtime_cli/archive/serial_filter.rs) は `createFilter` または起動設定の初回参照で一度行う。深さ・参照数・バイト数・配列長の上限、モジュール、クラス、接頭辞、パッケージとサブパッケージ、先に一致した規則の優先、プリミティブ配列、数値の境界と例外を比較した。
- [コレクションの復元](../src/wasm/bytecode/resource/object_input/graph/platform.rs) は ArrayList、ArrayDeque、PriorityQueue、HashMap、HashSet、IdentityHashMap、Hashtable の内部配列を確保する前に検査する。Java の配列型と長さ、深さ、参照数、読取バイト数、空の場合と拒否時の挙動を確認した。
- `bash tests/compare-runtime.sh --object-filter` で OpenJDK 11・17・21・25 の各5件が一致した。独自のフィルターファクトリーやセキュリティプロパティファイルの読み込みは対象外。信頼できない入力に対する JDK と同等の保護は未確認。

**✅ 完了** `Arrays.deepToString` のプリミティブ配列全8種、多次元配列、共有参照、循環参照を [比較テスト](../tests/fixtures/DeepArrayTextProbe.java) で確認した。OpenJDK 21・25 と出力が一致し、Java 8・11・17 向けの実行結果も OpenJDK 25 と一致した。再現は `bash tests/compare-runtime.sh --deep-array`。

**✅ 完了** `Class.isSynthetic()` がクラスの合成フラグを参照する。[比較テスト](../tests/fixtures/SyntheticClassProbe.java) でラムダ、メソッド参照、無名・ローカル・メンバークラス、配列、プリミティブ型の結果が OpenJDK 21・25 と一致した。Java 8 向けの実行結果も OpenJDK 25 と一致した。

**✅ [Object.clone の宣言例外](../tests/fixtures/LangCoreProbe.java) を OpenJDK 25 と比較済み。** Object・Enum・Thread の `getDeclaredMethod("clone").getExceptionTypes()` が `CloneNotSupportedException` を返すことを確認した。

**✅ [String の範囲指定コンストラクタ](../tests/fixtures/StringOffsetProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** char 配列、コードポイント配列、上位バイト指定、copyValueOf の負の引数と範囲超過を確認した。

**✅ [String.startsWith(String, int)](../tests/fixtures/StringOffsetProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 負の位置と `null` の組み合わせでは Java 8 は `NullPointerException`、Java 11 以降は `false` になる。

**✅ [String.charAt / codePointAt](../tests/fixtures/StringOffsetProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 空文字列、Latin-1 境界、サロゲートペア、孤立サロゲート、範囲外の例外型とメッセージを確認した。Java 11・17 の `charAt` は範囲外のときだけ Latin-1 に収まるかを判定する。

**✅ [String.substring / subSequence](../tests/fixtures/StringOffsetProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 範囲外の例外メッセージ、全範囲と空の部分文字列の参照同一性を確認した。Java 11 の引数 1 個の形式は Java 8 と同じ例外メッセージになる。

**✅ [String.translateEscapes](../tests/fixtures/StringTextProbe.java) の例外メッセージを OpenJDK 25 と比較済み。** 末尾のバックスラッシュ、非 ASCII 文字、孤立サロゲート、補助文字を含む不正なエスケープで UTF-16 単位の出力を確認した。

**✅ 完了** `java.beans.PropertyEditor` と `PropertyEditorSupport` の値・テキスト変換、リスナーの重複登録と通知中の解除、イベントの発生元、ヘッドレス時の既定値を [比較テスト](../tests/fixtures/PropertyEditorProbe.java) で確認した。OpenJDK 21・25 と一致し、Java 8 向けの実行結果も OpenJDK 25 と一致した。再現は `bash tests/compare-runtime.sh --property-editor`。戻り値型として追加した `java.awt.Component` は型情報に限る。

**✅ 完了** `NumberFormat` の数値・整数・通貨・パーセントの生成、既定と指定のロケール、`ParsePosition`、解析失敗時の例外、桁数とグループ区切りの設定を OpenJDK 21・25 と比較した。`DecimalFormat.setParseBigDecimal(true)` では小数点以下の末尾のゼロや大きな整数を保持し、パーセント・パーミルは十進数で除算する。[書式](../tests/fixtures/NumberFormatProbe.java)・[解析](../tests/fixtures/DecimalParseProbe.java)・[桁数](../tests/fixtures/DecimalSettingsProbe.java) の比較は `bash tests/compare-runtime.sh --number-format`。

**✅ 完了** [丸めと通貨の比較](../tests/fixtures/DecimalRoundingProbe.java) は全8種の `RoundingMode`、正負の丸め、`UNNECESSARY` の例外、米国・フランス・日本の書式での USD・EUR・JPY 切り替えを含む。数値書式の計5件が OpenJDK 21・25 と一致した。十進数解析は Java 8・11・17 向けでも OpenJDK 25 と一致した。

**✅ DecimalFormat の多倍長数値を比較済み** [十進数の書式化](../src/runtime_cli/archive/message_format/number.rs) は `BigInteger`・`BigDecimal` の係数とスケールを直接使い、丸め判定を `BigDecimal.setScale` と共有する。[比較テスト](../tests/fixtures/DecimalExactProbe.java) は 2⁵³ 超の整数、全8種の丸め、負数、桁上がり、指数・パーセント・パーミル、最大桁数を含み、OpenJDK 8・11・17・21・25 と一致した。`bash tests/compare-runtime.sh --number-format` で再現できる。新しい Wasm の数値書式化には `decimal-format-position` を提供するランタイムが必要。旧 Wasm 用の `decimal-format-exact` も残す。

**✅ 数値書式のフィールド位置とコンパクト表記を比較済み** [FieldPosition](../tests/fixtures/DecimalPositionProbe.java) は整数・小数・指数・区切り・符号・通貨等の位置を、既存のバッファを含め UTF-16 単位で返す。[CompactNumberFormat](../tests/fixtures/CompactNumberProbe.java) は `NumberFormat.getCompactNumberInstance` で生成し、短縮形と長形式、7ロケール、多倍長数値、解析位置、負のゼロ、末尾のゼロを比較した。[OpenJDK のデータ抽出](../build/CompactPatterns.java) で重複を除いた6,482組を832行にまとめ、[ランタイム](../src/runtime_cli/archive/message_format/number/compact.rs) で選択された行だけを解析する。`bash tests/compare-runtime.sh --number-format` の Java 8・11 各7件、17・21・25 各9件が各 OpenJDK と一致した。

**コンパクト数値の独自書式と丸め境界** [CompactPatternProbe](../tests/fixtures/CompactPatternProbe.java) は `CompactNumberFormat` の3引数・4引数コンストラクターを使い、空配列、基底の十進書式、負数の接頭辞と接尾辞、引用した数字、複数形、解析位置、不正な書式と null を比較する。アプリから受け取った配列は構築時に解析し、結果を複製間で共有する。アプリの書式はランタイムの永続キャッシュに登録しない。

[ロケール別比較](../tests/compare-compact-locales.sh) は `JAVAWC_REFERENCE_JAVA` に各 JDK の java を指定して `tools/low-load bash tests/compare-compact-locales.sh` で実行する。Java 17 の1,016タグ、21 の1,068タグ、25 の1,157タグで、短縮形、長形式、独自の複数形規則付き書式を各22入力、小数部の最大桁数を0と2にして比較し、427,812件の出力が一致した。負号が単位の後に来るスワヒリ語、10万単位の丸め、JDK のバージョンによって異なる複数形の選択を含む。全書式の全入力に対する互換性や実行速度の測定はこの件数に含めない。

**✅ 完了** [YearMonth](../tests/fixtures/YearMonthProbe.java) の生成、ISO 形式の入出力、月の長さ、月末・指定日への変換、年月の加減算、比較とハッシュ値を OpenJDK 21・25 と比較した。Java 8・11・17 向けの実行結果も OpenJDK 25 と一致した。

**✅ Year・YearMonth・MonthDay の日時操作を比較済み** `bash tests/compare-runtime.sh --year-month` の7件を OpenJDK 8・11・17・21・25 と照合した。年の解析は Java 8・11 の桁数と符号の制約を反映する。[フィールドと書式](../tests/fixtures/PartialFieldsProbe.java)には内部表現の補完日を公開しない。[from・query](../tests/fixtures/PartialQueryProbe.java)、[固定時計と日付の調整](../tests/fixtures/PartialAdjustProbe.java)、[年・年月の加減算と期間計算](../tests/fixtures/PartialArithmeticProbe.java)で、うるう日の補正、未対応単位、桁あふれも確認した。`--date-styles` の9件も各版で一致した。

**✅ 完了** `Duration.parse` の ISO 形式、符号付き各要素、小数秒、`negated`・`abs`・`plus(Duration)`・`minus(Duration)` の基本演算、桁あふれと構文エラーを [比較テスト](../tests/fixtures/DurationArithmeticProbe.java) に追加した。`bash tests/compare-runtime.sh --duration-arithmetic` の3件で OpenJDK 21・25 と一致した。数値範囲外の解析エラーでの原因例外の保持は下記の比較で確認した。

**✅ Instant の時刻差・切り捨て・時間単位を比較済み** `bash tests/compare-runtime.sh --instant-until` で [Instant.until と ChronoUnit.between](../tests/fixtures/InstantUntilProbe.java) を OpenJDK 8・11・17・21・25 と照合した。ミリ秒の境界、マイクロ秒への変換中の桁あふれ、最小・最大時刻、負の時刻の切り捨て、独自単位と OffsetDateTime からの変換を確認した。共有処理を使う Duration.truncatedTo も Java 11・25 で再比較した。

**✅ 暦をまたぐ自然順序と時系列順を比較済み** `bash tests/compare-runtime.sh --chrono-order` で Java 8・11・17・21・25 の OpenJDK と照合した。ChronoLocalDate と ChronoLocalDateTime の timeLineOrder、isBefore、isAfter、isEqual は暦の違いを無視する。同日で暦が異なる場合の compareTo、1 ナノ秒の差、ChronoZonedDateTime の最終比較で独自の Chronology.compareTo が返す値、Comparator の null と不正な型の例外を確認した。

**✅ 独自のゾーン付き日時の加減算・フィールド変更・期間計算を比較済み** `bash tests/compare-runtime.sh --chrono-zone-math` で Java 8・11・17・21・25 の OpenJDK と照合した。[ChronoZoneMathProbe](../tests/fixtures/ChronoZoneMathProbe.java) でパリの夏時間開始・終了時の 23 時間と 25 時間の差、逆方向の until、重複時刻のオフセット維持、INSTANT_SECONDS と OFFSET_SECONDS の変更、独自単位とフィールド、Temporal 経由の呼び出しを確認した。無効な値、null、異なる型や暦を返す処理については例外の型を比較した。

**✅ 独自日時のタイムゾーン変換を比較済み** `bash tests/compare-runtime.sh --chrono-zone` で Java 8・11・17・21・25 の OpenJDK と照合した。atZone、重複時刻の前後の選択、withZoneSameLocal、withZoneSameInstant、Chronology.zonedDateTime の両オーバーロードを確認。パリの夏時間、ロードハウ島の 30 分の欠落、サモアの日付変更、UTC との往復、暦の同一性、瞬間を持たない TemporalAccessor の変換、例外の原因を比較した。

**✅ 独自日時の until を比較済み** `bash tests/compare-runtime.sh --chrono-until` で Java 8・11・17・21・25 の OpenJDK と照合した。開始側の暦による終了日時の変換、日付境界の端数、逆方向の差、オーバーフロー、独自単位と変換失敗を確認した。

**✅ 独自日付と時刻を組み合わせた日時の加減算を比較済み** `bash tests/compare-runtime.sh --chrono-arithmetic` で Java 8・11・17・21・25 の OpenJDK と照合した。IsoChronology を使う独自日付への加算の引数と順序、日付をまたぐ時刻、月末、半日単位、Long.MIN_VALUE の減算、独自の単位とフィールド、Temporal 経由の呼び出し、不正な戻り値の例外を確認した。

**✅ 独自日付の ChronoLocalDate.atTime を比較済み** `bash tests/compare-runtime.sh --chrono-at-time` で Java 8・11・17・21・25 の OpenJDK と照合した。IsoChronology を返すアプリ独自の日付を使い、元の日付と時刻の参照、標準・独自フィールド、うるう年、同値性、ハッシュ値、瞬間への変換、adjustInto、null 引数を確認した。

**✅ ISO 暦の日時 API の動作を比較済み** [公開メソッドの比較](../tests/compare-temporal-behavior.sh) は OpenJDK から LocalDate、LocalTime、LocalDateTime、OffsetTime、OffsetDateTime、ZonedDateTime、ChronoZonedDateTime の宣言を列挙し、各シグネチャに対する呼び出しを生成する。ブリッジはインターフェース経由で呼んだ。Java 8 は513件、11・17・21・25 は各521件、計2,597件で代表入力に対する結果が一致した。例外は型を比較し、固定時計を渡せない `now()` と `now(ZoneId)` は非 null を検査する。非 ISO 暦の比較範囲は[暦と日時の相互変換](#scope-chronology)を参照。

**✅ LocalDate・LocalTime・LocalDateTime の公開メソッドと時計・クエリを比較済み** `bash tests/compare-runtime.sh --local-access` で 3 型が宣言する公開メソッドの名前、引数、戻り値、static と bridge の有無を OpenJDK と照合した。Java 8 は 231 件、11・17・21・25 は各 238 件が一致した。Java 8 の getEra の戻り値、固定時計と独自時計、format、query、LocalDate に対する ChronoLocalDate.atTime、独自の暦型に対する query を確認した。LocalTime・LocalDateTime の ISO 書式化を修正し、午前0時、エポック前のナノ秒、オフセット必須の書式での例外も照合した。

**✅ LocalDate.datesUntil の両形式を比較済み** `bash tests/compare-runtime.sh --dates-until` で Java 11・17・21・25 の OpenJDK と日付列、逆順、月末補正、月と日の複合ステップ、例外、Spliterator の特性を照合した。日単位は算術で、月を含む場合は二分探索で件数を求め、LongStream の各インデックスから日付を遅延生成する。最小日から最大日までの件数と先頭 3 件を確認した。Java 8 でのメソッド不在と他の 4 設定での総称戻り値も確認した。

**✅ ローカル日時とエポック秒の相互変換を比較済み** `bash tests/compare-runtime.sh --local-epoch` で `LocalDate` と `LocalTime` の `ofInstant`、`toEpochSecond` を Java 11・17・21・25 の OpenJDK と比較した。負の秒、日付の上下限、秒単位の時差、サモアの日付変更、範囲外の例外、null の検査順を確認した。Java 8 を含む全 5 設定でリフレクションによるメソッドの公開範囲も一致した。

**✅ 日付とオフセットの合成・日付の開始時刻を比較済み** `bash tests/compare-runtime.sh --local-zone-composition` で `LocalDateTime.atOffset`、`LocalDate.atTime(OffsetTime)`、`LocalDate.atStartOfDay(ZoneId)` を Java 8・11・17・21・25 の OpenJDK と照合した。秒単位のオフセットとナノ秒の保持、深夜の時刻重複、前日から続く時刻の欠落、日付全体の欠落、null 引数を確認した。

**✅ 日時書式の省略可能な区間を比較済み** `bash tests/compare-runtime.sh --optional-date-parts` で角括弧の入れ子、`optionalStart()`、`optionalEnd()`、`appendOptional(...)` を Java 8・11・17・21・25 の OpenJDK と照合した。解析途中で一致しなかった場合の入力位置とフィールドの復元、時刻やゾーンがない場合の出力、閉じ忘れと余分な閉じ括弧の扱いを確認した。

**✅ 日時の独自表示名マップを比較済み** `bash tests/compare-runtime.sh --formatter-text-map` で ChronoField と Map を受け取る DateTimeFormatterBuilder.appendText の動作を Java 8・11・17・21・25 の OpenJDK と照合した。追加後のマップ変更、最長一致、重複名、未登録値、絵文字、負の年、null と走査時の例外を確認した。走査に失敗した場合はビルダーの既存の書式を維持する。

<a id="scope-fields"></a>

**✅ ISO 時代の書式化・解析を比較済み** `bash tests/compare-runtime.sh --era-patterns` で Java 8・11・17・21・25 の OpenJDK と計 10 ケースが一致した。時代記号 G の短縮・完全・最短形式を米英語、日本語、フランス語、ドイツ語で検査した。時代と年の矛盾、年だけの解析、紀元前 1 年のうるう日、LocalDate の上下限を含む。DateTimeFormatterBuilder の appendText では時代・月・曜日の表示や大文字小文字を区別しない解析を確認した。

**✅ 独自の TemporalField の書式化と解析を比較済み** [比較用コード](../tests/fixtures/FormatterCustomFieldProbe.java)（`bash tests/compare-runtime.sh --formatter-custom-fields`）は OpenJDK 8・11・17・21・25 と一致した。appendValue、appendText、appendFraction、書式の合成、同じフィールドの重複と矛盾、任意区間、分数の範囲外を確認した。解析時には未解決の値を Map で独自の resolve に渡し、年月日の追加、STRICT と LENIENT の違い、日付・時刻・ゾーン付き日時の戻り値、ゾーンの競合、解決が進まない場合の例外を照合した。

フィールド本体はゲストの書式ごとに保持し、共有パターンは位置だけを参照する。ビルダー・書式・解析結果に参照欄を各 1 つ追加した。標準フィールドだけの書式では独自フィールド用のリスト・配列・Map を作らない。独自フィールドを含む書式では、呼び出しごとに出力位置と任意区間の開始位置を保持する。書式の順に必要な値だけを取得し、値が欠けた任意区間の残りとエラー後のフィールドを読み飛ばす。入れ子の任意区間での呼び出し順、独自フィールド名を含む桁数・負数・範囲外エラーの文言、負数で桁数も超える場合の判定順が上記 5 版と一致した。

**✅ 時代・暦・月・曜日の表示名を比較済み** `bash tests/compare-runtime.sh --time-display-names` で Java 8・11・17・21・25 の OpenJDK と計 10 ケースが一致した。12 ロケールで Era、IsoChronology、Month、DayOfWeek の表示名を全 6 種の TextStyle で確認した。最短形式での書式化を 6 ロケールで比較し、日本語の 10〜12 月と曜日の解析も確認した。追加の表示名データは [生成用プログラム](../tests/GenerateTimeText.java) で各参照 JDK から取得し、実行時は Rust 側で読み込む。

**✅ ISO 暦の紀元前・西暦の変換を比較済み** `bash tests/compare-runtime.sh --iso-era` で Java 8・11・17・21・25 の OpenJDK と計 9 ケースが一致した。IsoEra の列挙値、Era のフィールド参照と日付調整、getEra、prolepticYear、時代を指定する date と dateYearDay、非 ISO の Era に対する例外を確認した。Java 8 でのみ eras() の要素を置換できることと、Java 11 以降の設定で時代を指定する epochSecond も照合した。

<a id="scope-chronology"></a>

**✅ 独自暦の週番号・週基準年の取得と書式化を比較済み** [ProviderWeekProbe](../tests/fixtures/ProviderWeekProbe.java)（`bash tests/compare-runtime.sh --provider-week`）で 2 月 1 日に始まる 13 か月の暦を使い、米国とフランスの週規則、平年とうるう年、月と年の境界を OpenJDK 8・11・17・21・25 と照合した。各版 60 通りで `WeekFields` の 5 フィールドの値と値域、および `YYYY`・`YY`・`ww`・`W`・`e`・`c` の表示が一致した。週が年境界をまたぐときはアプリ側の暦で隣の年の日付を取得する。年と年内日から解析した結果に対し、日付に委譲する `getLong` と解析結果自身の値域を使う `getFrom`・`rangeRefinedBy` も区別した。

**✅ 独自暦の週指定からの日付復元と週基準年の変更を比較済み** [ProviderWeekResolveProbe](../tests/fixtures/ProviderWeekResolveProbe.java)（`bash tests/compare-runtime.sh --provider-week`）を OpenJDK 8・11・17・21・25 と照合した。米国とフランスの週規則で各版 144 件の週基準年の変更と 84 件の解析を確認した。変更先に第 53 週がなければその年の最終週に合わせる。解析では 8・11・17 と 21・25 の週番号の検査の違い、3 種類の解決方法、月内の週、2 桁の週基準年、日付を確定できない入力の再表示を確認した。独自暦で地域別の週フィールドが入力された場合だけ、解析用配列に値と有無を保持する領域を追加する。

**✅ 独自フィールドによる暦の再解決を比較済み** [ProviderReresolveProbe](../tests/fixtures/ProviderReresolveProbe.java) を同じ 5 版で比較した。独自フィールドが年内日を補う場合や日付・日時・地域付き日時を返す場合、別の暦を返す場合を含む各版 10 件で、`Chronology.resolveDate` の呼び出し順と回数、残るフィールド、解析結果と例外を確認した。

**✅ 独自暦への問い合わせ順を比較済み** [ProviderCallbackProbe](../tests/fixtures/ProviderCallbackProbe.java)（`bash tests/compare-runtime.sh --provider-parse`）で、呼ぶたびに暦種別を変える実装と、2 回目に例外を送出する実装を OpenJDK 8・11・17・21・25 と照合した。元号、月名、曜日、午前・午後の各文字フィールドに到達したときに `getCalendarType()` を呼ぶ。任意部分の取り消しでは入力位置と解析済みフィールドを戻し、すでに実行した呼び出しは繰り返さない。数値やリテラルでの失敗、例外の原因と位置、問い合わせ中に同じフォーマッターで別の入力を解析する場合も確認した。

**✅ 独自暦の元号・月名の表示と解析を比較済み** [ProviderTextProbe](../tests/fixtures/ProviderTextProbe.java)（`bash tests/compare-runtime.sh --provider-parse`）を OpenJDK 8・11・17・21・25 と照合した。日付計算は独自暦に委ねたまま、`Chronology.getCalendarType()` に応じて名前の表を選ぶ。米国英語で西暦、民国暦、タイ仏暦、和暦、イスラム暦、未登録の種類、`null` について、元号番号 0・1・2・5・6 の表示と再解析、短縮形・完全形・狭い形式、同じ文字で始まる月の解析エラー位置を確認した。独自暦が `japanese` を返すときは元号番号をそのまま使い、組み込みの和暦だけ番号を補正する。数値だけの書式では暦種別を問い合わせない。[暦種別が未定義の文字解析](../tests/fixtures/OpenJdkNullCalendarType.java)の原因例外は全版で OpenJDK 21 以降に合わせる。`--provider-eras` では和暦・イスラム暦の元号番号 0 の 3 形式を延べ 4,148 ロケールで照合し、24,888 件が一致した。[生成手順](../tests/generators/README.md#calendar-era-labels)では文字列と索引を共有し、`calendar-labels.bin` の増分は 2,423 バイト。

**✅ 独自暦の日付と日時の書式化を比較済み** [ProviderFormatProbe](../tests/fixtures/ProviderFormatProbe.java)（`bash tests/compare-runtime.sh --provider-parse`）を OpenJDK 8・11・17・21・25 と照合した。13 か月の暦で、解析結果の再書式化、直接生成した日付、時刻や地域を付けた日時、暦の上書きと解除、定義済み ISO 書式、ビルダーによる数値の出力を確認した。日付の各値はアプリ側の暦から取得し、地域の変更では同じ瞬間を保つ。2 桁年の `uu` と `yy` は ISO の 2000 年 1 月 1 日を独自暦に変換し、それぞれ通算年と元号内の年を基準に解釈する。基準日が独自暦の 2543 年・0 年・−43 年に当たる場合について、境界前後の解析と再書式化を確認した。和暦・民国暦・タイ仏暦・ヒジュラ暦では時刻付きでも元号と月名を保持する。

**✅ アプリ側の暦への日付解析の委譲を比較済み** [ProviderParseProbe](../tests/fixtures/ProviderParseProbe.java)（`bash tests/compare-runtime.sh --provider-parse`）を OpenJDK 8・11・17・21・25 と照合した。`DateTimeFormatter.withChronology` で独自暦が指定された場合、日付の検証や時刻の正規化に先立ってアプリ側の `Chronology.resolveDate` にフィールドのマップと `ResolverStyle` を渡す。戻された日付はゲスト側で保持し、時刻とオフセットの計算にはエポック日を使う。13 か月の暦で、年月日の取得、年内通算日、部分日付、ISO 定義済み書式、曜日の矛盾、異なる暦の返却、日をまたぐ時刻、アプリ例外の原因と位置を確認した。暦の種類が `null` のときの[文字列解析の制約](ISSUES_OpenJDK.md#null-calendar-type)も同じ比較に含む。

**✅ 組み込み暦のパターン解析と再書式化を比較済み** [CalendarParseProbe](../tests/fixtures/CalendarParseProbe.java)（`bash tests/compare-runtime.sh --calendar-parse`）を OpenJDK 8・11・17・21・25 と比較した。ISO 暦・和暦・民国暦・タイ仏暦・ヒジュラ暦について 6 ロケールで元号、年月日、月名、年内通算日を照合した。さらに 2 桁年の基準日（各暦での 2000-01-01）、改元、閏日、3 種の解決方法、部分日付、範囲外の値、オフセット付き日時を確認した。解析結果には暦を保持し、`Chronology.from` と各暦のフィールドを参照できる。確定した日付はエポック日を使って `LocalDate` などへ変換し、再書式化では日付・時刻・オフセットと暦の情報をランタイムから一括で取得する。ISO 専用の解析経路は別の暦が指定されたときだけ外す。

**✅ 定義済み日付書式を追加** `BASIC_ISO_DATE`・`ISO_ORDINAL_DATE`・`ISO_WEEK_DATE` を Java から参照可能にした。同じプローブで年末年始の週年とオフセットの有無を比較した。基本形式と通算日形式、`ISO_LOCAL_DATE` では暦を上書きし、対応する暦の日付と ISO の `LocalDate` の両方から書式化した。

**✅ 組み込み暦の週指定を比較済み** [CalendarWeekProbe](../tests/fixtures/CalendarWeekProbe.java) と [ComputedWeekFieldsProbe](../tests/fixtures/ComputedWeekFieldsProbe.java)（`bash tests/compare-runtime.sh --calendar-week`）で OpenJDK 8・11・17・21・25 と照合した。`DateTimeFormatter` の週年（Y）、週年内の週（w）、月内の週（W）、地域別の曜日（e・c）は `WeekFields` と同じ規則を使う。和暦では改元、ヒジュラ暦では既存の月長表から年と月の境界を求める。ISO 暦・民国暦・タイ仏暦も対象。週年の変更では元の暦を維持する。第53週がない年の扱いは 8・11・17 と 21・25 で異なる。区切りなしの週日付については [OpenJDK 8 の制約](ISSUES_OpenJDK.md#week-date-8) を参照。

**✅ 週年と週番号の部分日付を比較済み** [PartialWeekProbe](../tests/fixtures/PartialWeekProbe.java)（`bash tests/compare-runtime.sh --calendar-week`）で組み込み 5 暦を OpenJDK 8・11・17・21・25 と比較した。日付を確定できないときは週年、週年内の週、月内の週を週の開始曜日・最小日数とともに保持する。曜日は ISO 曜日に変換し、別の週規則でも読み出せる。省略可能な曜日、時刻付きの週、ロケール変更、`isSupported`・`getLong`・`get`・`range` と再書式化を照合した。日付が確定した場合も、解析結果の `getLong` とフィールド側の `getFrom` が年末や改元日に異なる値を返し得る点を確認した。

**✅ 未確定の部分日付の再書式化を比較済み** [PartialDateFormatProbe](../tests/fixtures/PartialDateFormatProbe.java)（`bash tests/compare-runtime.sh --partial-date-format`）で OpenJDK 8・11・17・21・25 と照合した。5 暦と 3 種の解決方法で、年月、月日、元号と年、通算日、日時の一部を再書式化した。日付が確定しないときは残ったフィールドを直接参照し、`Year` から `YearOfEra` を補わない。必須項目が欠けた場合の例外、省略可能な部分の巻き戻し、異なる暦の上書きの拒否、数値と月名、独自フィールドとの併用も確認した。秒だけ指定した場合は小数秒をゼロとして扱う。ミリ秒・マイクロ秒・ナノ秒単体と秒を伴う場合の違いも比較した。通常の書式化では解析結果を借用し、Java の独自フィールドを呼び出す経路だけ未確定の値を複製する。

**✅ 暦ごとの日付フィールドの解決を比較済み** [ChronologyResolveProbe](../tests/fixtures/ChronologyResolveProbe.java)（`bash tests/compare-runtime.sh --chronology-resolve`）で OpenJDK 8・11・17・21・25 の各 404 ケースが一致した。`Chronology.resolveDate` は組み込み 5 暦と `AbstractChronology` を継承する独自暦で、入力の `Map` から解決に使う項目を取り除く。エポック日、通算月、元号、年月日、年内通算日、月初・年初起点の週と曜日を `STRICT`・`SMART`・`LENIENT` で検証した。改元年や競合時の優先順位、範囲外の値、算術オーバーフロー、日付を確定できない場合の null、例外の種類とメッセージ、処理後のマップを比較した。具象暦からの呼び出しも共通処理を使う。

**✅ 暦の ID・種類・ロケールによる検索を比較済み** `bash tests/compare-runtime.sh --chronology-lookup` は [ChronologyLookupProbe](../tests/fixtures/ChronologyLookupProbe.java) と [ChronologyProviderProbe](../tests/fixtures/ChronologyProviderProbe.java) を実行する。ISO 暦、和暦、民国暦、タイ仏暦、ヒジュラ暦の `Chronology.of` と `ofLocale`、Unicode の ca 拡張、未知の ID・種類、null、組み込み暦の優先、アプリ側のサービスの再検索を OpenJDK 8・11・17・21・25 と比較した。`of` は別名の `Hijrah` と `islamic` も受け付ける。`ofLocale` は `ca-islamic-umalqura` に対応し、`ca-islamic` は拒否する。`getAvailableChronologies()` は独自プロバイダーを含む変更可能な集合を呼び出しごとに返す。独自暦が `AbstractChronology` を継承した場合に、同一 ID の別インスタンスの比較、等価性、集合の検索、クラスと ID に基づくハッシュ値、文字列表現も確認した。アプリ側のプロバイダー宣言がない場合は検索用の ServiceLoader 呼び出しを生成しない。

**✅ 元号と暦名の共有表を検証済み** `--calendar-eras` で上記 5 版の延べ 4,148 ロケールについて、10 元号と和暦・民国暦・タイ仏暦・ヒジュラ暦の表示名を各 6 スタイルで比較した。ヒジュラ暦の月名 142 組も含めて文字列 2,200 種類を共有し、[索引付きの表](../src/runtime_data/calendar-labels.bin) は 92,583 バイト。従来の元号表（101,814 バイト）から 9,231 バイト削減した。これはデータ単体の差であり、実行ファイル全体の差ではない。生成元と照合し、Java 8 の日付用差分を含む 573,728 項目の一致を確認した。

**✅ ヒジュラ暦の日付と書式を比較済み** `--hijrah-calendar` で [HijrahCalendarProbe](../tests/fixtures/HijrahCalendarProbe.java) と [HijrahFormatProbe](../tests/fixtures/HijrahFormatProbe.java) を OpenJDK 8・11・17・21・25 と比較した。標準の Umm al-Qura 暦について日付生成、固定時計、範囲、閏年、フィールド変更、加減算、期間、[不正な日付の例外](ISSUES_OpenJDK.md)、6 ロケールの元号と月名を確認した。[月長表](../src/runtime_data/hijrah-months.bin) は [生成器](../tests/generators/HijrahMonths.java) の出力が 5 版で一致し、年初までの 354 日基準の累積差と 30 日の月を示す 12 ビットを 301 年分、903 バイトで保持する。[HijrahDaysProbe](../tests/fixtures/HijrahDaysProbe.java)（`--hijrah-days`）でヒジュラ暦 1300～1600 年の全 106,665 日を年内通算日から復元し、エポック日から得た各フィールドの年別集計値を OpenJDK 25 と照合した。

**✅ 和暦の日付と書式を比較済み** `bash tests/compare-runtime.sh --japanese-calendar` で [JapaneseCalendarProbe](../tests/fixtures/JapaneseCalendarProbe.java) と [JapaneseFormatProbe](../tests/fixtures/JapaneseFormatProbe.java) を OpenJDK 8・11・17・21・25 と比較した。JapaneseDate はエポック日を保持し、明治 6 年（1873 年）以降を扱う。大正・昭和・平成・令和の改元前後、元号内の年数と年内通算日、短い元年と最終年、サポート外の週フィールド、期間、地域付き日時、明治 6 年より前の例外を確認した。`DAY_OF_YEAR` の取得は改元日を起点とするが、異なる値を `with` で指定した場合は ISO 年初から計算する。5 ロケールで年・元号・曜日・通算日、暦の上書き、ISO 日付への変換も確認した。さらに [JapaneseDaysProbe](../tests/fixtures/JapaneseDaysProbe.java)（`--japanese-days`）で 1873 年から 2100 年までの全 83,275 日を元号・年・年内通算日から復元し、年別の集計値を OpenJDK 25 と照合した。

**✅ 民国暦とタイ仏暦の日付・日時を比較済み** [ShiftedCalendarProbe](../tests/fixtures/ShiftedCalendarProbe.java)（`bash tests/compare-runtime.sh --shifted-calendars`）で Java 8・11・17・21・25 の OpenJDK と比較した。MinguoDate と ThaiBuddhistDate は LocalDate と同じく日付をエポック日 1 個で保持する。年・元号・通算月とその範囲は暦に応じて変換する。両暦の生成、うるう日、元号の境界、最小・最大日、期間と調整子による加減算、異なる暦の比較、固定時計、地域付き日時を確認した。

**✅ 民国暦とタイ仏暦の書式を比較済み** [ShiftedFormatProbe](../tests/fixtures/ShiftedFormatProbe.java) で英語（米国）・繁体字中国語（台湾）・タイ語・日本語・フランス語の元号、年、曜日、年内通算日、数値フィールド、`withChronology` による上書きを確認した。Java 8 だけは日付の書式と元号単体の表示名が異なるため、共通表の中で日付の差分を別に保持する。ISO 暦で `D`・`DD`・`DDD` の表示と解析、平年の 366 日目の扱いを照合した。Java 8 の `DD` は 2 桁固定、11・17・21・25 は 3 桁も受け付ける。両テストは `--shifted-calendars` で実行し、OpenJDK 5 版と一致した。

**✅ 非 ISO 暦の日付に対する元号の書式化と解析を比較済み** [CalendarEraDateProbe](../tests/fixtures/CalendarEraDateProbe.java)（`bash tests/compare-runtime.sh --era-patterns`）で和暦・民国暦・タイ仏暦・ヒジュラ暦の 10 元号、6 地域、6 種類の `TextStyle` を比較した。日付からの出力と厳密な解析結果が OpenJDK 8・11・17・21・25 の計 1,800 件で一致した。`appendText(ERA, style)` は単独表示用のスタイルも保持し、実行時の暦に応じて既存の元号表を参照する。ISO 暦の単独表示は数値を使う。

**✅ ISO 暦の日時生成とアプリ側の暦への委譲を比較済み** `bash tests/compare-runtime.sh --iso-chronology` で Java 8・11・17・21・25 の OpenJDK と計 19 件の比較が一致した。Chronology.from の ISO へのフォールバック、ChronoZonedDateTime.from から独自暦への委譲、IsoChronology の日付、年内通算日、エポック日、固定時計、地域付き日時、期間、全 ChronoField の範囲を確認した。Java 11 以降の設定では数値引数の epochSecond について、日付の両端、秒単位のオフセット、異常値の検査順と例外メッセージを照合した。[独自暦](../tests/fixtures/ChronologyDispatchProbe.java) で元号と年から通算年に変換する処理を上書きし、`date`・`dateYearDay`・[元号付き epochSecond](../tests/fixtures/ChronologyEpochProbe.java) からの呼び出しを確認した。`localDateTime`、`period` の暦の同一性、`isIsoBased` の有無と既定値も比較した。

**✅ 独自暦の現在日付と表示名を比較済み** 上記の 19 件には [ChronologyDefaultsProbe](../tests/fixtures/ChronologyDefaultsProbe.java) の 5 版での比較を含む。`Chronology.dateNow()` と `dateNow(ZoneId)` はシステム時計を作って `dateNow(Clock)` に委譲し、アプリが上書きしたメソッドの戻り値と例外を保つ。既定の時計付きメソッドでは固定時計から得た `LocalDate` をアプリの `date(TemporalAccessor)` に渡す。表示名は `getCalendarType()` が `roc`・`japanese`・`buddhist`・`islamic-umalqura` のときに組み込み暦の地域別名称を再利用する。未登録の種類、`null`、`iso8601` では独自暦の ID を返す。英語・日本語・フランス語で表示名と引数検査を確認した。

**✅ ChronoZonedDateTime の独自実装を比較済み** `bash tests/compare-runtime.sh --chrono-zoned-defaults` で、ISO 暦を使うアプリ側の実装を Java 8・11・17・21・25 の OpenJDK と比較した。地域、オフセット、暦、精度、日付と時刻の問い合わせ、瞬間の比較、ZonedDateTime への変換、既定の加減算と調整での戻り値の型検査、例外メッセージ、null と例外の伝播を確認した。独自暦の日付からランタイムが生成する `ChronoZonedDateTimeImpl` は `--chrono-zone` で別途検証した。

**✅ 日時の比較順と公開メソッドを照合済み** `bash tests/compare-runtime.sh --zoned-order` で OffsetTime、OffsetDateTime、ZonedDateTime、ChronoZonedDateTime の公開メソッドを OpenJDK と照合した。Java 8 では計 282 件、11・17・21・25 では各 283 件が一致した。ISO 暦での自然順序と瞬間の比較、固定時計、夏時間の切り替え、エポック秒変換を含む計 14 ケースを確認した。

**✅ 日時のフィールド変更・調整・切り捨てを比較済み** `bash tests/compare-runtime.sh --zoned-adjust` で ZonedDateTime、OffsetDateTime、OffsetTime の全 ChronoField に対する with、独自フィールドと調整処理、重複時刻のオフセット変更を照合した。LocalTime と LocalDateTime を含む 5 型の truncatedTo も確認し、Java 8・11・17・21・25 の各 2 ケースが OpenJDK と一致。共通の単位検証を使う Instant と Duration の切り捨ては Java 25 で回帰確認。

**✅ Clock.tick と InstantSource.tick を比較済み** [比較テスト](../tests/compare-tick-clock.sh) で Clock.tick・tickSeconds・tickMinutes は全 5 バージョン、tickMillis は 11 以降、InstantSource.tick は 17 以降の計 12 組を照合。負の時刻、2.5 ミリ秒の刻み、独自 Clock、引数の検査とオーバーフローを確認。1 ミリ秒未満の刻みで millis() を呼ぶと Java 8・11・17・21 では ArithmeticException、25 では元のミリ秒値になる。

**✅ Clock.offset と InstantSource.offset を比較済み** [比較テスト](../tests/compare-offset-clock.sh) で Clock は全 5 バージョン、InstantSource は Java 17・21・25 の計 8 組を照合。負の端数の丸め、夏時間の境界、独自 Clock への委譲、オーバーフロー、ゼロ指定時の同一性を確認した。

**✅** [地域別の遷移履歴](../tests/fixtures/ZoneHistoryProbe.java)、独自の遷移規則、[プロバイダーの明示登録](../tests/fixtures/ZoneProviderProbe.java)を Java 25 で比較した。サービスの自動検出は残作業。

**✅ ZoneRules の標準時と夏時間の代表例を比較済み** [比較テスト](../tests/compare-zone-savings.sh) で Java 8・11・17・21・25 の getStandardOffset、getDaylightSavings、isDaylightSavings を照合した。固定オフセット、ニューヨークの切り替え境界、ロード・ハウ島の 30 分差、ダブリン・カサブランカなどを確認。TZif の近隣の季節遷移から標準時を推定するため、歴史的な制度変更には差が残り得る。

**✅ タイムゾーン付き日時の加減算と重複時刻の選択を比較済み** `bash tests/compare-runtime.sh --zoned-arithmetic` で ZonedDateTime、OffsetDateTime、OffsetTime の全 ChronoUnit による加減算と until、Period と Duration の違い、Long.MIN_VALUE の減算、タイムゾーンと固定オフセットの切り替えを確認。パリの 60 分とロード・ハウ島の 30 分の重複時刻、独自の 15 分単位、ChronoZonedDateTime 経由の呼び出しも含め、Java 8・11・17・21・25 の各 2 ケースが OpenJDK と一致。

**✅ ZonedDateTime の生成とフィールド取得を比較済み** `bash tests/compare-runtime.sh --zoned-from` で from、of、ofStrict、3 引数の ofInstant に対する夏時間の重複・欠落、独自型からの変換、例外の原因を確認。ZonedDateTime、OffsetDateTime、OffsetTime、ZoneOffset の全 ChronoField と独自フィールドの値・範囲・例外、Temporal を実装する 3 型の全 ChronoUnit の対応判定を比較し、Java 8・11・17・21・25 の各 2 ケースが OpenJDK と一致。

**✅ TemporalQueries とタイムゾーンの変換を比較済み** `bash tests/compare-runtime.sh --temporal-queries` で独自の TemporalAccessor に対する暦・精度・地域 ID の問い合わせ、ZoneId.from と ZoneOffset.from、オフセット付き日時の変換失敗時の原因例外、日付と時刻の範囲検査、夏時間終了時の重複時刻を確認した。Java 8・11・17・21・25 の各 3 ケースが OpenJDK と一致。

**✅ 日時インターフェイスの既定メソッドを比較済み** `bash tests/compare-runtime.sh --temporal-defaults` でアプリ独自の Temporal、TemporalField、TemporalUnit を使い、期間の加減算、Long.MIN_VALUE の減算、フィールドの範囲検査、単位の適用可否と再試行回数、例外の伝播、Method.isDefault() を確認。Java 8・11・17・21・25 で OpenJDK と一致。

**✅ 独自の暦で作る期間を比較済み** `bash tests/compare-runtime.sh --chrono-period` で [ChronoPeriodProbe](../tests/fixtures/ChronoPeriodProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。Chronology.period と ChronoPeriod.between が保持する暦、13 か月固定の暦と月数が変わる暦の正規化、日付へ渡す単位と順序、期間の加減算・乗算・符号反転・等価性・ハッシュ値を確認した。暦の不一致、未対応単位、null、整数オーバーフローは例外の型とメッセージも比較した。

**✅ Period と ChronoPeriod の期間演算を比較済み** `bash tests/compare-runtime.sh --period-amount` で、公開メソッドの引数型・総称戻り値型・ブリッジ、独自の TemporalAmount、うるう日・月末の加減算、整数オーバーフローを比較した。Java 8・11・17・21・25 の 3 ケースずつが OpenJDK と一致。

**✅ Instant の公開メソッドとフィールド操作を比較済み** `bash tests/compare-runtime.sh --instant-fields` で [公開メソッドの名前・引数型・戻り値型と実装インターフェースの型引数](../tests/fixtures/InstantInventoryProbe.java) を照合した。公開メソッドは OpenJDK 8・11・17・21 で 46 件、25 で 47 件一致した。[全 ChronoField と独自フィールド](../tests/fixtures/InstantFieldsProbe.java) の参照・変更、Java 8 固有の InstantSeconds の範囲エラー、固定クロック、精度の照会と時刻の反映を全 5 バージョンで確認した。

**✅ Duration の公開メソッドと単位別の演算を比較済み** `bash tests/compare-runtime.sh --duration-shift` で [公開メソッド](../tests/fixtures/DurationInventoryProbe.java) の名前・引数型・戻り値型が OpenJDK 8 で 51 件、11・17 で 60 件、21・25 で 61 件一致した。型引数を含むインターフェースと `getUnits()` の戻り値型も照合した。[加減算](../tests/fixtures/DurationShiftProbe.java)、[TemporalAmount と比較処理](../tests/fixtures/DurationAmountProbe.java)、[Instant の単位指定と独自単位](../tests/fixtures/InstantUnitShiftProbe.java) を全 5 バージョンで確認した。`truncatedTo` は 11 以降、`isPositive` は 21・25 で比較した。公開メソッドの一致は全入力での動作互換を保証しない。

**✅ Duration の乗除算と解析時の原因例外を比較済み** `bash tests/compare-runtime.sh --duration-scale` で [倍率計算と解析](../tests/fixtures/DurationScaleProbe.java) を OpenJDK 8・11・17・21・25 と比較し、[Duration 同士の除算](../tests/fixtures/DurationRatioProbe.java) は 11・17・21・25 と比較した。負の端数の切り捨て方向、ゼロ除算、long の境界、恒等演算と ZERO の同一性、DateTimeParseException の原因とメッセージが一致した。既存の `--duration-arithmetic` 5 件も Java 25 で再確認した。

**✅ 完了** `DateFormat` のファクトリ10種類を追加した。Java 8・11・17・21・25 の各 OpenJDK から日付4種・時刻4種・組み合わせ16種を[生成](../tests/generators/README.md)した。全4,148件のロケール別データで短い日時書式が既存データと一致した。[米・仏・独・日の書式比較](../tests/fixtures/DateStyleProbe.java)と[解析テスト](../tests/fixtures/DateFormatParseProbe.java)は同じ JAR を各バージョンの OpenJDK と javawc-cli で実行し、出力が一致した。

**✅ 完了** `DateTimeFormatter.withLocale` はパターン、ビルダー、定義済み書式のロケールを変更し、元の書式と設定済みのタイムゾーンを維持する。[英・仏・独の書式と解析](../tests/fixtures/FormatterLocaleProbe.java)を Java 8・11・17・21・25 で比較し、各 OpenJDK と一致した。日時書式の軽量テストは `JAVAWC_REFERENCE_JAVA=/path/to/java bash tests/compare-runtime.sh --date-styles` で実行できる。

**✅ 完了** ISO 暦について `DateTimeFormatter.getChronology` と `withChronology`、`IsoChronology.INSTANCE` の共有、暦の識別子とうるう年判定を追加した。[暦の設定・解除と日付からの取得](../tests/fixtures/FormatterChronologyProbe.java)は `LocalDate`、`LocalDateTime`、`ZonedDateTime` も含めて Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 完了** [`Period.parse` の比較](../tests/fixtures/PeriodParseProbe.java)は年・月・週・日、個別と全体の符号、ゼロの共有、構文エラー、数値の範囲超過、週から日への換算時のオーバーフローについて Java 8・11・17・21・25 で出力が一致した。解析失敗時は入力、エラー位置、原因例外の型を比較した。

**✅ 完了** [`Duration.of(long, TemporalUnit)`](../tests/fixtures/DurationOfUnitProbe.java) は `ChronoUnit` 全16種類で負数とゼロを比較し、`long` の上下限でマイクロ秒・ミリ秒の換算と日・半日のオーバーフローを確認した。Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 完了** [オフセット付きの日時解析](../tests/fixtures/OffsetParseProbe.java) に `OffsetDateTime.parse`、`OffsetTime.parse`、`OffsetTime.from` と `ISO_OFFSET_TIME` を追加した。時刻のみの解析で日付が付かないこと、秒単位のオフセット、ビルダーで合成した書式、構文エラーの位置を Java 8・11・17・21・25 で比較し、各 OpenJDK と一致した。

**✅ 完了** [書式を指定する日時解析](../tests/fixtures/LocalParseProbe.java) を `LocalDate`、`LocalTime`、`LocalDateTime`、`Year`、`YearMonth`、`MonthDay` に追加した。日付だけの入力から時刻を取得する際の変換失敗、うるう年でない年の2月29日、書式が null の場合を含め、Java 8・11・17・21・25 の各 OpenJDK と出力が一致した。

**✅ 完了** [`ResolverStyle` の比較](../tests/fixtures/ResolverStyleProbe.java) で `STRICT`、`SMART`、`LENIENT` の列挙、設定の保持、月末・うるう年・月と日の繰り越し、24時と48時65分の解析を検証した。パターン書式と ISO 日付、タイムゾーン指定の日時について Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 完了** [ISO 書式のオフセット有無](../tests/fixtures/OptionalOffsetProbe.java) は `ISO_DATE`、`ISO_TIME`、`ISO_DATE_TIME`、`ISO_OFFSET_DATE` を対象に、ローカル日時、固定オフセット、地域名付きの日時とビルダーによる合成を Java 8・11・17・21・25 で比較し、各 OpenJDK と一致した。

<a id="scope-locale"></a>

**✅ 4 暦の元号と地域別表示名を比較済み** [CalendarEraProbe](../tests/fixtures/CalendarEraProbe.java)（`bash tests/compare-runtime.sh --calendar-eras`）で JapaneseEra、MinguoEra、ThaiBuddhistEra、HijrahEra の定数取得、値域、値からの復元、配列の独立性、例外を比較した。和暦は明治から令和までの 5 定数を通常のクラスとして保持し、他の 3 暦には列挙型の実装を使う。Java 8・11・17・21・25 の延べ 4,148 ロケールで、10 元号と 6 種類の TextStyle の組み合わせ 248,880 件が OpenJDK と一致した。[表示名の生成手順](../tests/generators/README.md#calendar-era-labels) では空文字も保存し、同一の行を版や地域をまたいで共有する。

**時間帯名の収録方法を確認中** [生成と検証の手順](../tests/generators/README.md#time-zone-name-size-experiment) に従い、OpenJDK 8・11・17・21・25 の日時ロケール延べ 4,148 件から地域別の標準時・夏時間・汎用名を抽出した。表示名の辞書と列ごとの差分を共有し、512 文字列ごとに独立して展開できる試作表は 2,304,118 バイト。元データと照合した表示名 14,354,442 件と逆引き 3,307,923 件が一致した。逆引きには時間帯 ID と、時刻の重複時に後のオフセットを選ぶかどうかを含む。例えば米国英語の PST で 2024 年 11 月 3 日 01:30 を解析すると Java 8・11・17 は −07:00、21・25 は −08:00 になる。ランタイムへの組み込みと [アプリの比較](../tests/fixtures/ZoneNameProbe.java) は未実施。[残課題「地域別の日時表現」](#todo-locale)。

**✅ 日中区分の書式化と解析を比較済み** [DayPeriodProbe](../tests/fixtures/DayPeriodProbe.java)（`bash tests/compare-runtime.sh --day-periods`）で Java 17・21・25 の `B`・`BBBB`・`BBBBB` を米国、日本、フランス、ドイツ、中国、エジプト、フィンランド、インドの 8 地域で比較した。真夜中・正午、日付をまたぐ区間、単独解析時の中間時刻、12 時間表記の午前・午後、同名の区間を確認し、米国英語では時刻との矛盾を解決方法別に検査した。Java 8・11 での未対応文字の拒否と引用符内の文字も一致した。

[生成手順](../tests/generators/README.md#day-period-names-and-intervals) に従い、各版の日時ロケールに対応する OpenJDK の規則をまとめた。共有表は 306 行、73,351 バイト。実行時は日中区分を使うときに対象の規則を展開する。表示名が重なる場合は OpenJDK の解析用の対応も保持する。

**✅ 完了** [ロケール別書式の比較](../tests/fixtures/LocalizedStyleProbe.java) で `FormatStyle`、`ofLocalizedDate`、`ofLocalizedTime`、`ofLocalizedDateTime` の両形式、`getLocalizedDateTimePattern` を検証した。米・仏・独・日・フィンランドの全24パターン、日付4種類と時刻の MEDIUM・SHORT の出力、短い日時の再解析は Java 8・11・17・21・25 で一致した。[残課題「地域別の日時表現」](#todo-locale)。

**✅ 完了** [システムモジュールの検索](../tests/fixtures/ModuleFinderProbe.java) に `ModuleFinder.ofSystem()`、`find`、`findAll` を追加した。ブート層の解決結果とは別に対象 JDK の全システムモジュール記述子を使用する。列挙した参照の再検索、`java.base` のパッケージ・所在地と `ModuleReader` による仮想クラスの検索が Java 11・17・21・25 の各 OpenJDK と一致した。

**✅ 比較済み** [`Files.lines` の遅延読み取り](../tests/fixtures/FilesLinesProbe.java) は UTF-8、明示した文字セット、JAR 内の独自デコーダー、空ファイル、混在する改行、欠損ファイル、読み取り時の不正入力を対象とする。[ファイルシステムプロバイダー](../tests/fixtures/FilesLinesCloseProbe.java) で読み取り開始とクローズの回数、複数の終了処理が失敗した場合の抑制例外も確認した。`Files.list` と終了処理を共有する。`bash tests/compare-runtime.sh --files-lines` で Java 8・11・17・21・25 の各 OpenJDK と比較した。

**✅ 完了** [`Files.walk` の比較](../tests/fixtures/FilesWalkProbe.java) は深さ 0・1・無制限、通常ファイル、`FOLLOW_LINKS`、切れたリンク、循環検出、途中終了、負の深さと null オプションを含む。同じ JAR とディレクトリを使い Java 8・11・17・21・25 の各 OpenJDK と Wasmtime の出力が一致した。再現には `bash tests/compare-runtime.sh --files-walk` を使う。

**✅ 比較済み** [`Files.find` の属性検索](../tests/fixtures/FilesFindProbe.java) は `Files.walk` の探索で取得した `BasicFileAttributes` を `BiPredicate` に渡す。深さ制限、条件に一致しないディレクトリ内の検索、リンクの追跡と循環、条件の遅延評価、繰り返しの `hasNext()` と条件内の例外を `bash tests/compare-runtime.sh --files-walk` で比較する。

**✅ 比較済み** [NIO の利用者・グループ検索](../tests/fixtures/PrincipalLookupProbe.java) は `bash tests/compare-runtime.sh --principal-lookup` で OpenJDK 8・11・17・21・25 と照合した。WASI で公開された `/etc/passwd` と `/etc/group`、数値 ID、特殊名、等価性、アプリ独自の検索サービス、リフレクション、Java 25 の `jdk.includeInExceptions=userInfo` を確認した。Java 8 の参照環境では存在しないグループの検索が OS の権限制限を受けたため、そのケースは `IOException` の捕捉まで比較した。ホストの NSS は検索しない。

**✅ 比較済み** [ファイル所有者の属性](../tests/fixtures/FileOwnerProbe.java) と [独自プロバイダー](../tests/fixtures/CustomOwnerProbe.java) は `bash tests/compare-runtime.sh --file-owner` で OpenJDK 8・11・17・21・25 と照合した。`Files.getOwner`・`setOwner`、`FileOwnerAttributeView`、文字列属性 `owner:owner`・`posix:owner`・`unix:owner`・`unix:uid` を接続した。Linux の既定実装では WASI 公開範囲内のファイル記述子を使い、ゲストの利用者名を解決できなければ数値 ID を返す。通常ファイルとリンク切れのシンボリックリンクへの同一所有者の再設定、型不一致やグループ指定などの例外を確認した。

**✅ 比較済み** [POSIX 属性とビュー](../tests/fixtures/PosixViewProbe.java) および [独自プロバイダーの権限操作](../tests/fixtures/CustomPosixProbe.java) は `bash tests/compare-runtime.sh --posix-view` で OpenJDK 8・11・17・21・25 と照合した。Linux の `PosixFileAttributes` は UID・GID・権限・時刻・サイズを同じファイルの状態から取得する。権限変更後も取得済みの属性を保持し、ビューから再取得すると変更が反映される。基本ビュー経由の読み出し、リンク自体の属性、`posix:group`・`unix:group`・`unix:gid`、権限の独立したコピーを確認した。同一 GID への再設定も確認した。

[別 ID への変更試験](../tests/compare-principal-change.sh) は型付きビューと `unix:uid`・`unix:gid` を使い、新規の空ファイルごとに変更結果と属性の再取得を確認する。単一 ID の名前空間で未割り当て ID が拒否される場合は OpenJDK 8・11・17・21・25 と `Invalid argument` まで一致した。通常ユーザーでは所属する別グループへの変更成功と、別 UID への変更拒否時の `Operation not permitted` が OpenJDK 25 と一致した。Linux のユーザー名前空間内に専用の tmpfs を作り、UID・GID 0 から 65534 への変更が許可される場合も OpenJDK 25 と照合した。型付きビューと数値指定の両方で変更に成功し、再取得した所有者とグループが一致した。

**✅ 比較済み** [`Files.walkFileTree` の訪問処理](../tests/fixtures/WalkFileTreeProbe.java) は両オーバーロード、`FileVisitor`、`SimpleFileVisitor`、`FileVisitResult` の全 4 定数を含む。深さ上限、サブツリーと兄弟のスキップ、途中終了、欠損パス、リンク循環、訪問処理が返す null と例外を Java 8・11・17・21・25 で比較した。再現には `bash tests/compare-runtime.sh --walk-file-tree` を使う。

**✅ 完了** [`InputStream.nullInputStream()`](../tests/fixtures/NullInputProbe.java) の独立したインスタンス、EOF、長さ 0 の読み込み、バッファ境界、スキップ、転送、クローズ後の例外を Java 11・17・21・25 の各 OpenJDK と比較し、一致した。

**✅ 完了** [`BeanDescriptor` の比較](../tests/fixtures/BeanDescriptorProbe.java) は Bean クラスとカスタマイザー、ネストしたクラスの名前、文字列表現、`Introspector` のキャッシュ共有と破棄を含む。Java 8・11・17・21・25 の各 OpenJDK と出力が一致した。

**✅ 完了** [`SimpleBeanInfo` の比較](../tests/fixtures/SimpleBeanInfoProbe.java) は `BeanInfo` の既定値、匿名サブクラスでの上書き、`MethodDescriptor` と `ParameterDescriptor` からの情報取得について Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 注釈と文字列正規化を 5 ターゲットで比較済み。** [必須要素が欠落した注釈](../tests/compare-incomplete-annotation.sh) は欠けた要素の参照時に `IncompleteAnnotationException` を送出する。[文字列の正規化](../tests/compare-normalizer.sh) は ICU4X とリリース別の文字情報を使い、正規化対象から単独サロゲートと未割り当て文字を分離する。OpenJDK 25 の出力と Java 8・11・17・21・25 向けの Wasm を比較した。

**✅ Java 標準クラスの追加分を OpenJDK 25 と比較済み。** [java.lang](../tests/fixtures/LangSupportProbe.java) は `Character.Subset`、`System.LoggerFinder` と例外、[java.io](../tests/compare-io-validation.sh) はヘッドレスでの `System.console()`、`ObjectInputValidation` の実行順と失敗後の処理を確認した。[DatagramPacket](../tests/compare-datagram-packet.sh) と [UnixDomainSocketAddress](../tests/compare-unix-domain-address.sh) は値の保持、変更、例外を検証した。UDP や Unix ドメインソケットの実通信はこの比較の対象外。[権限・例外・定数の比較](../tests/fixtures/BeanNetFileProbe.java) には `SecureDirectoryStream` の型とメソッド数を含めた。組み込み WASI ファイルシステムは通常の `DirectoryStream` を返す。

**✅ JavaBeans の注釈を比較済み。** [比較テスト](../tests/compare-bean-annotations.sh) で `@JavaBean` と `@BeanProperty` の既定値、説明、既定プロパティとイベント、列挙定数を OpenJDK 11・17・21・25 と照合した。要素単位の getter・setter と通常のアクセサーの注釈の優先順位、要素型での列挙定数の検証、型が合わない要素の注釈の除外も確認した。

**✅ 注釈文字列だけから参照する定数クラスの解決を OpenJDK 11・25 と比較済み。** 宣言元のパッケージと外側のクラスに同名の定数クラスを置き、短い名前と完全修飾名、継承した getter、要素 getter、型が合わない定数を確認した。子クラスだけに変更リスナーがある場合の継承プロパティの `isBound()` も比較した。

**✅ [ObjectInputStream](../tests/fixtures/ObjectInputStreamProbe.java) の不正なヘッダーと型コードを OpenJDK 25 と比較済み。** `tests/compare-runtime.sh --object-input-stream` で、16 進数の A〜F を含む例外メッセージ、ブロックの途中での EOF、カスタムヘッダーを確認した。

**✅ JAR 内の JavaBeans リソースを OpenJDK 25 と比較済み。** `tests/compare-runtime.sh --bean-factory` で正常・破損・途中で切れた `.ser`、クラスからの再生成、クラス未検出時の I/O 例外の優先、クローズ時の抑制例外と読み込み済みの値の扱いを確認した。

**✅ [BeanInfo.getAdditionalBeanInfo()](../tests/fixtures/BeanAdditionalProbe.java) の基本的な統合を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --bean-additional` で追加プロパティ・メソッド・イベント、主設定の優先、オーバーロードの保持、既定項目の再選択を確認した。

**✅ 同名の記述子の属性統合を OpenJDK 8・11・17・21・25 と比較済み。** 表示名と説明、フラグ、独自属性の優先順位、統合元の属性テーブルとの独立性、書き込みメソッドの引き継ぎ、インデックス付きプロパティとイベントの設定を確認した。

**✅ [通常プロパティのアクセサー競合](../tests/fixtures/BeanAccessorProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --bean-accessors` で型の一致、拡大・縮小、無関係な型、真偽値の読み取り、書き込み専用の記述子など 14 ケースを確認した。

**✅ [インデックス付きプロパティの自動検出](../tests/fixtures/BeanIndexedDiscoveryProbe.java) を OpenJDK 8・25 と比較済み。** `bash tests/compare-runtime.sh --bean-indexed-discovery` で要素単位の読み書き、オーバーロード、配列の要素型との整合、継承と探索の打ち切り、拒否可能な変更、リフレクション経由の呼び出しを確認した。

**✅ [インデックス付きプロパティの統合](../tests/fixtures/BeanIndexedMergeProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --bean-indexed-merge` で配列の要素型の一致・不一致、単独の getter と setter、既存の setter と異なる型の getter に差し替えた際の例外原因など 19 ケースを確認した。

**✅ [明示的な BeanInfo の継承](../tests/fixtures/BeanInheritedProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --bean-inherited` で子・孫への継承、既定項目の再選択、`stopClass`、種類ごとの空配列と `null`、`IGNORE_IMMEDIATE_BEANINFO` と `IGNORE_ALL_BEANINFO` の違いを確認した。

**✅ [Boolean プロパティエディタ](../tests/compare-bean-editor-manager.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 文字列と整数を setValue に渡した場合、getAsText は null を返す。

**✅ [MethodDescriptor.toString()](../tests/fixtures/BeanMethodsProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** メソッドの表示と、引数記述子が未指定、空配列、複数要素で `null` を含む場合の書式を照合した。

**✅ [BeanInfo.getMethodDescriptors()](../tests/fixtures/BeanMethodsProbe.java) の自動探索を OpenJDK 8・11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --bean-methods` で、公開・静的メソッド、オーバーロード、共変戻り値、継承の打ち切り、インターフェイスのデフォルトメソッド、明示的な BeanInfo と配列の再利用を確認した。配列順は比較対象外。

**✅ [EventSetDescriptor.toString()](../tests/fixtures/BeanEventSetProbe.java) の出力を比較済み。** Java 8・25 設定で、フラグ、リスナー型、取得・登録・解除メソッドの表示と未指定項目の省略を OpenJDK 25 と比較した。

**✅ [Beans.instantiate](../tests/fixtures/BeanFactoryProbe.java) の失敗時の動作を OpenJDK 25 と比較済み。** 非公開クラスの拒否、コンストラクタ例外の原因保持、`Error` の伝播、復元値が `null` の場合の再生成を確認した。

**✅ [JavaBeans の固定長引数のオーバーロード](../tests/fixtures/BeansStatementProbe.java) を OpenJDK 8・25 と比較済み。** コンストラクタとメソッドで各引数の型の代入可能性を比較する。ブリッジメソッド、`null`、プリミティブとラッパー、複数の引数で候補が曖昧になる場合を確認した。共通処理を使う [EventHandler](../tests/compare-bean-event-handler.sh) は Java 25 で比較済み。

**✅ [JavaBeans の可変長引数](../tests/fixtures/BeansStatementProbe.java) を OpenJDK 8・25 と比較済み。** 宣言された配列型での検索後に、実引数の数に合わせて末尾の要素型を展開し、候補を比較する。呼び出し時には元の引数を渡す。配列の直接指定、個別の要素、固定引数との競合、プリミティブ型、コンストラクタ、例外型を追加の 16 ケースで確認した。

**✅ [Statement と Expression の文字列表現](../tests/fixtures/BeansStatementProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** ネストした型の名前に `$` を残し、多次元配列では次元ごとに `Array` を付ける。

**✅ [Statement と Expression](../tests/fixtures/BeansStatementProbe.java) のクラス検索と生成を OpenJDK 8・11・17・21・25 と比較済み。** プリミティブ名と配列名の解決、クラス初期化のタイミング、静的 `newInstance` の呼び出し、元のメソッド名の保持、引数エラーを確認した。

**✅ JavaBeans の生成・式評価・永続化の一部を比較済み。** [Beans](../tests/fixtures/BeanFactoryProbe.java) のクラス生成と BeanContext への登録、[IndexedPropertyDescriptor](../tests/compare-bean-indexed-property.sh) のアクセサーと型検査、[Statement と Expression](../tests/fixtures/BeansStatementProbe.java) の呼び出し、[Encoder と PersistenceDelegate](../tests/fixtures/BeansEncoderProbe.java) の自己参照、同一性、setter の反映を確認した。オーバーロード解決の完全な互換性、インデックス付きプロパティの自動検出、XML 形式の永続化は残課題。

**✅ JavaBeans のイベント検出と画像読み込み** [イベントの比較](../tests/fixtures/BeanEventsProbe.java) では公開の登録・解除メソッド、任意のリスナー配列の取得、単一登録の制限、イベントの引数、継承の打ち切りを確認した。イベントセットは初回の問い合わせで検出し、同じ `BeanInfo` 内で再利用する。Java 25 向けの Wasm の出力は OpenJDK 8・11・17・21・25 の期待値と一致した。[画像の比較](../tests/compare-bean-image.sh) では各版向けに変換し、元の JAR を移動した後も PNG と GIF の相対・絶対パス、存在しない画像、テキスト、null の結果が一致した。画像は既存の `ImageIO` で同期的に復号する。Toolkit の遅延読み込みや破損画像の通知は再現していない。

**✅ 完了** [`@ConstructorProperties` の比較](../tests/fixtures/ConstructorPropertiesProbe.java) で注釈の対象・保持期間・文書化、コンストラクターごとの注釈の有無、引数名配列の防御的コピーが Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 比較済み** `--util-descriptions` で [Calendar と Scanner の文字列表現](../tests/fixtures/UtilDescriptionsProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。未確定の日時、変更したタイムゾーン、区切りパターン、ロケール、入力末尾、検索範囲とマッチ状態を確認した。Java SE 25 の `java.util` は型 134 件、メソッド 2,108 件、フィールド 126 件の宣言が一致した。動作互換性の検証は継続する。

**✅ 比較済み** `--calendar-protected` で [Calendar の継承と保護フィールド](../tests/fixtures/CalendarProtectedProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。正規化前の読み取り、時刻計算とフィールド計算の区別、配列の参照保持と複製、派生クラスによる直接の書き込み、独自の Calendar によるオーバーライドと例外を確認した。

**✅ 比較済み** `--calendar-display` で [Calendar の表示名と逆引きマップ](../tests/fixtures/CalendarDisplayProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。グレゴリオ暦・仏暦・和暦、独立形式と狭い形式、マップの独立性、引数検査、Java 8 固有のスタイル値 3 の挙動を確認した。マップの具体クラスと反復順は比較対象外。

**✅ 比較済み** `--calendar-builder` で [Calendar.Builder](../tests/fixtures/CalendarBuilderProbe.java) と [Calendar の日付計算](../tests/fixtures/CalendarProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。フィールドの上書き順、ビルダーの再利用、ISO 週日付、仏暦の年変換、和暦の元号切替、例外型、複製を確認した。和暦と仏暦の年・元号ごとの範囲と演算は引き続き対応する。

**✅ 比較済み** `--locale-display` で [言語と国の表示名](../tests/fixtures/LocaleDisplayNamesProbe.java) と [文字体系・バリアント・複合表示名](../tests/fixtures/LocaleQualifiersProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。Unicode 拡張、ルートロケール、未知の言語、表示用の既定値の変更、null 引数を確認した。

**✅ 比較済み** [PropertiesProbe](../tests/fixtures/PropertiesProbe.java) で `Properties.defaults` の型、保護アクセス、Java 8 と後続の対象版で異なる volatile 修飾子、サブクラスからの再代入を Java 8・11・17・21・25 の OpenJDK と照合した。

**✅ 比較済み** `--simple-zone` で [SimpleTimeZone の夏時間規則](../tests/fixtures/SimpleTimeZoneProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。北半球・南半球の切替直前と直後、30 分の夏時間、壁時計・標準時・UTC の指定、GregorianCalendar の現地時刻変換、複製と既定ゾーン、例外型を確認した。

**✅ 比較済み** `--zone-display` で [TimeZone の表示名](../tests/fixtures/TimeZoneDisplayProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。標準時と夏時間、長い名前と略称、表示用ロケール、独自のタイムゾーン、例外、SHORT・LONG 定数を確認した。各バージョンの表示名データは 25 ロケールを収録。

**✅ 比較済み** `--date-fields` で [Date の旧 API](../tests/fixtures/LegacyDateFieldsProbe.java)、[文字列の解析](../tests/fixtures/LegacyDateParseProbe.java)、[JDBC の日時変換](../tests/fixtures/SqlDateTimeProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。連続した setter と clone、夏時間の欠落・重複時刻、1582 年の改暦、負のエポック時刻、Timestamp のナノ秒を含む。Date のロケール依存の表示は米国英語で比較した。

**✅ 比較済み** `--format-errors` で [Formatter の例外と BigDecimalLayoutForm](../tests/fixtures/FormatExceptionProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。直接生成した例外と書式処理中の例外について、メッセージ、取得値、原因の設定を確認した。

**✅ 比較済み** `--util-constructors` で [コレクションの抽象メソッド、統計クラスのコンストラクタ、例外の原因](../tests/fixtures/UtilConstructorProbe.java) を Java 8・11・17・21・25 で照合した。[原因を受け取る NoSuchElementException](../tests/fixtures/NoSuchElementCauseProbe.java) は Java 17・21・25 で照合した。

**✅ 比較済み** `--map-traversal` で [ハッシュ衝突時の走査とコールバック中の更新](../tests/fixtures/MapTraversalProbe.java)、HashMap・LinkedHashMap・EnumMap を Java 8・11・17・21・25 で照合した。配列拡張前後の衝突順、アクセス順、列挙キーに対応する null 値と未登録の区別を含む。Java 21・25 では SequencedMap の逆順ビュー、Java 25 では `--map-storage` で ConcurrentHashMap と IdentityHashMap も OpenJDK と一致した。HashMap の順序は検証した入力に対する比較結果であり、任意のキーの走査順を保証しない。

**✅ 比較済み** `--vector-bulk` で [Vector の一括操作](../tests/fixtures/VectorBulkProbe.java)、[Vector と Stack](../tests/fixtures/VectorStackProbe.java)、[ArrayList の一括操作](../tests/fixtures/ArrayListBulkProbe.java) と [分割走査](../tests/fixtures/ArrayListSpliteratorProbe.java) を Java 8・11・17・21・25 の OpenJDK と照合した。判定中に例外が発生したときの要素と変更回数、部分リストが共有するモニター、配列の拡張後に分割走査が参照する要素を含む。

**✅ 比較済み** `--abstract-maps` で [AbstractMap の派生クラス](../tests/fixtures/AbstractMapProbe.java)、[抽象コレクション](../tests/fixtures/AbstractCollectionsProbe.java)、[ConcurrentMap の既定メソッド](../tests/fixtures/ConcurrentMapDefaultsProbe.java) を Java 8・11・17・21・25 で照合した。null キーと値、ビュー経由の削除、複製時のビューの独立性、読み取り専用マップの例外を含む。Java 21・25 では [SortedMap の逆順ビューと部分範囲](../tests/fixtures/SortedMapReversedProbe.java) も OpenJDK と一致した。

**✅ 比較済み** `--tree-updates` で [TreeMap の更新と TreeSet の重複挿入](../tests/fixtures/TreeMapUpdateProbe.java) を Java 8・11・17・21・25 で照合した。比較関数の呼び出し回数、null 値、コールバック中の構造変更を含む。Java 11 以降では [HTTP ヘッダーを格納した大文字小文字を区別しないマップ](../tests/fixtures/TreeMapHeaderProbe.java)、Java 21 以降では [先頭・末尾への挿入時の例外](../tests/fixtures/TreeMapSequencedProbe.java) も OpenJDK と一致した。

**✅ 比較済み** `--collection-clone` で [`HashSet`・`LinkedHashSet`・`ArrayList`](../tests/fixtures/CollectionCloneProbe.java) と [`TreeMap`](../tests/fixtures/TreeMapCloneProbe.java) の複製を検証した。具象サブクラスと要素の参照を保ち、元と複製の内部データを分離する。`TreeMap` は比較関数を呼ばずにソート済みエントリーから木を再構築し、ビューのキャッシュを初期化する。

**✅ 比較済み** `--map-clone` の [`HashMap` のコピー比較](../tests/fixtures/HashMapCopyProbe.java) では、コピーコンストラクタ・`clone()`・`putAll` の初期容量による反復順、予約容量の維持、既存テーブルへの追加、空のマップの反復省略を確認した。上記の新規 3 テストは Java 21・25 で各版の OpenJDK と比較した。8・11・17 プロファイルでは Java 8 向け JAR を OpenJDK 25 の出力と照合し、旧版 JVM との直接比較は未実施。

**✅ 完了** [`HashMap.clone()` の比較](../tests/fixtures/HashMapCloneProbe.java) は null キー・値、要素の共有、エントリー・ビューの独立性、`LinkedHashMap` のアクセス順、サブクラスの維持、複製中の削除コールバック抑止を含む。Java 8・11・17・21・25 の各 OpenJDK と一致した。

**✅ 完了** [`CompletableFuture.supplyAsync`・`runAsync`](../tests/fixtures/FutureFactoryProbe.java) は Java 8・11・17・21・25、[`completeAsync` と `defaultExecutor`](../tests/fixtures/FutureAsyncProbe.java) は Java 11・17・21・25 で同一 JAR の出力が OpenJDK と一致した。共通プール、独自 Executor、投入拒否、実行前のキャンセル、例外の伝播を含む。`bash tests/compare-runtime.sh --future-async` で比較できる。

**✅ 実装・比較済み** [`Future.State`、`state()`、`resultNow()`、`exceptionNow()`](../src/wasm/bytecode/concurrent/future_state.rs) を Java 21・25 設定で利用できる。[`FutureStateProbe`](../tests/fixtures/FutureStateProbe.java) は完了前・成功・失敗・キャンセルの4状態、例外の同一性とメッセージ、独自 Future の割り込み後の再試行と割り込み状態の復元、スレッドプールの結果を OpenJDK 21・25 と照合した。[`FutureVersionProbe`](../tests/fixtures/FutureVersionProbe.java) は Java 8 向けの同じ JAR を使い、OpenJDK 17 では API が見えず、25 ではインターフェイスのデフォルトメソッドと具象クラスの実装を区別できることを確認した。`bash tests/compare-runtime.sh --future-version` で個別に実行できる。

**✅ 実装・比較済み** [`CompletableFuture` の期限と遅延投入](../src/wasm/bytecode/concurrent/deadlines.rs) を [Rust の期限キュー](../src/runtime_cli/archive/stages/deadlines.rs) に接続した。単調時計を基準に、HTTP・Servlet の I/O 待機を最も近い期限で再開する。完了・キャンセルした Future のタイマーを解除し、同じ入力を待つ別の処理は維持する。[通常の Future](../tests/fixtures/FutureDeadlineProbe.java) では `orTimeout`、`completeOnTimeout`、`delayedExecutor` の両形式、重複登録、負の遅延、null、例外伝播を検証した。[HTTP 通信](../tests/fixtures/HttpBothProbe.java) では直接の送信結果と派生 Future の期限切れ、代替値、元の通信の継続を比較した。いずれも OpenJDK 11・17・21・25 と一致した。コールバックの実行はストアがイベントを処理する時点になるため、長時間イベントを確認しない処理では遅れ得る。

**✅ 完了** [`TimeUnit` と `ChronoUnit` の相互変換](../tests/fixtures/TimeUnitChronoProbe.java) は Java 11・17・21・25 で全7単位の往復、`Duration.of` との組み合わせ、未対応の単位と null の例外メッセージを OpenJDK と照合した。

**✅ BigInteger の乱数生成と素数判定**　[比較テスト](../tests/fixtures/IntegerPrimeProbe.java) で乱数を受け取るコンストラクター 2 種、probablePrime、isProbablePrime、nextProbablePrime を OpenJDK 8・11・17・21・25 と照合した。最大 1024 ビットまでの生成値、乱数の呼び出し回数と次の出力、例外を確認した。100 ビット以上の生成時の追加判定と、素数判定・次の素数の検索には OpenSSL を使う。確率的な判定結果は OpenJDK と異なる場合がある。

**✅ BigDecimal の MathContext 対応**　[比較テスト](../tests/fixtures/DecimalContextProbe.java) で Java 8・11・17・21・25 のコンストラクター、四則演算、商と余り、符号操作、負の指数を含む累乗、ulp を確認した。精度 0・1・3・9・34 と全 8 丸めモードを組み合わせ、スケール差が 10 億の加減算も比較した。[平方根](../tests/fixtures/DecimalSqrtProbe.java) は Java 11・17・21・25、[BigInteger.parallelMultiply](../tests/fixtures/IntegerParallelProductProbe.java) は Java 21・25 で照合した。乗算は既存の OpenSSL BIGNUM 実装を使用し、並列実行は行わない。再検証は `bash tests/compare-runtime.sh --decimal-context`。

**✅ 完了** [`BigDecimal.pow(int)`](../tests/fixtures/BigDecimalPowProbe.java) は非負の指数での正確なべき乗、スケールの維持、ゼロ乗、指数の範囲外とスケールの限界での挙動が Java 8・11・17・21・25 の OpenJDK と一致した。

**✅ 完了** [定数と恒等ハンドル](../tests/fixtures/MethodHandleProbe.java)、[静的・仮想メソッドの検索と呼び出し](../tests/fixtures/MethodHandleLookupProbe.java) は Java 8・11・17・21・25 で比較した。固定引数の `invokeExact`、`invoke`、`invokeWithArguments(Object...)`、例外伝播を含む。[zero と empty](../tests/fixtures/MethodHandleEmptyProbe.java) は Java 11・17・21・25 で一致した。可変長引数の収集、引数・戻り値の変換、コンストラクターと `ldc` によるハンドル読み込みの実装範囲は第34節を参照。

**✅ 完了** [`String.strip`・`stripLeading`・`stripTrailing`](../tests/fixtures/StringStripProbe.java) は Java 11・17・21・25 の OpenJDK と空白の判定、空文字列の共有、変更時と無変更時の参照を照合した。

<a id="scope-instrument"></a>

**✅ 完了** [`Instrumentation` の宣言と `ClassDefinition`](../tests/fixtures/InstrumentationProbe.java) はメソッド一覧、引数数、可変長指定、宣言例外数、バイト配列の同一性、null 検査が Java 8・11・17・21・25 の OpenJDK と一致した。[動的プロキシへの呼び出し](../tests/fixtures/InstrumentationProxyProbe.java) と例外伝播は Java 25 で一致した。[残課題「Instrumentation」](#todo-instrument)。

**✅ 完了** [`Locale.getAvailableLocales()`](../tests/fixtures/AvailableLocalesProbe.java) は各 JDK の [列挙結果](../tests/generators/AvailableLocales.java) をランタイムに収録した。Java 8・11・17・21・25 でそれぞれ 160・748・1,017・1,069・1,158 件の構成要素と配列の独立性が一致した。Java 21・25 では OpenJDK の再実行で列挙順が変わるため、比較時に並べ替えた。

**✅ 完了** [`CompletableFuture.allOf`](../tests/fixtures/FutureAllProbe.java) は空配列、単独・重複入力、完了順と失敗の優先順位、キャンセル、後続処理、非同期タスクの待機を Java 8・11・17・21・25 の OpenJDK と比較した。入力配列のコピーを使って二つずつ完了を集約する。

**✅ Spring Boot の JAR・WAR で記述子の解決を比較済み** [比較テスト](../tests/compare-boot-descriptors.sh) でアプリ本体と別のライブラリ JAR に型と隠しクラス用リソースを格納した。入れ子型を参照するメソッド記述子の引数を編集してから解決した。元のアーカイブを移動した後の Wasm 実行結果が OpenJDK 17・21・25 の JarLauncher・WarLauncher と全 6 ケースで一致した。

**✅ 数値と文字列の定数を比較済み** [比較テスト](../tests/fixtures/ConstantValuesProbe.java) で Integer・Long・Float・Double・String の `Constable` と `ConstantDesc` を経由した同一性と NaN のビット列を OpenJDK 17・21・25 と照合した。

**✅ TypeDescriptor のインターフェイス呼び出しを実装・比較済み** [比較テスト](../tests/fixtures/TypeDescriptorProbe.java) で `OfField` と `OfMethod` のジェネリック呼び出しを実クラスと記述子の両方で OpenJDK 17・21・25 と照合した。型消去に伴う引数のキャストと不正な空配列の拒否も確認した。

**✅ Wasm モジュール間で MethodType の同一性を維持** [隠しクラスからの受け渡し](../tests/fixtures/CrossImageDescriptorsProbe.java) を OpenJDK 17・21・25 と、[異なるクラスローダーによる同名クラスの定義](../tests/fixtures/MethodTypeFactoryProbe.java) を OpenJDK 25 と照合した。同じストア内の署名キャッシュをクラスの実体に基づいて共有する。隠しクラスの定義と初期化にはコンパイルが必要。初期化後の記述子の参照・解決では呼び出し側の Wasm を再利用し、追加コンパイル時間が 0 ミリ秒であることを検査する。

<a id="scope-descriptors"></a>

**✅ ConstantDescs の公開フィールドを実装・比較済み**　OpenJDK 17 の59件、21・25 の64件を `tests/compare-runtime.sh --constant-descs` で比較した。[基本定数](../tests/fixtures/ConstantDescsProbe.java) は `CD_*` 46件と `DEFAULT_NAME` を含む。21・25 では [MTD_void](../tests/fixtures/ConstantDescs21Probe.java)、`INIT_NAME`、`CLASS_INIT_NAME`、`BSM_CLASS_DATA`、`BSM_CLASS_DATA_AT` も公開する。既存の記述子からメソッド型を組み立てる場合は引数型・戻り値型の参照を維持し、文字列から解析した型は照会時にキャッシュする。

[ブートストラップ定数と動的定数](../tests/fixtures/ConstantBootstrapFieldsProbe.java) は、所有クラス、引数型、戻り値型、表示、反射経由の参照同一性を検証した。`NULL`・`TRUE`・`FALSE` は解決まで記述子として保持し、引数配列は取得ごとに生成する。`null` の Lookup に対する例外と原因も比較した。[ハンドル解決](../tests/fixtures/ConstantBootstrapResolveProbe.java) は `Lookup.findStatic` の検索対象を `ConstantBootstraps` と `MethodHandles` に絞り、全ブートストラップ定数の型と可変長引数の扱い、`primitiveClass` の呼び出しを検証した。ここでの完了範囲は公開フィールドであり、任意の動的定数を生成するファクトリや `DirectMethodHandleDesc.Kind` は含めない。

**✅ 型をロードせずに記述子を生成・編集** [比較テスト](../tests/fixtures/EditDescriptorsProbe.java) でパッケージ名と入れ子型、引数型の挿入・削除・変更、戻り値型の変更、範囲外と不正な型の例外を OpenJDK 17・21・25 と照合した。可変長引数の配列を後から変更した場合、17 では変更を反映し、21・25 では生成時の内容を保持する。21・25 では [List を受け取る生成メソッド](../tests/fixtures/DescriptorListProbe.java) も比較した。

**✅ クラスとメソッド型の記述子を実装・比較済み** [比較テスト](../tests/fixtures/ResolveDescriptorsProbe.java) で OpenJDK 17・21・25 の `describeConstable` と `resolveConstantDesc` を照合した。隠しクラスを含む型は空の Optional を返す。通常の型は初期化せずに解決し、参照先の型がないメソッド記述子では Java 17・21 と 25 で例外を切り替える。

**✅ 完了** Java 25 の [クラスファイル要素の走査](../tests/fixtures/ClassElementsProbe.java) はクラス、フィールド、メソッドの列挙順、アクセスフラグ、内部クラス、署名、ソース名、コード長と型記述子を OpenJDK と比較した。[ClassDesc と MethodTypeDesc の照会](../tests/fixtures/SymbolicDescriptorProbe.java) は Java 17・21・25 で比較した。

**✅ 完了** [宣言アノテーションの読み取り](../tests/fixtures/ClassAnnotationsProbe.java) はクラス、フィールド、メソッドの可視・不可視属性から値を取得する。全プリミティブ型、文字列、クラス参照、列挙定数、入れ子、空配列の出力を `bash tests/compare-runtime.sh --class-elements` で OpenJDK 25 と比較した。型使用箇所のアノテーションはこの比較に含まない。

**✅ 完了** [属性の検索](../tests/fixtures/ClassElementsProbe.java) は `Attributes` の標準マッパーを共有し、クラス、フィールド、メソッドの `findAttribute` と `findAttributes` に対応した。Java 25 で属性の有無、同一性、一覧の変更禁止、null 引数の例外を比較した。独自マッパーによるクラスファイルの読み書きは対象外。

**✅ 完了** [仮引数のアノテーションと既定値](../tests/fixtures/ClassAnnotationsProbe.java) は可視・不可視の注釈について、注釈のない引数を含む順序と個数を維持する。文字列、クラス、列挙定数、整数配列、入れ子の注釈配列を既定値に持つ注釈型を読み、OpenJDK 25 と比較した。

**✅ 完了** [Constable と ConstantDesc の型判定](../tests/fixtures/ConstableReleaseProbe.java) は Java 8・11 の型の不在と Java 17・21・25 の文字列、ラッパー、列挙定数、Class、MethodType、Object への `isInstance` の結果を各 OpenJDK と比較した。`bash tests/compare-runtime.sh --constable` で再検証できる。

**✅ 完了** 同一 Wasm インスタンス内の合成メソッド呼び出しでは、引数と戻り値を他のインスタンスから転送されたオブジェクトとして登録しないようにした。`annotationType()` が返すクラスから宣言メソッドとメタアノテーションを列挙し、既定値の取得と反射呼び出しを行う[比較テスト](../tests/fixtures/MetaAnnotationProbe.java)は OpenJDK 8・25 と一致した。`bash tests/compare-runtime.sh --meta-annotations` で再現できる。

**✅ 直接メソッドハンドルのメタデータ検索を定数時間に変更。** アダプター番号で参照種別とメンバー ID を引ける表を生成し、初回参照時に WasmGC 配列を作る。リンク時は直近の宣言クラスとメンバー種別の組について宣言一覧を再利用し、名前と記述子で二分探索する。OpenJDK 21・25 と `--handle-constant`、`--reveal-direct`、`--reflect-handles`、[`--special-pages`](../tests/fixtures/SpecialPagesProbe.java) で比較済み。最後のケースでは 3 クラスから各 600 メソッドを検索し、宣言元と呼び出し結果を検証した。`nested-scan --measure-wasm` では関数数は 327,067 のまま、最大関数本体は 1,265,364 B から 324,614 B、Wasm 全体は 163,907,387 B から 162,021,123 B に縮小した。変更後の Spring Boot の AOT 実行時間と最大 RSS は未計測。

**✅ CDI の型情報を作る Wasm 関数を分割し、WAR で比較済み。** [比較スクリプト](../tests/compare-servlet-cdi-manager-type.sh) の `--pages` で 128 クラスを逆順に 2 回取得した。依存型欠落時の例外と通常の型取得も Weld と照合した。`bash tests/compare-spring.sh nested-scan --measure-wasm` で同じ Spring Boot 配備物から生成した最大関数本体は 7,093,517 B から 1,265,364 B に縮小した。関数数は 326,467 から 327,067 に増え、Wasm 全体は 163,907,387 B となった。分割後の Spring Boot の AOT 実行時間と最大 RSS は未計測。

**✅ Spring Boot の複数ライブラリにまたがる走査を OpenJDK 25 と比較済み。** [nested-scan](../tests/compare-spring.sh) は `BOOT-INF/lib` 内の別々の JAR に実装クラスと依存先を配置し、コンストラクター注入、相対リソース参照、未注釈クラスの除外を検査する。Wasm 生成後、入力 JAR と展開ディレクトリを移動してから実行した。CDI の関数分割前は Wasm 163,884,756 B、最大の関数本体は 7,093,517 B。ビルドと比較をまとめた低負荷実行の最大 RSS は 13,256,836 KiB。

**✅ 完了** [Spring のパッケージ走査](../tests/fixtures/boot/ScanProbe.java) は `AnnotationConfigApplicationContext("example.scan")` で fat JAR の `BOOT-INF/classes` にある二つの `@Component` を検出した。コンストラクター注入、Bean 数、注釈のないクラスの除外を確認した。同じ JAR で OpenJDK 25 と javawc-cli／Wasmtime の出力が `hello scan`、`1`、`true` で一致した。再現には `bash tests/compare-spring.sh scan` を使う。

**✅ 完了** [Spring のアノテーションによる依存性注入](../tests/fixtures/boot/InjectionProbe.java) を `AnnotationConfigApplicationContext` で比較した。`@Configuration(proxyBeanMethods = false)` と `@Component` を明示的に登録し、同じ型の二つの `@Bean` を `@Qualifier` で区別した。コンストラクターと `@Autowired` フィールドへの注入、再取得時の同一性について、同じ fat JAR を使った OpenJDK 25 と Wasmtime の出力が `hello spring`、`true` で一致した。`bash tests/compare-spring.sh injection` で再検証できる。パッケージ走査と設定クラスのプロキシ生成はこのテストの対象外。

**✅ 完了** [Spring Context の比較用アプリ](../tests/fixtures/boot/ContextProbe.java) は `GenericApplicationContext` で Bean を登録し、`refresh()` 後に型で検索してからコンテキストを閉じる。同じ fat JAR を OpenJDK 25 で実行し、javawc-cli で生成した単一の Wasm を Wasmtime で実行した。両方が正常終了し、標準出力は `hello` で一致した。再現には Spring Framework 7.1.0、Spring Boot Loader Tools 4.2.0、Commons Logging 1.4.0、Micrometer 1.18.0 を Maven ローカルリポジトリに用意し、`bash tests/compare-spring.sh context` を使う。

**✅ 完了** `ClassLoader.defineClass` で定義したクラスのフィールドの検索・列挙と基本的な読み書きを実装した。`Field` は定義ローダーを含めて宣言元と型を識別し、通常のバイトコードが使う WasmGC のインスタンスフィールドと静的フィールドにアクセスする。公開フィールドとアクセス制限を解除したフィールドについて、継承、プリミティブの拡大変換、参照型の検査、静的フィールドの初期化と失敗を Java 8・11・17・21・25 の OpenJDK と照合した。[コード生成](../src/wasm/bytecode/reflection/defined/fields.rs) · [比較用フィクスチャ](../tests/fixtures/DefinedFieldProbe.java)

**✅ 完了** `ClassLoader.defineClass` で定義したクラスの `Field` から、ジェネリック型、宣言注釈、型使用注釈を取得できる。最初の照会で該当する属性を宣言元のローダーに従ってリンクし、型変数、境界、繰り返し注釈を返す。別ローダーの同名型は区別され、欠落したジェネリック型は `TypeNotPresentException` を送出する。Java 8・11・17・21・25 の OpenJDK と、これらの結果および照会時にクラスを初期化しないことを照合した。比較用 JAR では `DefinedFieldMetadataBody.class` と `DefinedFieldMetadataToken.class` をルートの対応する `.bin` に移し、`DefinedFieldMetadataMissing.class` を除く。[比較用フィクスチャ](../tests/fixtures/DefinedFieldMetadataProbe.java) · [Java Field](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Field.html)

**✅ 完了** 実行時に定義した record は `Class.isRecord()` が真になり、`setAccessible(true)` の後もコンポーネントの `final` フィールドへの書き込みに `IllegalAccessException` を返す。Java 17・21・25 で確認した。[record の比較用フィクスチャ](../tests/fixtures/DefinedRecordFieldProbe.java)

**✅ 完了** 別の Wasm から呼べるようにクラス情報へ登録したラムダの本体は、登録だけでは必須のリンク対象にならない。Java 21・25 で未使用のクラス初期化処理に任意の依存がある場合も、動的なクラス検索と別のラムダの実行が OpenJDK と一致した。依存を実際に呼び出す版では未対応 API の検出を維持する。[比較用アプリ](../tests/fixtures/OptionalLambdaRegistrationProbe.java) · [再検証手順 `bash tests/compare-runtime.sh --metadata`](../tests/compare-runtime.sh)

**✅ 完了** 未実装の標準型を要素に持つレコードのメタデータを収集する際に、その型の解決エラーを要素の問い合わせ時まで保留する。Java 21・25 で `MethodTypeDesc` を含むレコードのロードと `isRecord()`、同居する別のレコードの要素取得を OpenJDK と照合した。`MethodTypeDesc` の現在の対応範囲は[記述子の比較](../tests/fixtures/ResolveDescriptorsProbe.java)を参照。[比較用アプリ](../tests/fixtures/RecordLinkageProbe.java)

**✅ 完了** `Class.getRecordComponents()` は、実行時に定義したレコードと隠しレコードのコンポーネントを宣言順に返す。宣言元のローダーで型、ジェネリック署名、宣言注釈、型使用注釈を解決する。`getAccessor()` が返す `Method` は呼び出し元のアクセス権を検査して、実際のアクセサーを実行する。Java 17・21・25 の OpenJDK と、繰り返し注釈、同名型を定義する別ローダー、メタデータ照会時の初期化、欠落する配列要素型の例外を照合した。後から `findClass()` がその型を読み込めるようになった場合の再照会も確認した。比較用 JAR では `DefinedRecordComponent` で始まる `Token`、`Body`、`Hidden`、`Empty`、`Unavailable`、`Missing` の `.class` を同名の `.bin` に移す。[比較用フィクスチャ](../tests/fixtures/DefinedRecordComponentProbe.java) · [Java RecordComponent](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/RecordComponent.html)

**✅ 完了** `Lookup.defineClass` で名前付きモジュールに追加したクラスのフィールドに、コンパイル時に解決した公開・開放規則を適用する。Wasm に格納した設定をランタイムが読み取り、`Field.canAccess` とアクセス検査、`trySetAccessible`／`setAccessible` の可否を判定する。閉じたパッケージ、開放されたパッケージ、同一モジュール内からのアクセスを、Java 25 の OpenJDK と生成 Wasm の単独実行で照合した。[比較用フィクスチャ](../tests/fixtures/dynamic-field-module/DefinedFieldModuleAccessProbe.java)

**✅ 完了** 動的フィールドの `canAccess` と読み書きは、パッケージ名と定義ローダーで実行時パッケージを比較する。別パッケージのサブクラスから `protected` のインスタンスフィールドへアクセスするときは、レシーバーの型も確認する。Wasm イメージ間で `Field` とプリミティブ型の `Class` を共有する。Java 11・17・21・25 で、別ローダー、親子間の `Field` の受け渡し、`int.class` の参照同一性とアクセス検査を OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/DefinedFieldAccessProbe.java)

**✅ 完了** `Class.getNestHost`、`getNestMembers`、`isNestmateOf` は、アーカイブ内と実行時定義のクラスのネスト属性を定義ローダーに従って解決する。ホストとメンバーの両方の宣言を照合し、ネスト照会はクラスを初期化しない。非公開フィールドのリフレクションと VarHandle のアクセス判定で同じ解決結果を使う。メンバーが欠けたときの Java 11 と Java 17 以降の違いを含め、Java 11・17・21・25 の OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/DynamicNestProbe.java) · [Java 11 の Class](https://docs.oracle.com/en/java/javase/11/docs/api/java.base/java/lang/Class.html#getNestMembers()) · [Java 25 の Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getNestMembers())

比較用 JAR では `DefinedFieldParent.class` と `DefinedFieldModule.class` を同名の `.bin` に、`DefinedFieldRecord.class` を `record.bin` に改名し、JAR のルートへ格納する。各フィクスチャの `Probe` クラスとその内部クラスは通常どおり格納する。

アクセス判定の比較用 JAR では `DynamicFieldAccessTarget.class`、`DynamicFieldAccessPeer.class`、`DynamicFieldAccessChild.class` を同名の `.bin` に改名し、JAR のルートへ格納する。

名前付きモジュールの比較では `dynamic-field-module` の `module-info.java` とパッケージ内の型を別の JAR にまとめる。`ClosedMember.class` と `OpenMember.class` は `closed-member.bin` と `open-member.bin` としてその JAR のルートへ格納する。`Probe` の JAR を起動するときは、名前付きモジュールの JAR を `--module-path` に渡し、`--add-modules fieldaccess.fixture` を指定する。

ネストの比較用 JAR では `DynamicNestFixture` とその内部クラスの `.class` を同名の `.bin` に改名し、JAR のルートへ格納する。

**✅ 完了** [Lookup.in](../tests/fixtures/LookupInProbe.java) は検索元のクラスを変更し、対象の可視性、クラスローダー、パッケージ、外側のクラス、モジュール間の移動に応じてアクセス権を制限する。Java 8・11・17・21・25 の比較は `bash tests/compare-runtime.sh --lookup-in`。Java 11・17・21・25 で [dropLookupMode](../tests/fixtures/LookupDropProbe.java) による権限の削除、無効な引数、同じモードを再度削除したときの同一性、別のクラスに移動した後のメソッド呼び出しを `bash tests/compare-runtime.sh --lookup-drop` で照合した。

**✅ 完了** `MethodHandles.Lookup.findClass` は検索元のクラスローダーで初期化せずに型を取得する。`accessClass` は配列の要素型までアクセスを確認し、`ensureInitialized` はアクセス確認後に親クラスとデフォルトメソッドを持つインターフェイスを含めて初期化する。Java 8・11・17・21・25 でメソッドの有無、ジェネリック型と宣言例外を、各メソッドが存在するバージョンで実行結果を照合した。再検証は `bash tests/compare-runtime.sh --lookup-class`。[クラス検索](../tests/fixtures/LookupClassProbe.java) · [初期化](../tests/fixtures/LookupInitializationProbe.java) · [宣言](../tests/fixtures/LookupClassDeclarationProbe.java)

**隠しメンバークラスの検査**　Java 17 以降の `Class.getSimpleName()` で宣言元を解決するのは、隠しクラスとメンバークラスの両方に該当する場合だけ。通常のアプリでその可能性を除外できる場合は、参照先のクラスローダー処理も生成しない。追加解析はクラスパス上のクラスが 1〜128 個の場合に限定した。分割出力、動的定義、メソッドハンドルやリフレクションによる呼び出しの可能性、クラスの読み取り失敗がある場合は検査を残す。[隠しクラスの比較](../tests/fixtures/HiddenClassProbe.java) では最適化前後で Wasm がバイト単位で一致した。OpenJDK 17 とも、宣言元の不整合に対する例外、ネスト内外のアクセス制御、クラスと配列の型同一性を含む出力が一致した。

**✅ 完了** `MethodHandles.Lookup.defineHiddenClass` は定義ごとに固有の型を作り、クラスローダーの名前検索から隠す。`NESTMATE` は Lookup のネストを使い、`STRONG` は定義ローダーの生存中にクラスを保持する。Java 17・21・25 の OpenJDK と Wasmtime で、初期化のタイミング、同じバイト列から作った型の同一性、名前検索、ネストの非公開メンバーへのアクセス、自己参照と配列を照合した。比較用 JAR は `hiddencheck/HiddenClassProbe$Body.class` を通常どおり収録し、同じバイト列をルートの `hidden-body.bin` にも格納する。[比較用フィクスチャ](../tests/fixtures/HiddenClassProbe.java) · [Lookup の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandles.Lookup.html#defineHiddenClass(byte%5B%5D,boolean,java.lang.invoke.MethodHandles.Lookup.ClassOption...))

**✅ 完了** `Lookup.defineHiddenClassWithClassData` は渡されたオブジェクトをクラスの生存期間中保持する。`MethodHandles.classData` と `classDataAt` の `ORIGINAL` 検査、取得時の初期化、プリミティブ型の拡張変換を実装した。`classDataAt` の `List.get` は、データを渡した Wasm インスタンスで実行する。Java 17・21・25 の OpenJDK と Wasmtime で、参照同一性、直接呼び出しと `CONSTANT_Dynamic` からの呼び出し、定数のキャッシュを照合した。[比較用フィクスチャ](../tests/fixtures/HiddenClassDataProbe.java) · [MethodHandles の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandles.html#classData(java.lang.invoke.MethodHandles.Lookup,java.lang.String,java.lang.Class))

比較用 JAR のルートには、`hiddencheck/HiddenClassDataProbe$Body.class` と同じバイト列を `hidden-data-body.bin` として格納する。`GenerateHiddenClassDataConstants.java` を Java 25 で実行してクラスファイルを生成し、`hidden-data-constants.bin` として同梱する。

**✅ 完了** 隠しクラスの `this_class` が指す定数は隠しクラス自身を表し、メソッド・コンストラクター・フィールドの署名に現れる元の名前は定義ローダーで通常クラスとして解決する。Java 17・21・25 の OpenJDK と Wasmtime で、リフレクションによる型取得と呼び出し、通常クラスが見つからないときの例外、互換性のない戻り値を拒否する検証、隠しクラス自身を使うクラス定数・配列生成・例外捕捉を照合した。[比較用フィクスチャ](../tests/fixtures/HiddenClassSignatureProbe.java) · [隠しクラスの定義規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandles.Lookup.html#defineHiddenClass(byte%5B%5D,boolean,java.lang.invoke.MethodHandles.Lookup.ClassOption...))

署名の比較用 JAR では `HiddenClassSignatureProbe$Body.class`、`HiddenClassSignatureProbe$InvalidReturn.class`、`HiddenClassSignatureProbe$HiddenException.class` をそれぞれ `body.bin`、`invalid.bin`、`throwable.bin` としてルートにも格納する。`HiddenClassSignatureProbe$MissingNominal.class` は `missing.bin` としてルートにだけ格納する。

**✅ 完了** `Class.descriptorString` を実装し、`MethodType` のディスクリプタ生成と共有する。隠しクラスとその配列の型では、パッケージ区切りを `/` に、隠しクラス固有の接尾辞の区切りを `.` にする。通常の参照型、プリミティブ型、配列を含めて Java 17・21・25 の OpenJDK と Wasmtime で照合した。[比較用フィクスチャ](../tests/fixtures/HiddenClassSignatureProbe.java) · [Class.descriptorString の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#descriptorString())

**✅ 完了** 同一の Wasmtime ストア内で、配備物と実行時定義クラスの間をリフレクション、フィールドアクセス、クラスデータ経由で渡る参照に、作成元の Java クラスを保持する。`getClass`、`instanceof`、`checkcast`、`Class.cast`、`Class.isAssignableFrom` は、そのクラスのスーパークラス・インターフェース・配列要素型を使う。同名でも定義ローダーが異なるクラスを区別する。Java 17・21・25 の OpenJDK と Wasmtime で照合した。比較用 JAR には `CrossImageTypeProbe$Body.class` と `CrossImageTypeProbe$Payload.class` を通常どおり収録し、同じバイト列をルートの `image-types.bin` と `image-payload.bin` にも格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageTypeProbe.java) · [JVM のクラス同一性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3)

**✅ 完了** 同一の Wasmtime ストア内で、配備物と実行時定義クラスが共有する組み込みオブジェクトに、組み込みクラスごとの共通 WasmGC 型を使う。受け取り側で仮想呼び出しを行うときは、登録済みの実クラスに対応するメソッドを遅延コンパイルし、元の参照をそのまま渡す。隠しクラスと配備物の双方向で、`ArrayList` と `LinkedList` の操作、`Object.toString()` のオーバーライド選択、Java 例外の捕捉を Java 17・21・25 の OpenJDK と照合した。比較用 JAR には `CrossImageVirtualProbe$Body.class` を通常どおり収録し、同じバイト列をルートの `image-virtual.bin` にも格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageVirtualProbe.java) · [JVM のメソッド選択](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.6)

**✅ 完了** 同一の Wasmtime ストア内で、組み込みクラスとインターフェース、およびその配列の `Class` ミラーを Wasm インスタンス間で共有する。共有識別子はメタデータの参照時に、そのインスタンスの型番号に変換する。参照配列の WasmGC 型は要素クラスの同一性も使って区別する。Java 17・21・25 の OpenJDK と、JAR 本体と隠しクラスの双方向の参照同一性、配列の要素型、リフレクションによるインターフェースとメソッドの検索を照合した。比較用 JAR には `CrossImageClassIdentityProbe$Body.class` を通常どおり収録し、同じバイト列をルートの `image-class.bin` にも格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageClassIdentityProbe.java) · [JVM のクラス同一性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3)

**✅ 完了** 同一の Wasmtime ストア内で、別インスタンスから渡されたアプリ定義オブジェクトに対する組み込み型の仮想メソッドを、実際のレシーバ型で選択する。オーバーライドやインターフェースの既定メソッドへの呼び出しを遅延コンパイルし、受け取った参照と既存のクラス状態を使う。Java 17・21・25 の OpenJDK と、`List`・`AbstractList`・`Object` 経由の呼び出し、既定メソッド、アプリの静的フィールド、Java 例外、JAR 本体への逆方向の呼び出しを照合した。Java 8・11 では `ClassLoader.defineClass` で定義した `IntSupplier` を比較した。比較用 JAR には `DefinedBuiltinDispatchProbe$Body.class` を通常どおり収録し、同じバイト列をルートの `dispatch-body.bin` にも格納する。[比較用フィクスチャ](../tests/fixtures/DefinedBuiltinDispatchProbe.java) · [JVM のメソッド選択](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.6)

**✅ 完了** 同一の Wasmtime ストアにリンクした Wasm インスタンス間で、`System.in`・`System.out`・`System.err`、`Locale` の既定値とカテゴリ別既定値、`Charset.defaultCharset()` を共有する。標準入出力はそれぞれ初期化済みかを保持し、`null` への差し替えも共有する。差し替えたストリームと標準フィルターの接続先には、作成元の Java クラスを保持する。共有登録後も、標準ストリームとフィルター、バイト配列の入出力で実行時の型がローカルの型と一致すれば、その場でメソッドを呼び出す。[`System.in`・`out`・`err` の差し替えと独自の書き込み処理](../tests/fixtures/StandardStreamBufferProbe.java) と [JUL エラー出力](../tests/fixtures/JulErrorManagerProbe.java) を `tests/compare-runtime.sh --standard-streams` にまとめ、5バージョンで出力の一致を確認した。`Locale` と `StandardCharsets` の定数も共有する。Java 8・11・17・21・25 の OpenJDK と双方向の差し替え、読み書き、定数の参照同一性を照合し、共有状態を使う Servlet コンポーネントも HTTP で確認した。比較用 JAR では `SharedBuiltinStateProbe$Body.class` をルートの `state-body.bin` にも格納する。Java 8・11 の比較では `ClassLoader.defineClass` で準備する。[比較用フィクスチャ](../tests/fixtures/SharedBuiltinStateProbe.java) · [Java の System](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html)

<a id="stream-aot-size"></a>
**標準入出力の共有テストと AOT サイズ**　Java 25 向けの開発ビルドで、同一の `SharedBuiltinStateProbe` の JAR（`$Body.class` を `state-body.bin` に移動）を比較した。アプリ本体と動的クラスの両方で、共有ストリームの組み込み型が一致すればローカルで呼び出す。この段階では Wasm が 36,767,304 バイト、実行中に観測した大型 AOT ファイル4件だけで 1,142,331,736 バイトだった。

**固定名のリフレクション検索**　動的クラスの継承元を列挙するコールバックでも、呼び出し元が登録したメンバー名と型の範囲を使う。組み込み CDI リテラルの内部検索は注釈型に限定し、アプリ側の派生クラスがある場合は対象を広げる。両方を適用すると Wasm は 3,228,908 バイト（約 91% 減）。空のキャッシュから実行して生成された AOT ファイルは6件、合計 98,872,368 バイト。`tests/compare-defined-lookup.sh` で継承したメンバー、宣言したメンバー、オーバーロード、存在しないメソッド、標準入出力の双方向の変更、`null`、ロケールの出力が OpenJDK 17・21・25 と一致した。AOT ファイルの件数は前後で集計範囲が異なる。ディスク使用量の比較であり、常駐メモリや第43節の共有関数単体の効果とは区別する。[第43節の配備全体の計測](#scope-aot) では全ファイルを比較した。

**✅ 完了** 同一の Wasmtime ストア内で、配備物と実行時定義クラスがラムダを双方向に受け渡し、標準およびアプリ定義の関数型インターフェースから呼び出せる。レシーバーの Java の型を確認して作成元の Wasm 関数を呼び、捕捉した値、作成元クラスの静的状態、戻り値、Java 例外を保持する。Java 25 では隠しクラスと戻り値型が異なるブリッジを照合した。Java 8・11・17・21 では `ClassLoader.defineClass` で定義したクラスとの双方向の呼び出しを OpenJDK と照合した。比較用 JAR には `CrossImageLambdaProbe$Body.class` をルートの `lambda-body.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageLambdaProbe.java) · [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

**✅ 完了** Wasm インスタンス間で受け渡したラムダが継承する既定メソッドを、実クラスのインターフェース階層から選び、作成元で実行する。サブインターフェースのオーバーライド、`Interface.super`、交差型に含まれる追加インターフェース、標準の `Function.andThen` を Java 8・11・17・21・25 の OpenJDK と照合した。Java 25 では隠しクラスとの受け渡し、インターフェースを更新した場合の `AbstractMethodError` と `IncompatibleClassChangeError`、未呼び出しの既定メソッドだけが使う依存クラスの欠落も照合した。比較用 JAR では `CrossImageLambdaDefaultProbe$Body.class` をルートの `lambda-default.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageLambdaDefaultProbe.java) · [JVM のメソッド選択](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.6)

**✅ 完了** 同一の Wasmtime ストアで、単一または空のインターフェース列から生成した動的プロキシを Wasm インスタンス間で受け渡せる。インターフェースのメソッドと `equals`・`hashCode`・`toString` を作成元の `InvocationHandler` に転送する。ハンドラーを取得して直接呼び出すときも作成元で実行する。ハンドラーに渡す `Method` は宣言元とシグネチャを保持し、プロキシの `Class` から直接実装するインターフェースを取得できる。システムとプラットフォームのクラスローダーはストア内で共有する。Java 8・11・17・21・25 の OpenJDK と双方向の転送、ハンドラーの参照同一性、検査例外のラップを照合した。Java 25 では隠しクラスも使った。比較用 JAR では `CrossImageProxyProbe$Body.class` をルートの `proxy-body.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyProbe.java) · [Java Proxy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html)

**✅ 完了** コンパイル時に判明した順序付きのインターフェース列から複数インターフェースのプロキシを生成する。同じ Wasm インスタンスと定義ローダーでは同じ列の `Class` を再利用し、逆順の列には別のクラスを使う。重複するメソッドは先に指定されたインターフェースから `Method` を選ぶ。共変の戻り値ごとに呼び出し口を生成し、同じ呼び出し口の検査例外は各宣言が許可する型に絞る。Java 8・11・17・21・25 の OpenJDK と、宣言元、検査例外、クラスの同一性、非公開インターフェースのパッケージ、および無効な列の扱いを照合した。Java 25 ではブートストラップ・プラットフォーム・システムローダーの区別と、別の Wasm インスタンスに渡したプロキシでインターフェースの順序とハンドラーが保持されることも確認した。[比較用フィクスチャ](../tests/fixtures/MultiProxyProbe.java) · [Java Proxy の重複メソッド](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html#methods-duplicated-in-multiple-proxy-interfaces)

**✅ 完了** 同一の Wasmtime ストアで、同じ定義ローダーと同じ順序のインターフェース列から別々の Wasm インスタンスが生成したプロキシの `Class` を共有する。プロキシの呼び出しは作成元のハンドラーに届き、リフレクションで各インスタンスにリンクされたプロキシのメソッドを検索できる。Java 8・11・17・21・25 の OpenJDK と、`Class` の参照同一性、メソッド検索、インスタンス間の受け渡し、順序や定義ローダーが異なる場合を照合した。Java 25 では生成順を入れ替えた場合と隠しクラスも確認した。比較用 JAR では `CrossImageProxyClassProbe$Body.class` をルートの `proxy-class.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyClassProbe.java) · [Java Proxy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html)

**✅ 完了** プロキシが `InvocationHandler` に渡す `Method` は、同一の Wasmtime ストアにある別の Wasm インスタンスでも `invoke` できる。呼び出し元のクラスでアクセス権を判定し、実際のレシーバー型から呼び先を選ぶ。実行時にリンクしたコードが JAR 側のクラスを呼ぶ場合は、そのクラスとインターフェースを遅延リンクする。Java 8・11・17・21・25 の OpenJDK と、双方向の呼び出し、オーバーロード、引数の拡大変換、例外のラップ、アクセス制御を照合した。Java 25 では隠しクラスでも確認した。比較用 JAR では `CrossImageProxyMethodProbe$Body.class` をルートの `proxy-method.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyMethodProbe.java) · [Java Method.invoke](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))

**✅ 完了** JAR 内で宣言されたメソッドをリフレクションで取得し、その `Method` を同一の Wasmtime ストアにある別の Wasm インスタンスから `invoke` できる。作成元から宣言クラスと戻り値型まで含むシグネチャを取得し、実際の呼び出し元のアクセス権を確認する。実行時定義クラスがリンク済みの JAR 内クラスを検索するときは、そのクラスの型番号を現在の Wasm インスタンスに合わせて変換する。Java 8・11・17・21・25 の OpenJDK と、双方向の呼び出し、静的状態の共有、継承とブリッジ、引数変換、例外、アクセス制御を照合した。Java 25 では隠しクラスでも確認した。比較用 JAR では `CrossImageReflectiveMethodBody.class` をルートの `reflect-method.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodProbe.java) · [動的定義側](../tests/fixtures/CrossImageReflectiveMethodBody.java) · [Java Method.invoke](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))

**✅ 完了** 同一の Wasmtime ストア内で、別の Wasm インスタンスに渡した `Method` から、宣言クラス、名前、戻り値型、引数型、引数名、宣言された例外、修飾子、文字列表現を取得できる。作成元がメタデータを読み出し、`Member`・`Executable`・`Object` 経由でも同じ結果を返す。`Method.equals` は宣言クラス、名前、引数型、戻り値型を比較し、戻り値型が異なるブリッジメソッドを区別する。Java 8・11・17・21・25 の OpenJDK と、引数型の配列を変更した場合や、`hashCode` を含む比較の結果を照合した。Java 25 では隠しクラスとの受け渡しと、静的メソッドの `accessFlags` および `isDefault` も確認した。比較用のクラスは `javac -parameters` でコンパイルする。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodProbe.java) · [Java Method](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html)

**✅ 比較済み** Java 21・25 で `LinkedHashSet` は `SequencedSet` を実装し、先頭・末尾への追加、移動、取得、削除と逆順ビューを提供する。[順序付きセットの比較](../tests/fixtures/LinkedHashSetSequenceProbe.java) は `--linked-set-sequence` で実行できる。元のセットとビューの変更共有、二重反転時の同一性、サブクラスの呼び出し、配列化、イテレーターからの削除、空のときの例外、`Collections.newSequencedSetFromMap` の操作を OpenJDK と比較した。

**✅ 比較済み** [コレクションの型情報](../src/runtime_data/collection-signatures.tsv) をコンパイラ・仮想クラス・リフレクションで共有する。`--collection-signatures` で Java 8・11・17・21・25 の OpenJDK と同じ JAR を実行し、[型変数と継承関係、代表的な引数と戻り値の型](../tests/fixtures/CollectionSignatureProbe.java) を比較した。Java 8 の `Optional.flatMap` の境界と Java 21 以降の順序付きコレクションの継承関係を区別する。登録した型情報と型消去後の親クラス・直接インターフェイスの一致も単体テストで確認した。

**✅ 完了** 同一の Wasmtime ストア内で転送した `Method` から、戻り値・引数・例外のジェネリック型、型変数の宣言元と境界、宣言注釈・引数注釈・型使用注釈、および注釈要素の既定値を取得できる。型引数に付いた繰り返し注釈も含めて、受け取り側から注釈要素を呼び出せる。作成元の Wasm インスタンスが照会に応答し、`Executable`・`AnnotatedElement` 経由でも型や注釈を返す。Java 8・11・17・21・25 の OpenJDK と各バージョンの `toGenericString()` を含む出力を照合し、Java 25 では隠しクラスからの照会も確認した。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodBody.java) · [Java Method](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html) · [Java AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

**✅ 完了** アーカイブ内のメソッドやコンストラクターから取得した `Parameter` を同一の Wasmtime ストア内の別インスタンスに渡し、ジェネリック型、宣言注釈、型使用注釈を照会できる。作成元は繰り返し注釈を展開し、個別の注釈要素は受け取り側でも呼び出せる。`Parameter.equals` は宣言元のメソッドまたはコンストラクターと引数位置を比較する。Java 8・11・17・21・25 の OpenJDK と、双方向の受け渡し、オーバーロードの区別、注釈配列への書き込み、`final` の可変長引数の `toString()` を照合した。Java 25 では隠しクラス経由でも確認した。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodBody.java) · [Java Parameter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Parameter.html)

**✅ 完了** `ClassLoader.defineClass` で定義したメソッドとコンストラクターから、引数のジェネリック型と注釈、型変数と境界、戻り値と宣言例外の型、宣言注釈を取得できる。実行時に定義した注釈型では、`Method.getDefaultValue()` で要素の既定値を取得できる。メタデータは必要になったときに宣言元のローダーで解決する。型変数が返す宣言元の `Method` はそのまま呼び出せる。Java 8・11・17・21・25 の OpenJDK と、繰り返し注釈、別ローダーの同名型、`TypeNotPresentException`、照会と呼び出しでの初期化のタイミングを照合した。比較用 JAR では `DefinedExecutableMetadataBody.class`、`DefinedExecutableMetadataToken.class`、`DefinedExecutableMetadataDefault.class` を対応する `.bin` に移し、`DefinedExecutableMetadataMissing.class` を除く。[比較用フィクスチャ](../tests/fixtures/DefinedExecutableMetadataProbe.java) · [Java Executable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html)

**✅ 完了** 実行時に定義したメソッド・コンストラクターのリフレクション呼び出しでは、実際の呼び出し元でアクセス権を判定する。Java 25 の OpenJDK と、隠しクラスの型変数から得た `Method` の呼び出し、同じ実行時パッケージからのコンストラクター呼び出し、`private` のアクセス拒否と `setAccessible(true)` による解除を照合した。比較用 JAR では `DefinedHiddenExecutableMetadataBody.class` を `hidden-executable.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/DefinedHiddenExecutableMetadataProbe.java)

**✅ 完了** `ClassLoader.defineClass` で定義したクラスとインターフェースから、`getGenericSuperclass()`、`getGenericInterfaces()`、`getTypeParameters()`、`getAnnotatedSuperclass()`、`getAnnotatedInterfaces()` を照会できる。定義元のローダーで親型と型変数を解決し、宣言元には同じ `Class` を返す。Java 8・11・17・21・25 の OpenJDK と、型引数と境界の注釈、別ローダーの同名型、型が見つからない場合の例外、初期化のタイミングを照合した。Java 25 では隠しクラスの親型と型変数も確認した。比較用 JAR では `DefinedClassGenericMetadata` で始まる `Token`、`Base`、`Interface`、`Child`、`Unavailable` の `.class` を同名の `.bin` に移し、`DefinedClassGenericMetadataMissing.class` を除く。[比較用フィクスチャ](../tests/fixtures/DefinedClassGenericMetadataProbe.java) · [Java Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getGenericSuperclass())

**✅ 完了** 実行時に定義したクラスの宣言注釈を `Class` と `AnnotatedElement` から列挙・検索できる。繰り返し注釈を宣言元で展開し、`@Inherited` の対象はスーパークラスから取得する。別の Wasm がアーカイブ内の宣言を照会した場合は、宣言元の Wasm が保持する注釈を返す。Java 8・11・17・21・25 の OpenJDK と、同名の注釈型を定義した別ローダー、配列のコピー、注釈の参照同一性、初期化前の照会を比較した。Java 25 では隠しクラスでも照合した。比較用 JAR では `DefinedClassAnnotation` で始まる `Flag`、`Parent`、`Child`、`Quiet`、`Implementation` の `.class` を同名の `.bin` に移し、隠しクラスの比較では `DefinedHiddenClassAnnotationBody.class` を `class-annotations.bin` として格納する。[定義ローダーの比較](../tests/fixtures/DefinedClassAnnotationProbe.java) · [隠しクラスの比較](../tests/fixtures/DefinedHiddenClassAnnotationProbe.java) · [Java AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

**✅ 完了** `Class.getDeclaredClasses()` と `Class.getClasses()` は、アーカイブ内のクラスと実行時に定義したクラスのメンバー型を、定義元のローダーで初期化せずに解決する。`getClasses()` はスーパークラスをたどって公開メンバー型を集める。Java 8・11・17・21・25 の OpenJDK と、ローダーごとの型の同一性、別の Wasm インスタンスからの照会、返却配列の独立性、欠落した型の `NoClassDefFoundError` と原因例外の有無を照合した。Java 17・21・25 では隠しクラスも照合した。組み込み型の列挙は実装済みの型定義を対象とし、`Map.Entry` を確認した。比較用 JAR では `MemberClass` で始まる `.class` を同名の `.bin` に移す。隠しクラスの比較では `HiddenMemberClassesBody.class` を `hidden-member-classes.bin` に移す。[通常クラスの比較](../tests/fixtures/DeclaredMemberClassesProbe.java) · [隠しクラスの比較](../tests/fixtures/HiddenMemberClassesProbe.java) · [Java Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getDeclaredClasses())

**✅ 完了** メンバー型の列挙で起きた `LinkageError` は、初回に元の例外を送出し、同じ定数プール項目を再照会したときは例外型とメッセージを使って新しい例外を作る。Java 17・21・25 では直接の原因も作り直す。再生成にはブートストラップローダーで解決できる型とそのコンストラクターを使う。Java 8・11・17・21・25 の OpenJDK と、例外の同一性、原因の有無、欠落したコンストラクター、アプリ専用の例外型、再試行できる一時的なエラーを照合した。比較用 JAR では `MemberClassLinkageBody` で始まる `.class` を同名の `.bin` に移す。[比較用フィクスチャ](../tests/fixtures/MemberClassLinkageErrorProbe.java) · [JVM のシンボル解決仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.3)

**✅ 完了** メンバー型の列挙と `ldc`・`ldc_w` は、同じクラス定数を使うと解決結果を共有する。実行時定義クラスでは、定義元のローダーでクラスリテラルを必要時に解決する。解決状態は宣言元クラスと定数プール番号で管理するので、同じ型名を持つ別の定数と配列型の定数は個別に解決できる。静的に確定する通常のアーカイブ参照は直接リンクする。Java 8・11・17・21・25 の OpenJDK と、初回に照会する順序、配列型の成功と失敗、例外とミラーの同一性を照合した。Java 25 では同名の別定数を `ldc_w` で照会し、通常 JAR・WAR・Spring Boot 形式の JAR からの実行も比較した。[比較用フィクスチャ](../tests/fixtures/MemberClassLinkageErrorProbe.java) · [JVM のシンボル解決仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.3)

**✅ 完了** `checkcast`・`instanceof`・`anewarray`・`multianewarray` は、リフレクションやクラスリテラルと同じ定数プール項目を参照すると解決状態を共有する。キャストと型判定は `null` で型解決を行わない。配列命令は型を解決してから長さを検査する。Java 8 では `NegativeArraySizeException.getMessage()` が `null` を返し、Java 11 以降では最初の負の長さを文字列として返す。実行時に解決した配列は、解決した `Class` に従って割り当てる。静的にリンクできる型には直接の割り当てを使う。Java 8・11・17・21・25 の OpenJDK と、失敗の共有、`null`、部分的に割り当てた多次元配列、配列要素型の初期化、負の長さのメッセージを照合した。Java 25 では通常 JAR・WAR・Spring Boot 形式の JAR と CLI が出力した Wasm でも比較した。比較用 JAR では `SymbolicTypeInstructionsBody` で始まる `.class` を同名の `.bin` に移す。[比較用フィクスチャ](../tests/fixtures/SymbolicTypeInstructionsProbe.java) · [JVM 命令仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.checkcast)

**✅ 完了** コンパイル時にクラスのレイアウトを確定できなかった `new` では、ロードの失敗を同じ定数プール項目を使う命令と共有する。クラスはアーカイブに存在し、その親クラスが見つからない場合は、親クラスの名前とローダーが返す原因例外を保持する。Java 8・11・25 の OpenJDK と、対象型と親クラスのそれぞれが欠落した場合を照合した。[欠落型の比較](../tests/fixtures/OptionalArrayResolutionProbe.java)

**✅ 完了** コンパイル時にレイアウトが見つからない型も、実行時に定義できれば `new` で割り当てられる。同じクラス定数を使う命令と解決状態を共有し、対象クラスの Wasm インスタンスでクラスの初期化と WasmGC オブジェクトの割り当てを行う。引数を評価した後、`invokespecial` は割り当て済みのオブジェクトと引数をコンストラクターに渡す。コンストラクターの照合結果は呼び出し元クラスと定数プール番号ごとに再利用する。別のインスタンスからも同じオブジェクトの型とフィールドをリフレクションで観測できる。独自ローダーは Java 8・11・17・21・25、`Lookup.defineClass` は Java 11・17・21・25 の OpenJDK と照合した。Java 25 では通常 JAR、WAR、入れ子のライブラリを含む Spring Boot 形式の JAR と、CLI が出力した Wasm でも比較した。比較用の JAR では `LateObjectAllocationTarget.class` を同名の `.bin` に移し、独自ローダーの場合は `LateObjectAllocationBody.class` も同様に移す。[独自ローダーの比較](../tests/fixtures/LateObjectAllocationProbe.java) · [`Lookup.defineClass` の比較](../tests/fixtures/LateObjectAllocationAotProbe.java) · [評価順序の仕様](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.4)

**✅ 完了** 実行時に解決するコンストラクターの引数型にも、呼び出し元と宣言元の定義ローダー間で JVM の型制約を適用する。Java 25 の OpenJDK と、引数の同じバイナリ名を別々のローダーが定義した場合のクラス初期化と、繰り返し呼び出した場合の `LinkageError` を照合した。比較用 JAR では `ConstructorConstraint` で始まるクラスの拡張子を `.bin` に変える。[比較用フィクスチャ](../tests/fixtures/LateConstructorConstraintProbe.java) · [JVM のローダー間の型制約](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3.4)

**✅ 完了** コンパイル時にレイアウトが見つからないアプリケーション型でも、実行時に解決したフィールドを `getfield`・`putfield`・`getstatic`・`putstatic` で読み書きできる。宣言元の探索ではクラス自身、直接実装するインターフェース、スーパークラスの順に調べる。解決はフィールド参照の定数プール番号ごとに記録し、型の解決状態は同じクラス定数を使うクラスリテラルと共有する。フィールド命令とリフレクションで同じ格納先を使い、静的フィールドでは宣言元を初期化する。静的フィールドだけを参照する場合は、アクセサと初期化に必要なコードを生成する。Java 8・25 の独自ローダー、Java 11・17・21・25 の `Lookup.defineClass`、Java 25 のアーカイブ内に残したスーパークラスを OpenJDK と照合した。Java 25 の通常 JAR・WAR・Spring Boot 形式の JAR と CLI が出力した Wasm でも比較した。比較用 JAR では `LateFieldTarget.class`・`LateFieldInterface.class`・`LateFieldParent.class` を同名の `.bin` に移し、独自のローダーでは `LateFieldOperations.class` も移す。[比較用フィクスチャ](../tests/fixtures/LateFieldAccessProbe.java) · [フィールド参照解決の仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.3.2)

**✅ 完了** 実行時に解決したフィールドの参照型に、呼び出し元と宣言元の定義ローダー間の型制約を適用する。静的フィールドの命令は、静的・インスタンスの不一致と書き込み権限を検査し、宣言元を初期化してから型制約を課す。Java 25 の OpenJDK と、別のローダーが同じバイナリ名の型を定義したときの初期化と、繰り返しのアクセスで送出される `LinkageError` を照合した。比較用 JAR では `FieldConstraintCaller`・`FieldConstraintTarget`・`FieldConstraintValue` の拡張子を `.bin` に変える。[比較用フィクスチャ](../tests/fixtures/FieldConstraintProbe.java) · [OpenJDK 25 のフィールド解決](https://github.com/openjdk/jdk/blob/jdk-25-ga/src/hotspot/share/interpreter/linkResolver.cpp#L984-L995)

**✅ 完了** コンパイル時に見つからないアプリケーション型を実行時に解決し、`invokestatic`・`invokevirtual`・`invokeinterface` で呼び出せる。参照先のクラス定数はクラスリテラルなどと共有する。呼び出し元のアクセス権を検査し、レシーバーの実際の型からオーバーライドや既定メソッドを選ぶ。静的メソッドは引数の評価とローダー間の型制約の検査を経てから、宣言元を初期化して呼び出す。選んだ本体への呼び出しをコンパイルし、同じ定数プール項目・命令・レシーバー型で再利用する。Java 8・25 の独自ローダーと Java 11・17・21・25 の `Lookup.defineClass` を OpenJDK と照合した。Java 25 の通常 JAR・WAR・Spring Boot 形式の JAR と CLI が出力した Wasm でも比較した。比較用 JAR では `LateInvocationInterface`・`LateInvocationMore`・`LateInvocationParent`・`LateInvocationTarget`・`LateInvocationChild` の拡張子を `.bin` に変える。独自ローダーでは `LateInvocationOperations.class` も移す。[比較用フィクスチャ](../tests/fixtures/LateInvocationProbe.java) · [JVM のメソッド解決](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.3.3) · [JVM のメソッド選択](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.6)

**✅ 完了** アーカイブのコンパイル時に参照型の継承関係が分からない場合は、該当クラスの実行時リンクでバイトコードの型を検証する。Java 25 の OpenJDK と、後から定義したサブクラスの戻り値を受け取れることと、必要な継承を欠くクラスに差し替えたときの `VerifyError` を照合した。比較用 JAR では `InvocationVerificationBase.class` と `InvocationVerificationChild.class` を同名の `.bin` に移す。[比較用フィクスチャ](../tests/fixtures/LateInvocationVerificationProbe.java) · [JVM の検証仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.1)

**✅ 完了** 実行時の呼び出しで別の Wasm インスタンスから Java 例外を受け取るときは、そのオブジェクトと実際の例外型を保持する。Java 25 の OpenJDK と、`NoSuchMethodError` を指定したハンドラー、呼び出し先で生成した例外の型とメッセージ、引数として渡して再送出した例外の参照同一性を照合した。[比較用フィクスチャ](../tests/fixtures/LateInvocationProbe.java)

**✅ プロキシの事前生成候補を絞り込み** 同一基本ブロックで新規配列をクラスリテラルで埋め、直後に `Proxy.getProxyClass` または `Proxy.newProxyInstance` に渡す場合はその並びを事前生成する。実行時まで配列の内容が確定しない場合、共有ランタイムではアプリ内の単一インターフェース候補を残し、組み込み型は必要時に生成する。[比較テスト](../tests/compare-proxy-factory-scope.sh) で順序、同一性、空配列、不正な引数、配列の要素を非公開型や組み込み型に差し替えた場合の呼び出しを検証する。

**✅ 完了** 実行時に定義したインターフェースでも、`Proxy.newProxyInstance` と `Proxy.getProxyClass` が WasmGC のプロキシクラスを生成する。組み込みインターフェースも同じ列に含められる。定義ローダーとインターフェースの順序が等しければ `Class` を再利用する。通常の `invokeinterface` 命令から生成元のハンドラーを呼び出し、重複するメソッドの宣言元、`Object` のメソッド、宣言済みの検査例外の参照同一性、宣言外の検査例外のラップを保つ。Java 11・17・21・25 の `Lookup.defineClass` と Java 8・25 の独自ローダーを OpenJDK と照合した。Java 25 では通常 JAR・WAR・入れ子のライブラリを含む Spring Boot 形式の JAR・CLI が出力した Wasm を使った。比較用 JAR では `LateProxyLeft.class` と `LateProxyRight.class` を同名の `.bin` に移し、独自ローダーの場合は `LateProxyOperations.class` も移す。[独自ローダーの比較](../tests/fixtures/LateProxyProbe.java) · [`Lookup.defineClass` の比較](../tests/fixtures/LateProxyAotProbe.java) · [Java Proxy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html)

**✅ 動的プロキシの型の可視性と戻り値の互換性**　[比較テスト](../tests/compare-proxy-errors.sh) の [別ローダーを使うケース](../tests/fixtures/ProxySignatureVisibilityProbe.java) を OpenJDK 11・17・21・25 と照合した。インターフェースを参照できても、メソッドの引数型や戻り値型が指定ローダーから別の `Class` として見える場合は、例外に型名とローダー名を含める。ローダーの識別値は実際のオブジェクトと照合してから比較用に置換する。非公開インターフェースの定義ローダーが異なる場合は別のメッセージを返す。戻り値型の衝突では、引数の配列型、プリミティブ型の宣言順、互換性のある上位型を除いた候補の順序を照合した。`Number` と `Integer` だけの組み合わせは許可する。

**✅ 完了** 公開プロキシのモジュールを対象 Java バージョンに合わせて決める。Java 17・21・25 では定義ローダーごとに名前付きの動的モジュールを共有し、インターフェースのパッケージの公開状態に応じてプロキシを公開パッケージか非公開パッケージに置く。Java 11 では全インターフェースが公開済みなら無名モジュールを使う。名前付きの動的モジュールに対し、インターフェースとシグネチャ型のモジュールを読めるようにし、必要なパッケージをその動的モジュールに限定公開する。`Module.getDescriptor` は宣言上のパッケージと公開情報を返す。事前生成と実行時生成について、モジュールの同一性、`canRead`、`isExported`、`isOpen`、記述子を Java 11・17・21・25 の OpenJDK と照合した。Java 25 は CLI が出力した Wasm でも照合し、Java 8 の事前生成経路も確認した。比較では `ProxyModuleProbe` をアプリ JAR に、残りのクラスを `proxy.fixture` モジュールの JAR に格納する。その JAR を `--module-path` に渡し、`--add-modules proxy.fixture` を指定する。[比較用フィクスチャ](../tests/fixtures/proxy-module/ProxyModuleProbe.java) · [OpenJDK 11 のモジュール選択](https://github.com/openjdk/jdk11u/blob/master/src/java.base/share/classes/java/lang/reflect/Proxy.java) · [Java SE 25 Proxy のモジュール所属](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html#membership)

**✅ 完了** Java 11・17・21・25 では、非公開インターフェースのランタイムパッケージと定義ローダーを照合し、他のインターフェースのモジュールに対する読み取り権限とパッケージの公開を検査する。Java 17・21・25 は受理したプロキシのパッケージを `java.base` に限定開放する。配備物のローダーを別の Wasm インスタンスへ渡した後も、元の配備物からクラスを検索し、名前付きモジュールの読み取り権限を照会できる。4 バージョンの OpenJDK と、事前生成と実行時生成の受理・拒否、限定公開、ネストした型を照合した。[非公開インターフェースの比較](../tests/compare-private-proxy-modules.sh) で、OpenJDK 11・17・21・25 の通常設定と `--add-reads` 指定の計 8 組を CLI が出力した Wasm と照合した。アクセスを拒否した場合は、生成先モジュールと指定順で最初にアクセスできないインターフェースの名前を例外に含める。拒否時はパッケージを開放しない。旧 Wasm が使う真偽値版のアクセス検査も維持する。比較では `owner`、`peer`、`unreadable` を別々の JAR にする。`LateLocal.class` は同じパッケージ内で拡張子を `.bin` に変え、`proxy-config.json` は `META-INF/native-image/fixture/` に置く。`proxy.owner` を起動し、他の JAR を `--module-path` に、`proxy.unreadable` を `--add-modules` に指定する。[比較用フィクスチャ](../tests/fixtures/private-proxy-modules/owner/OwnerProbe.java) · [Java SE 25 Proxy の制約](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html#restrictions)

**✅ 完了** Java 8 では、JVM から公開型として見える `protected` なネスト型を別ローダーのプロキシで実装できる。実行時のアクセス権を欠くパッケージ非公開型を別ローダーで実装すると `IllegalAccessError` を送出する。プロキシの修飾子と別ローダーの結果を OpenJDK 8 と照合した。[比較用フィクスチャ](../tests/fixtures/LegacyProxyAccessProbe.java) · [OpenJDK 8 のプロキシ生成](https://github.com/openjdk/jdk8u/blob/master/jdk/src/share/classes/java/lang/reflect/Proxy.java)

**✅ 完了** `InvocationHandler.invokeDefault` は、プロキシが実装するインターフェースに宣言されたデフォルトメソッドと、上書きされずに継承されたデフォルトメソッドの本体を直接呼び出す。本体からの仮想呼び出しは通常のプロキシ呼び出しとしてハンドラーへ届く。呼び出し元のアクセス権、引数の個数と型を検査し、プリミティブの拡大変換と戻り値のボックス化を行う。本体が送出した例外の参照は保持する。通常の呼び出しと `Method.invoke` 経由の呼び出し、および組み込みの `Predicate` を Java 21・25 の OpenJDK と照合した。実行時に定義したインターフェースは Java 17・25、パッケージをまたぐアクセス拒否は Java 25 と照合した。Java 25 の遅延定義の例は CLI が出力した Wasm でも一致した。遅延定義の比較用 JAR では `LateProxyDefaultParent.class` と `LateProxyDefaultChild.class` を同名の `.bin` に移す。[比較用フィクスチャ](../tests/fixtures/ProxyDefaultProbe.java) · [遅延定義の比較](../tests/fixtures/LateProxyDefaultProbe.java) · [アクセス権の比較](../tests/fixtures/proxy-default-access/ProxyDefaultAccessProbe.java) · [Java SE 25 InvocationHandler.invokeDefault](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/InvocationHandler.html#invokeDefault(java.lang.Object,java.lang.reflect.Method,java.lang.Object...))

**✅ 完了** プロキシのインスタンス生成時に、デフォルトメソッドを宣言する上位インターフェースを JVM の順序で初期化する。Java 8・11・17 では、生成クラスの `Method` キャッシュ作成に伴うインターフェースと引数型の初期化も行う。`Proxy.getProxyClass` での初期化の有無、初回と二回目の生成、引数型の初期化を Java 8・11・17・21・25 の OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/ProxyDefaultInitProbe.java) · [JLS のクラスとインターフェースの初期化](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2) · [OpenJDK 17 のプロキシ初期化](https://github.com/openjdk/jdk17u/blob/master/src/java.base/share/classes/java/lang/reflect/ProxyGenerator.java) · [OpenJDK 21 のプロキシ初期化](https://github.com/openjdk/jdk21u/blob/master/src/java.base/share/classes/java/lang/reflect/ProxyGenerator.java)

**✅ 完了** プロキシクラス自身のメソッドとコンストラクターを反射で呼び出すときに、実行時のモジュールとパッケージでアクセスを判定する。公開パッケージにあるプロキシをコンストラクターで生成できることと、非公開パッケージの `trySetAccessible` が失敗し、コンストラクターとメソッドの呼び出しが `IllegalAccessException` になることを Java 25 の OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/proxy-module/ProxyModuleProbe.java) · [Java SE 25 Proxy のモジュール所属](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html#membership)

**✅ 完了** 別の Wasm インスタンスで生成されたプロキシの公開メソッドとコンストラクターを `Class` から検索・列挙し、`Method.invoke` と `Constructor.newInstance` で呼び出せる。宣言元の `Class`、引数型、戻り値型、修飾子、宣言例外を生成元から取得する。Java 8・11・17・21 の JAR 実行と Java 25 の CLI が出力した Wasm を OpenJDK と照合した。生成したクラスの名前を使う反射メンバーのハッシュ値も Java 25 と照合した。比較用 JAR では `ProxyExecutableReflectionProbe$Contract.class` を `proxy-executable-contract.bin` に移す。[比較用フィクスチャ](../tests/fixtures/ProxyExecutableReflectionProbe.java)

**✅ 生成フィールドの番号と読み取りを比較済み**　[比較テスト](../tests/compare-proxy-fields.sh) の `--linked` で OpenJDK 8・11・17・21・25 の既定設定と `-Xshare:off`、`--runtime` で独自ローダーが定義するインターフェースを使った OpenJDK 25 の結果と照合した。 `m0`〜`m2` を順に `hashCode`、`equals`、`toString` とし、`m3` 以降は OpenJDK と同じく指定されたインターフェースごとに `getMethods()` の列挙順で重複を除いて採番する。直接指定したインターフェースの公開静的メソッドは Java 8 でのみ番号を割り当てる。[同じクラスファイル](../tests/fixtures/ProxyCacheFieldProbe.java) でも `apply(int)` は OpenJDK 8・11 で `m8`、17・21・25 の既定設定で `m3`、`-Xshare:off` では全版で `m8` になった。実行環境間で番号が異なる場合も、各環境での列挙順との対応を検証する。フィールドは非公開の静的な `Method` で 17・21・25 では `final` が付く。反射で読み出す値はハンドラーが受け取るオブジェクトを再利用する。全対象版の `Field.hashCode()` は OpenJDK 25 に合わせ、実行時の宣言クラス名とフィールド名の文字列ハッシュの排他的論理和を返す。別の Wasm で生成した場合も、リンク時の仮名を使わず生成元の値を参照する。8・11 の書き換えは方針確認中。

**✅ 完了** `Module.getPackages` は、名前付きモジュールでは記述子の変更不可なパッケージ集合を返す。別の Wasm インスタンスからも、定義元の名前付きモジュールの記述子とパッケージ集合を取得できる。無名モジュールでは定義済みのパッケージから新しい集合を作り、Java 11 は定義ローダーの全パッケージを、Java 17 以降は無名モジュールのパッケージを含める。Java 11・17・21・25 の名前付き起動に加え、Java 25 の通常 JAR 起動と CLI が出力した Wasm で、クラスロード、独自ローダーによるパッケージ定義、動的プロキシを OpenJDK と照合した。比較用 JAR では `ModulePackagesReader.class` と `DefinedPackageClass.class` を、JAR のルートに `module-packages-reader.bin` と `defined-package.bin` として格納する。名前付き起動では `proxy.fixture` の JAR もモジュールパスに置く。[比較用フィクスチャ](../tests/fixtures/module-packages/ModulePackagesProbe.java) · [OpenJDK 11 の Module.getPackages](https://github.com/openjdk/jdk11u/blob/master/src/java.base/share/classes/java/lang/Module.java#L970) · [Java SE 25 の Module.getPackages](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html#getPackages())

**✅ 完了** 別の Wasm インスタンスから受け取った `Method` と `Constructor` の `canAccess` は、宣言元の `Class`、修飾子、実行時の呼び出し元を使う。レシーバーの検査はアクセス抑制フラグの確認より先に行い、不正なレシーバーには対象を示す `IllegalArgumentException` を送出する。`Method.invoke` で `canAccess` を呼び出した場合も元の呼び出し元を使う。別ローダーからの `protected` アクセス、ネスト内の非公開メンバー、動的プロキシ、反射で作った `Class[]` を使うコンストラクター検索を、Java 11・17・21 の JAR 実行と Java 25 の CLI が出力した Wasm で OpenJDK と照合した。比較用 JAR では `ExecutableCanAccessBody.class` を `executable-access.bin` に移す。[比較用フィクスチャ](../tests/fixtures/ExecutableCanAccessProbe.java) · [Java SE 25 の AccessibleObject.canAccess](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AccessibleObject.html#canAccess(java.lang.Object))

**✅ 完了** 実行時に割り当てる共有配列は、共有された `Class` の識別子から同じ WasmGC 型を使う。反射のパラメーター検査と比較は、動的に割り当てた参照配列も共通の配列型で読む。Java 8 と 25 の配列命令の比較用 JAR が OpenJDK と一致した。[配列の割り当て](../src/wasm/bytecode/arrays.rs) · [配列命令の比較用フィクスチャ](../tests/fixtures/SymbolicTypeInstructionsProbe.java)

**✅ 完了** JAR 内のフィールドを表す `Field` を同じ Wasmtime ストアの別の Wasm インスタンスへ渡せる。名前、宣言型、ジェネリック型、注釈、文字列表現は作成元から取得する。アクセス判定は実際の呼び出し元で行い、`setAccessible` と `trySetAccessible` は同じ `Field` の状態を更新する。プリミティブ値の拡張変換と参照の同一性を保って宣言元のフィールドを読み書きする。静的フィールドへのアクセスでは、書き込みの拒否に先立つクラス初期化と、初期化が失敗した後の `NoClassDefFoundError` も Java 11・17・21・25 の OpenJDK と照合した。Java 25 は CLI が出力した Wasm を実行した。比較用 JAR では `CrossImageFieldBody.class` をルートの `field-body.bin` に移す。[比較用フィクスチャ](../tests/fixtures/CrossImageFieldProbe.java) · [Java SE 25 の Field](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Field.html)

**✅ 完了** 公開パッケージ内の `protected` なメンバークラスに公開フィールドがある場合、クラスファイルのアクセスフラグを使う `canAccess` は成功し、宣言クラスの反射修飾子を使う `trySetAccessible` は開放されていなければ失敗する。閉じたパッケージと開放したパッケージの動的フィールドも含め、Java 25 の名前付きモジュールを OpenJDK と照合した。[モジュールの比較用フィクスチャ](../tests/fixtures/dynamic-field-module/DefinedFieldModuleAccessProbe.java) · [Java SE 25 の AccessibleObject](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AccessibleObject.html)

**✅ 完了** 組み込みクラスで宣言されたフィールドの `Field` を別の Wasm インスタンスに渡して読み書きできる。呼び出し元でアクセスを判定し、作成元の Wasm が宣言元のクラスを初期化してフィールドを操作する。`StreamTokenizer` の値の読み書き、定数と差し替えた `System.out` の参照の同一性、別ローダーで定義したサブクラスからの `protected` アクセス、`AtomicInteger` の非公開フィールドを Java 11・17・21・25 の OpenJDK と照合した。Java 25 では生成した Wasm の実行と、`--add-opens` を指定した JAR の実行を確認した。Java 8 でも組み込みフィールドの拡張変換と `Integer.TYPE` の受け渡しを比較した。Java 11 の比較は OpenJDK の既定のアクセス規則を使い、警告出力の一致は対象外とした。比較用 JAR では `BuiltinFieldTransferBody.class` をルートの `builtin-field-body.bin` に移す。[比較用フィクスチャ](../tests/fixtures/BuiltinFieldTransferProbe.java) · [Java SE 25 の Field](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Field.html) · [JDK 11 のアクセスオプション](https://docs.oracle.com/en/java/javase/11/tools/java.html)

**✅ 完了** 組み込みクラスで宣言された `Method` を別の Wasm インスタンスから呼び出せる。呼び出し元のクラスでアクセスを判定し、必要時に生成したアダプターで引数を変換し、実際のレシーバー型の実装を選ぶ。呼び出し先が投げた例外は `InvocationTargetException` の原因として元の型とオブジェクトを保つ。`Class.forName(String)` と `MethodHandles.lookup()` は実際に呼び出したクラスを使う。Java 25 では生成した Wasm を実行し、逆方向の受け渡し、入れ子の `Method.invoke`、`--add-opens` による `trySetAccessible` の可否を OpenJDK と照合した。Java 8・11・17・21 では別インスタンスからの `Math.max` と `List.size` を比較した。比較用 JAR では `BuiltinMethodTransferBody.class` をルートの `builtin-method-body.bin` に移す。[比較用フィクスチャ](../tests/fixtures/BuiltinMethodTransferProbe.java) · [Java SE 25 の Method.invoke](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))

**✅ 完了** 組み込みクラスとアーカイブ内のクラスの `Constructor` を別の Wasm インスタンスに渡して `newInstance` を呼び出せる。生成元の宣言クラスと引数型で呼び出し先を特定し、受け取った側の呼び出し元でアクセスを判定する。Java 21 の JAR 実行と Java 25 の CLI が出力した Wasm で、双方向の受け渡し、引数の拡大変換と型不一致、非公開コンストラクターのアクセス抑制、例外の原因を OpenJDK と照合した。Java 25 では `--add-opens java.base/java.util=ALL-UNNAMED` の有無で `AbstractList` の `trySetAccessible` と開放後の `InstantiationException` も確認した。比較用 JAR では `constructortransfer/ConstructorTransferBody.class` をルートの `constructor.bin` に移す。[比較用フィクスチャ](../tests/fixtures/ConstructorTransferProbe.java) · [別ローダーの実装](../tests/fixtures/ConstructorTransferBody.java) · [Java SE 25 の Constructor](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Constructor.html)

**✅ 完了** 事前コンパイルしたコードから、実行時に定義したクラスが組み込みの親クラスから継承するインスタンスフィールドを `getfield`・`putfield` で読み書きできる。アプリケーション側の宣言を優先し、組み込みフィールドには通常のコンパイルと共通の WasmGC 格納位置を使う。Java 21 の JAR 実行と Java 25 の CLI が出力した Wasm で、`StreamTokenizer` を2段階継承したクラスの整数、倍精度浮動小数点数、参照の同一性、反射との相互操作、同名フィールドの隠蔽、null レシーバーを OpenJDK と照合した。比較用 JAR では `LateTokenizer`、`LateChildTokenizer`、`LateShadowTokenizer` の拡張子を `.class` から `.bin` に変更する。[比較用フィクスチャ](../tests/fixtures/LateBuiltinFieldProbe.java)

**✅ 完了** 組み込みクラスのオブジェクト定数とプリミティブ型のラッパーの `valueOf` キャッシュは、同じランタイム内の Wasm インスタンスで共有する。Java 21 の JAR 実行と Java 25 の CLI が出力した Wasm で、`BigDecimal`、`ByteOrder`、`DayOfWeek`、`Instant`、`TimeUnit`、空リスト、ラッパー、反射経由の取得を含む参照の同一性を OpenJDK と照合した。比較用 JAR では `SharedConstantsReader.class` を `reader.bin` に移す。[比較用フィクスチャ](../tests/fixtures/SharedConstantsProbe.java)

**✅ 完了** 後から定義したクラスやインターフェースを経由する `getstatic` で、組み込みの親が宣言した公開定数を解決できる。宣言元の初期化と読み取りを行う関数を初回解決時に生成し、定数プールの参照ごとに再利用する。Java 21・25 で `BigDecimal` の多段継承、`CookiePolicy` の継承、同名フィールドの隠蔽、初期化順、反射との同一性を OpenJDK と照合した。比較用 JAR では `LateDecimal`、`LateDecimalChild`、`LateDecimalShadow`、`LatePolicy` の拡張子を `.class` から `.bin` に変更する。[比較用フィクスチャ](../tests/fixtures/LateBuiltinStaticProbe.java)

**✅ URLConnection のヘッダーを OpenJDK 21・25 と比較済み。** [リクエストの一覧](../tests/fixtures/UrlPropertiesProbe.java)で複数値、同名ヘッダーの上書き、変更前のスナップショット、HTTP の認証ヘッダーの非表示を検査した。[ループバック比較](../tests/fixtures/UrlHeaderMapProbe.java)で HTTP サーバーが観測した値の順序、ステータス行、変更できない応答リスト、本文の有無による接続状態の違いを照合した。

**✅ StringBuilder・StringBuffer の範囲置換を OpenJDK 21・25 と比較済み。** [比較アプリ](../tests/fixtures/BuilderReplaceProbe.java) を `--builder-replace` で実行し、拡張と短縮、上限の切り詰め、UTF-16 の境界、例外の優先順位と変更前の文字列を検査した。共通処理を使う削除も照合した。

**✅ SocketImpl とファクトリーの呼び出し**　`tests/compare-runtime.sh --custom-sockets` で [独自実装の接続・待ち受け・送受信・オプション・切断](../tests/fixtures/CustomSocketProbe.java) を OpenJDK 8・11・17・21・25 と、[ServerSocket の保護コンストラクターと implAccept](../tests/fixtures/CustomServerProbe.java) を 17・21・25 と比較した。25 では [ホスト TCP の implAccept](../tests/fixtures/SocketImplAcceptProbe.java)、バインド、緊急データ、プロキシ、TLS 設定も照合した。`java.net` の公開・保護宣言は全件揃った。

**✅ ソケットのストリームと接続の再受け入れ**　[独自ストリーム](../tests/fixtures/CustomSocketStreamProbe.java) の同一性、単一バイトと配列の入出力、残量、クローズを OpenJDK 8・11・17・21・25 と比較した。[独自の受け入れ処理](../tests/fixtures/CustomServerProbe.java) の引数初期化、失敗後のリセット、再試行は 17・21・25 で確認した。[標準 TCP](../tests/fixtures/SocketImplAcceptProbe.java) の受信残量、接続の入れ替え、タイムアウトの引き継ぎ、古い接続の切断、閉じたソケットへの受け入れ拒否は 21・25 で確認した。

**✅ javax.net のファクトリーと TLS の受信残量**　OpenJDK 8・11・17・21・25 で [標準クライアント・サーバーの生成とサブクラスの既定動作](../tests/fixtures/PlainSocketFactoryProbe.java) を比較した。[TLS 1.2・1.3 の相互接続](../tests/fixtures/SslSocketAvailableProbe.java) ではクライアントとサーバーを入れ替え、接続先の InetAddress 指定、ローカルバインド、部分読み取り時の復号済み残量、ハンドシェイク前とクローズ後の残量を確認した。Java 25 の `javax.net` の宣言は 2/2 型・13/13 メソッドとコンストラクターに一致した。

**✅ 独自 DatagramSocketImpl の呼び出し**　`tests/compare-runtime.sh --datagram-impl` で [保護コンストラクターとファクトリー](../tests/fixtures/DatagramImplProbe.java) の生成順、オプション、明示・自動バインド、ポート割り当て、送受信、接続・切断、バインド失敗時のクローズ、ファクトリー再登録拒否を OpenJDK 8・11・17・21・25 と比較した。通常の UDP とマルチキャストの比較も通過した。接続時に既に受信していたパケットのフィルタリングと独自マルチキャスト実装の完全互換は未完了。

**✅ Socket の旧コンストラクター**　`tests/compare-runtime.sh --legacy-sockets` で [ホスト名と InetAddress を受け取る形式](../tests/fixtures/LegacySocketProbe.java) の TCP 通信、引数検証、宣言例外を OpenJDK 8・11・17・21・25 と比較した。`stream=false` での UDP 送受信と 32 KiB の受信は 8・11・17・21、生成時の拒否は 25 で確認した。

**✅ Socket の明示的なプロキシ指定**　[比較テスト](../tests/compare-socket-proxy.sh) で直接接続、SOCKS5、HTTP CONNECT を OpenJDK 8・11・17・21・25 と照合した。解決済み・未解決の宛先、接続先の表示、TCP オプション、双方向の通信を確認した。CONNECT 応答と同時に届いたデータの保持は javawc 単独でも確認した。このコンストラクターでの Authenticator 呼び出しと HTTP プロキシ認証は未対応。

**✅ InetAddress の到達確認**　`tests/compare-runtime.sh --inet-reachability` で [isReachable の両オーバーロード](../tests/fixtures/InetReachabilityProbe.java) を OpenJDK 8・11・17・21・25 と比較した。IPv4・IPv6 のループバック、送信元インターフェイス指定、宛先とのアドレスファミリー不一致、負の TTL とタイムアウトの例外を確認した。外部経路でのタイムアウトや OS ごとの権限差は未検証。

**✅ TCP 緊急データ**　`tests/compare-runtime.sh --urgent-data` で [SocketUrgentProbe](../tests/fixtures/SocketUrgentProbe.java) を OpenJDK 8・11・17・21・25 と比較した。Linux のループバックで整数の下位 8 ビット、通常データとの受信順、`SO_OOBINLINE` 無効時の読み飛ばし、未接続・出力停止・切断時の例外型とメッセージ、TLS ソケットでの送信とオプション操作の拒否を確認した。

**✅ マルチキャストの TTL とインターフェイス設定**　`tests/compare-runtime.sh --multicast-options` で [送信と例外発生後の TTL 復元](../tests/fixtures/MulticastSendProbe.java) を OpenJDK 8・11・17・21・25 と比較した。[型付きオプション](../tests/fixtures/MulticastInterfaceProbe.java) は 11・17・21・25 で比較し、Java 11 の未設定時の番号・名前、ループバック設定、通常の UDP ソケットでの拒否を確認した。Java 25 の既存の UDP 送受信比較も通過。ループバック通信を使用し、実際にネットワークへ出たパケットの TTL は未測定。

**✅ IPv6 のスコープ指定と IP アドレスの解析**　`tests/compare-runtime.sh --inet-address-factories` で [Inet6Address.getByAddress](../tests/fixtures/ScopedAddressProbe.java) のスコープ省略と明示的な 0、インターフェイス指定、配列のコピー、IPv4 射影アドレス、長さの検証を OpenJDK 8・11・17・21・25 と比較した。OpenJDK 25 では [4 種類のリテラル生成 API](../tests/fixtures/AddressLiteralProbe.java) に 29 種類の入力を渡し、POSIX の 8 進・16 進表記や不正な入力を含めて照合した。

**✅ TCP ソケットのローカルポート予約と設定**　`tests/compare-runtime.sh --listener-options` で [Socket.bind](../tests/fixtures/SocketBindProbe.java) の予約、競合、再バインド、接続後のポートとオプションの維持、および[送信元を指定するコンストラクタとトラフィッククラス](../tests/fixtures/SocketTrafficProbe.java)を OpenJDK 8・11・17・21・25 と比較した。Java 11 以降の対象版では [ServerSocket の型付きオプション](../tests/fixtures/ServerSocketOptionsProbe.java) も比較した。`bind(null)` は IPv4 のワイルドカードを使用する。異なるアドレスファミリーへの接続は未対応。

**✅ 接続先とプロキシの比較**　`tests/compare-runtime.sh --network-endpoint-values` で [InetSocketAddress と Proxy](../tests/fixtures/NetworkEndpointValuesProbe.java) の等価判定、ハッシュ、表示形式、派生クラスと HashMap の動作を OpenJDK 8・11・17・21・25 と比較した。トルコ語ロケールで未解決ホスト名のハッシュが変わる旧版の挙動も含む。OpenJDK 21・25 では [URL.of と SocketException](../tests/fixtures/UrlOfProbe.java) の JAR リソース読み取り、独自ハンドラー、相対 URI と予約プロトコルの拒否、原因付きコンストラクタも比較した。

**✅ URL 接続の応答ヘッダーと転送設定を比較済み**　[ヘッダー変換](../tests/fixtures/UrlHeaderValuesProbe.java)と [HTTP 派生クラス](../tests/fixtures/HttpUrlDefaultsProbe.java)を OpenJDK 8・11・17・21・25 と比較した。生成時の転送設定、保護フィールド、応答行の解釈とキャッシュ、数値の範囲外や日付の既定値を確認した。Java 25 の[ループバック比較](../tests/compare-http-redirect-headers.sh)では転送の有無による 200 と 302 の違い、読み取りタイムアウト時の `bytesTransferred` も確認した。既存のキャッシュ試験でプロトコルが null の場合、例外文の変数名は OpenJDK 21.0.2 の `protocol` に一致し、Temurin 21.0.13.1 の `<parameter1>` と異なる。

**✅ JAR 接続の証明書取得を比較済み**　OpenJDK 25 で[派生クラスの委譲先と未署名エントリー](../tests/fixtures/JarConnectionFieldsProbe.java)を確認した。`--jar-class-resources --signed` では同じクラスを含む 2 つの署名付き JAR を使い、検証前と読み取り完了後の `JarURLConnection.getCertificates()` を比較した。

**✅ 比較済み** [URLConnection の接続状態](../tests/fixtures/UrlConnectionStateProbe.java) と [キャッシュの既定値](../tests/fixtures/UrlConnectionCacheDefaultsProbe.java) を OpenJDK 8・11・17・21・25 と比較した。サブクラスによる保護フィールドの直接操作、生成時の対話設定、接続後の設定変更、JAR 接続での委譲、HTTP 入力を無効にした場合の例外を `bash tests/compare-runtime.sh --url-connection-state` で確認できる。

**✅ 比較済み** `bash tests/compare-runtime.sh --http-user-agent` で [HttpURLConnection の既定 User-Agent](../tests/fixtures/UrlUserAgentProbe.java) を OpenJDK 8・11・17・21・25 と照合した。最初の接続での `http.agent` と `java.version` の取得、明示ヘッダー、固定長送信、POST のリダイレクトを確認した。Java 11・17・21・25 では [同一アプリ内の HttpClient の同期・非同期送信](../tests/fixtures/HttpUserAgentProbe.java) と既定値が独立することも確認した。

**✅ HTTP プロキシの指定と転送時のヘッダーを比較済み**　[ループバック比較](../tests/compare-http-redirect-headers.sh) で OpenJDK 8・11・17・21・25 の `URL.openConnection(Proxy)`、直接接続、HTTP の絶対 URL、HTTPS CONNECT の成功と拒否、カスタムハンドラー、接続前後の `usingProxy()` を確認した。`sun.net.http.allowRestrictedHeaders` の既定値と許可時で、302・307 のメソッド、本文、同じポートと別ポートへの送信ヘッダーを比較した。Java 11 以降は `HttpClient` も同じサーバーで確認した。Java 21 は 21.0.13.1 を基準とし、21.0.2 の別ポートへの認証情報の転送は再現しない。HTTP 転送では 407 と 401 に対して別々に Basic 認証し、POST 本文の再送、プロキシと接続先の認証情報の分離、別ホストへの切り替えを確認した。URLConnection の Digest プロキシ認証は未対応。

**✅ 明示的な SOCKS5 プロキシ**　[ローカル比較](../tests/compare-url-socks.sh) で OpenJDK 8・11・17・21・25 と認証なし、ユーザー名とパスワードによる認証を照合した。IPv4、IPv6、未解決のホスト名、リダイレクト時の再認証、HTTPS の固定長 POST、接続拒否時の例外型を確認した。

**✅ SOCKS4 への切り替えと SOCKS5 の認証失敗**　[同一 JAR の比較](../tests/compare-url-socks.sh) で OpenJDK 8・11・17・21・25 の SOCKS4 への切り替え、認証情報がない場合のユーザー名、拒否時の例外型とメッセージ、認証例外後の同じ接続オブジェクトでの再試行を確認した。`user.name` は Java 8 では現在値、11 以降では起動時の値を使う。ホストのアカウント名を公開せずゲストの既定値は `javawc` とした。

**✅ HTTPS CONNECT の Basic 認証**　[ループバック比較](../tests/compare-http-redirect-headers.sh) で OpenJDK 8・11・17・21・25 の既定の拒否と `jdk.http.auth.tunneling.disabledSchemes` を空にした場合の成功を確認した。明示的な接続、遅延接続の GET、固定長ストリーミング POST について、認証コールバックの引数と回数、プロキシごとの認証情報の再利用、TLS 内のリクエストにプロキシ認証ヘッダーが含まれないことを照合した。

**✅ 比較済み** [HttpURLConnection の POST 転送](../tests/fixtures/UrlStrictPostRedirectProbe.java) は Java 8・11・17・21・25 で本文書き込み後に `http.strictPostRedirect` を変更・解除し、301・302・303・307・308 のメソッド、本文、独自ヘッダーと応答コードを比較した。

**✅ 比較済み** [HttpURLConnection の条件付き GET](../tests/fixtures/UrlConditionalRequestProbe.java) は `setIfModifiedSince` の値を送信時に GMT 日時へ変換する。OpenJDK 8・11・17・21・25 と Wasm で同じアプリを実行し、ローカルサーバーの受信ヘッダーを比較した。0 による解除、負のミリ秒、`long` の両端、明示ヘッダーの優先を `bash tests/compare-runtime.sh --url-conditional` で確認できる。

**✅ 完了** 同一ランタイムで `ProxySelector`、`SSLContext`、`Authenticator`、`CookieHandler` の既定値と `URLConnection` のキャッシュ設定を共有する。アプリケーションが登録したオブジェクトの実行時クラスを記録し、別の Wasm からもオーバーライドを呼び出す。Java 21 の JAR 実行と Java 25 の CLI が出力した Wasm で、双方向の変更、明示的な null、認証コールバック、作成済み `HttpClient` の SSL コンテキストの保持を OpenJDK と照合した。比較用 JAR では `NetworkDefaultsBody.class` を `network.bin` に移す。[比較用フィクスチャ](../tests/fixtures/SharedNetworkDefaultsProbe.java)

**✅** [ストリームとメモリへのログ出力](../tests/fixtures/LoggingHandlersProbe.java)、[WASI で公開したディレクトリへの追記、競合時のファイル選択、ローテーション](../tests/fixtures/LoggingDestinationProbe.java)を比較した。SocketHandler は不正な宛先の拒否とループバックでの UTF-8 出力を確認した。[LoggingMXBean によるレベル変更と設定通知](../tests/fixtures/LoggingManagerProbe.java)も一致した。

**✅ 完了** `DriverManager` のドライバー登録、ログ出力先、ログインタイムアウトと、`java.util.logging` のロガー登録、ログレベル、レコードの連番を同じランタイムで共有する。Java 21・25 で同一ローダーの別の Wasm からの JDBC ドライバー列挙と登録解除、ログ設定の双方向の変更、マネージャーとロガーの同一性、連番の順序を OpenJDK と照合した。比較用 JAR では `SharedServiceBody.class` を `services.bin` に移す。[比較用フィクスチャ](../tests/fixtures/SharedServiceStateProbe.java)

**✅ 完了** 別の Wasm から受け取った `Map.of` の値を取り出したとき、型消去された `Object` を経由しても内側の `List.of` の実行時クラスを復元する。Java 21・25 で型判定と要素取得を OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/TransferredContainerProbe.java)

**✅ HexFormat の解析と Appendable 出力を比較済み** [比較テスト](../tests/compare-hex-codec.sh) で Java 17・21・25 の parseHex の 3 形式、formatHex の出力先指定 2 形式、toHexDigits(Appendable, byte) を検査。文字列・文字配列と部分範囲、区切りや接頭辞の不一致、独自 Appendable への書き込み順、IOException から UncheckedIOException への変換を確認した。

**✅ HexFormat の数値変換と値の比較を実装・比較済み** [比較アプリ](../tests/fixtures/HexFormatProbe.java) で Java 17・21・25 の toHexDigits の数値用 6 形式と equals、hashCode、toString を照合した。0〜16 桁、範囲外の例外、大小文字、負数を確認。

**✅ 完了** `HexFormat.of()`・`ofDelimiter()`、区切り文字・接頭辞・接尾辞・大小文字の変更と取得、上下の 4 ビットの文字変換、バイト配列と指定範囲の `formatHex` を実装した。Java 21・25 で負のバイト、補助文字の区切り、空範囲、範囲外と null の例外型を OpenJDK と照合した。[比較用アプリ](../tests/fixtures/HexFormatProbe.java)

**✅ 完了** `Math.random()` と `StrictMath.random()` はそれぞれ初回に `Random` を作り、同一ランタイム内で生成器を再利用する。Java 21・25 の OpenJDK と javawc-cli で 1,024 回の連続呼び出しの値域と値の変化を確認した。Java 8・11・17 設定でも同じ条件を確認した。[比較用アプリ](../tests/fixtures/MathRandomProbe.java)

**✅ 完了** `Duration.between` は `Instant` 同士の差を秒とナノ秒に分けて計算し、それ以外の `Temporal` では対象バージョンに合わせて `until` と `getLong` を呼ぶ。Java 21・25 で `Instant.MIN` と `MAX` の往復、負の 1 ナノ秒、独自の `Temporal` の呼び出し順と例外時の秒単位への切り替えを OpenJDK と照合した。[比較用アプリ](../tests/fixtures/DurationBetweenProbe.java)

**✅ 完了** `Duration.ofDays`、`ofHours`、`ofMinutes`、日からナノ秒までの合計値と各部分の取得を実装した。Java 21・25 で負の秒と小数部、ナノ秒の long 境界、オーバーフロー例外を OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/DurationUnitsProbe.java)

上記のコレクション・乱数・日時の比較は対象の JDK を PATH に設定し、CLI のビルド後に [`bash tests/compare-runtime.sh`](../tests/compare-runtime.sh) で再検証できる。

<a id="scope-proxy"></a>

**生成時の例外**　[プロキシ生成と呼び出しの比較](../tests/compare-proxy-errors.sh)で、`Proxy.getProxyClass` と `newProxyInstance` に通常のクラス、配列、プリミティブ型、重複するインターフェース、別のローダーから見えない型、65,536 個のインターフェースを渡した。OpenJDK 8・11・17・21・25 の例外メッセージを照合した。Java 8 のアプリケーションローダーの文字列は実際に渡したオブジェクトの文字列表現との一致を検査した後、比較用に置き換える。上限超過はホスト側への一覧の複製前に拒否する。

**デフォルトメソッドの呼び出し拒否**　[InvocationHandler.invokeDefault の比較](../tests/fixtures/ProxyDefaultProbe.java)で OpenJDK 17・21・25 と例外の文言を照合した。親のメソッドが上書きまたは再抽象化されている場合、関係のないインターフェースの宣言、抽象・静的メソッド、通常のオブジェクトを区別する。メソッドの文字列は失敗時だけ生成する。

**動的プロキシの補助メソッド**　[比較テスト](../tests/fixtures/ProxyPrivateMembersProbe.java) で、OpenJDK 8・11 では `proxyClassLookup` が見つからず、17・21・25 では private static メソッドとして検索できることを照合した。通常のアプリの `Lookup` では、アクセス検査を抑制して反射呼び出ししても `IllegalAccessException` が原因の `InvocationTargetException` となる。アプリの `InvocationHandler` には転送しない。再実行は `tools/low-load bash tests/compare-runtime.sh --proxy-private`。

生成される `Method` フィールドは OpenJDK 8・11 で private static、17・21・25 で private static final だった。旧版での変更を呼び出しに反映する範囲を確認してから実装する。

事前生成の候補が未実装の標準型を参照する場合は、その型を追加した段階でモジュール関係も設定する。

**✅ Wasm 間で共有する静的フィールドの型情報**　[グローバル変数の参照先を確定する処理](../src/wasm/bytecode/body.rs) で、別の Wasm から取り込んだアプリの参照型フィールドだけに型の登録処理を加える。読み取りではアプリ側、書き戻しでは呼び出し側の Wasm がオブジェクトの型を判定する。登録済みの型は引き継ぐ。同じ Wasm 内のアクセスとプリミティブ型には追加の呼び出しを生成しない。

[JDBC 接続の比較](../tests/fixtures/RowSetConnectionProbe.java) では、アプリの静的フィールドに保存した `RowSetFactory` がプロキシからも `com.sun.rowset.RowSetFactoryImpl` と識別される。組み込みの RowSet 実装に一致する場合は、各 Wasm に残した呼び出し先を使う。コールバック内の行セット生成、逆方向の `ArrayDeque` の受け渡し、アプリに戻った後のファクトリー再利用を含む出力を OpenJDK 8・25 と照合した。

独自クラスローダーで定義したクラスから、リンク時に検索表へ登録されなかったアプリのフィールドを参照する場合は、解決されたクラスのミラーを使って初回の検索時にフィールド ID を割り当てる。[参照型の静的フィールドの比較](../tests/fixtures/DefinedStaticReferenceProbe.java) では、直接アクセスと `Field.get`・`Field.set`、参照の同一性、配列型、null、再代入、プリミティブ型のカウンターを OpenJDK 8・11・17・21・25 と照合した。既存のフィールドアクセス検査と初期化順序も 8・25 で再確認した。再実行には `tools/low-load bash tests/compare-defined-validation.sh --static-reference` と `--field-order` を使う。

**✅ 実行時に解決したアプリのメソッドとコンストラクター**　独自クラスローダーが親ローダーから取得したクラスも、そのミラーを使って宣言を検索する。別の Wasm から渡された `Method` と同じ登録先を使い、実行中は宣言クラスへの参照をホスト呼び出しの終了まで保持する。[比較アプリ](../tests/fixtures/DefinedArchiveMemberProbe.java) では、引数付きコンストラクター、公開メソッド、宣言された例外、GC 要求後の非公開メソッドへのアクセス検査と `setAccessible`、`findStatic`・`findVirtual` の結果を OpenJDK 8・11・17・21・25 と照合した。再実行は `tools/low-load bash tests/compare-defined-validation.sh --archive-members`。

<a id="scope-streams"></a>

**✅ リソースストリームの遅延検索を実装・比較済み** `ClassLoader.resources` は `getResources` の呼び出しをストリームの評価時まで遅らせ、検索時の `IOException` を原因付きの `UncheckedIOException` に変換する。[検索回数と例外](../tests/fixtures/ResourceStreamProbe.java) は OpenJDK 11・17・21・25、[StreamSupport の Supplier と分割処理](../tests/fixtures/SuppliedStreamProbe.java) は 8・11・17・21・25 で同一 JAR を Wasmtime と比較した。再実行は `bash tests/compare-runtime.sh --resource-streams`。[残課題「並列ストリーム」](#todo-streams)。

**✅ ContentHandlerFactory と ContentHandler を比較済み** [比較テスト](../tests/compare-content-factory.sh) で MIME パラメーターの除去、型指定付きのオーバーライド、ストリームへのフォールバック、例外伝播と再登録拒否を確認した。通常 JAR は Java 8・11・17・21・25 で一致。Java 25 では Spring Boot の JAR・WAR 内のライブラリからも独自ハンドラーでデータを読み出した。

**✅ FileNameMap と JAR エントリーの MIME 判定を比較済み** [比較テスト](../tests/compare-url-content.sh) の `--mime` で先頭バイト優先の PNG・HTML 判定、独自マップとラムダへの委譲、接続ごとの結果保持、存在しないエントリー、Java 8 のラッパーと null 指定の挙動を確認した。通常 JAR は Java 8・11・17・21・25、Spring Boot の JAR・WAR は Java 25 で一致。

<a id="scope-mime"></a>

**✅ URL と URLConnection の getContent を比較済み** [比較テスト](../tests/compare-url-content.sh) で元の JAR を移動してから、バイナリの読み出し、型指定と null、JAR ルートの JarFile、仮想クラスの JavawcRuntimeBinding と実装呼び出し、独自 URL ハンドラーへの委譲を確認した。通常 JAR は Java 8・11・17・21・25、Spring Boot Loader 4.2.0 の JAR・WAR 内のライブラリは Java 25 で一致。guessContentTypeFromName の代表的な拡張子と、guessContentTypeFromStream の先読みと読み取り位置の復元も比較した。`--flashpix` では複合ファイルのバイト順、ディレクトリ位置、短い読み取り、進まない skip、途中の EOF と読み取り位置の復元を検査した。[外部 MIME 表](../tests/compare-url-mime-table.sh) は `content.types.user.table` を既定の FileNameMap の初回取得時に読み込む。空の表も既定表を置き換え、ファイルが存在しない場合やゲストへ公開していない場合は既定表を使う。通常 JAR、MIME、ファクトリーの既存試験を含め Java 8・11・17・21・25 で計40件が一致した。

**✅ text/plain の型選択とエラー処理を比較済み** [比較プログラム](../tests/fixtures/PlainContentProbe.java) を `bash tests/compare-url-content.sh --plain` で実行する。MIME パラメーターを除去し、大文字小文字を区別せず、`FilterInputStream` の派生型で元のバイトを返す。独自接続の初回の IOException は伝播し、ハンドラー内の IOException はエラー文字列になり、型指定によっては null になる。独自ファクトリーが選んだハンドラーを優先する。通常の JAR で Java 8・11・17・21・25 と照合した。Java 25 では Spring Boot Loader 4.2.0 の JAR・WAR 内のライブラリについても元のアーカイブを移動した状態で一致した。

**✅ 音声 MIME と AudioClip の型選択を比較済み** [音声の比較](../tests/fixtures/AudioContentProbe.java) を `bash tests/compare-url-content.sh --audio` で OpenJDK 8・11・17・21・25 と照合した。`audio/basic`、`audio/wav`、`audio/x-wav`、`audio/aiff`、`audio/x-aiff` が `java.applet.AudioClip` を返す。Java 8 のみ大文字小文字を区別しない。JAR 内の WAV、型指定、パラメーター、未対応 MIME、最初の接続失敗と初期化中の例外を確認した。再生機器のないランタイムでは初期化時に最大 1,024 バイトを試し読みし、全体をデコードしない。長い入力の消費量は OpenJDK と異なり得る。`play`・`loop`・`stop` では音を出さない。Applet 本体と他の Applet API は引き続き対象外。

**✅ 画像 MIME の型選択と PNG の描画を比較済み** [画像の比較](../tests/fixtures/ImageContentProbe.java)を `bash tests/compare-url-content.sh --image` で実行する。`image/png`、`image/jpeg`、`image/gif`、`image/x-xbitmap`、`image/x-xpixmap` は既定で `ImageProducer` を返し、型指定があれば指定順に `Image` も選べる。Java 8 では MIME 型の大文字小文字を区別しない。通常の JAR で Java 8・11・17・21・25、Spring Boot Loader 4.2.0 の JAR・WAR で Java 25 と照合した。ヘッドレス実装は画素を要求した時点で ImageIO を使って同期的にデコードする。透過 PNG の画素通知と描画結果、破損データのエラー通知を確認した。他の形式は型選択までの比較で、デコード可否は ImageIO に依存する。`GraphicsImageProbe` の Wasm は URL 画像の描画対応前後で 212,772 バイトから 213,723 バイトになった。

バイナリ経路では `ClassLoader.getResource`、`getResources`、システムローダー向けの静的メソッド、および `Class.getResource` が同梱リソースの URL を返す。列挙には同名のリソースをクラスパスの検索順で含め、各 URL の `openStream()` は対応する埋め込みバイト列を独立に読み取る。URL は成果物内の `jar:javawc:` アドレスを使う。カスタムクラスローダーは親ローダーを先に検索し、`findResource` と `findResources` を仮想呼び出しする。動的に定義したクラスはパッケージから相対名を解決し、定義ローダーに委譲する。`ClassLoader.resources` はストリーム評価時に検索し、`IOException` を `UncheckedIOException` で包む。汎用 URL 接続は実装途上。[リソース委譲の実装](../src/wasm/bytecode/resource/loader.rs) · [ClassLoader の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#getResources(java.lang.String))

**✅ 名前付き JAR 内のバージョン別リソースを比較済み** `bash tests/compare-module-resources.sh` で通常とマルチリリースの両形式を OpenJDK 11・17・21・25 と照合した。`META-INF/versions/` の明示指定は対象リリースより新しいエントリーも検索できる。通常名の選択、`ModuleReader.list()` の列挙、`find()` の URI、`open()` の内容、クラスローダーとモジュールの公開範囲を比較した。同じ ZIP メンバーのデータと URL は共有し、アクセス判定が異なる場合だけメタデータを分ける。

**✅ 名前付き JAR のディレクトリ検索を比較済み** [比較アプリ](../tests/fixtures/ModuleDirectoryProbe.java) と `bash tests/compare-module-resources.sh` で OpenJDK 11・17・21・25 と照合した。明示的なディレクトリは末尾のスラッシュを省略しても検索でき、同名ファイルがあればファイルを優先する。`ModuleReader.list()` は検索用の別名を列挙しない。非公開・限定オープン・全面オープンの各パッケージで呼び出し元と取得 API による違いを確認した。実行前に元の 2 つの JAR を移動し、Wasm 内のデータだけで比較した。

名前付きモジュールの `Class.getResource*` と `Module.getResourceAsStream` は、所有モジュールのリソースを検索する。対象パッケージの `opens` と `--add-opens` を呼び出し元ごとに判定する。クラスローダーによる一覧検索では `.class`、モジュールのパッケージ外のリソース、記述子が無条件に開放するパッケージのリソースを公開する。無名モジュールの `getResourceAsStream` は、そのローダー自身の `findResource` を使う。Spring Boot 配備のアプリの無名モジュールも、アプリと依存 JAR の範囲で検索する。システムモジュール内の内容取得は実装途上。[モジュールのリソース検索](../src/wasm/bytecode/resource/module.rs) · [Module.getResourceAsStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html#getResourceAsStream(java.lang.String))

**✅ マウントした JAR のサービス探索**　[ServiceLoader の比較](../tests/compare-mounted-services.sh)では、Wasm 生成後に作成した JAR に `Runnable` の実装とサービス設定を格納した。OpenJDK 8・11・17・21・25 と、明示指定およびスレッドのコンテキストローダー、重複除外、初期化のタイミング、インスタンスの共有と `reload()` 後の再生成を照合した。Java 11 以降では `Provider.type()` と `Provider.get()` も比較した。

**✅ 起動レイヤーのモジュールと追加 JAR のサービス探索**　[混在時の比較](../tests/compare-mixed-services.sh)で OpenJDK 11・17・21・25 と照合した。システムローダー直下と中間 URLClassLoader 経由では、モジュールに宣言したコンストラクターと静的ファクトリーのプロバイダーを追加 JAR より先に列挙した。プラットフォームローダー直下と親なしでは追加 JAR のみが見えた。各構成でストリーム、通常の反復、`reload()` 後の `findFirst()` を比較した。

**✅ サービスプロバイダーのコンストラクター**　[比較テスト](../tests/compare-service-constructors.sh)で、アプリへの同梱と実行時マウントの両方を OpenJDK 8・11・17・21・25 と照合した。引数なしコンストラクターの欠落と非公開、コンストラクターが投げた例外、後続の正常なプロバイダーを確認した。Java 11 以降は `Provider.type()` の取得前に公開コンストラクターを検査し、初期化は生成まで遅延する。Java 8 では生成時の原因例外が欠落と非公開で異なる。

**✅ 実行時のサービス設定エラー**　同じ5バージョンで、空白を含む行と不正なプロバイダー名の URL・行番号、クラスの欠落、型の不一致、原因例外の有無、後続の設定からの読み込みを照合した。Java 8 の構文エラーは `hasNext()`、Java 11 以降では `next()` で発生する。エラー行より前の重複名と名前付きモジュールに属するクラスの扱いも比較した。

バイナリ経路の `ServiceLoader` は、クラスパス検索順に `META-INF/services` を取り込み、入れ子の JAR も含めたプロバイダー一覧をコンパイル時に作る。スレッドのコンテキストローダーと明示指定されたローダーの範囲を使い、イテレーターや `findFirst()` が必要とした時点でプロバイダーを生成する。インスタンスは同じローダーのイテレーター間で共有する。`stream()` は型を初期化前に取得できるプロバイダー記述子を返し、`reload()` で両方のキャッシュを破棄する。[プロバイダー一覧の実装](../src/wasm/bytecode/services/catalogue.rs) · [ServiceLoader の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html)

Java 11 以降では、`javawc-cli compile` と `run` の `--module-path` で通常の JAR を名前付きモジュールとして起動できる。必須依存とサービス宣言をたどって配備対象を選ぶ。`Class.getModule()` はアーカイブのモジュールを返す。`ServiceLoader.load` の直接呼び出しはサービス型へのアクセスを確認し、明示モジュールでは `uses` も確認する。`provides` に列記されたコンストラクターまたは静的 `provider()` は必要になった時点で呼ぶ。レイヤーを指定するオーバーロードはブートレイヤー内の名前付きプロバイダーを検索し、空レイヤーでは空の結果を返す。`jdk.compiler` が解決された場合は Rust 製の `JavaCompiler` も取得できる。[モジュールパスの解決](../src/java/binary_archive/modules.rs) · [Java ServiceLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html#load(java.lang.ModuleLayer,java.lang.Class))

モジュール記述子を持たないモジュールパス上の JAR は、`Automatic-Module-Name` またはファイル名で識別する。自動モジュールを一つ解決すると同じパス上の自動モジュールも配備する。サービス宣言は `META-INF/services` から読み、公開コンストラクターで生成する。[Java ModuleFinder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleFinder.html)

アプリケーションの型参照とクラス階層の解決では、アーカイブとシステムモジュールを対象に可読性と公開・開放範囲を確認する。可読性は直接・推移依存と、配備に含まれた静的依存から求める。システムモジュールは対象リリースの記述子を使い、クラスパス起動には同じリリースの既定のブート構成を適用する。解決されなかったシステムモジュールの型は `Class.forName` の検索対象からも外す。クラス定義時の親クラス・親インターフェースへの動的なアクセス変更の反映、動的モジュールレイヤー、追加のシステムサービスと動的に定義されたプロバイダーは実装途上。[JVM のアクセス制御](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.4)

**✅ モジュールの実行時変更を実装・比較済み** [2 モジュールの比較](../tests/compare-module-updates.sh) で `addReads`、`addExports`、`addOpens`、`addUses` を Java 11・17・21・25 と照合した。起動時の記述子は変更せず、対象ローダーを区別して権限を記録する。リソース取得、リフレクション、サービスの検索に変更を反映する。

**✅ モジュールの権限変更と参照解決を比較済み** [比較テスト](../tests/compare-module-linkage.sh) で Java 11・17・21・25 の直接呼び出し、フィールド、オブジェクトと配列の生成、型判定、クラス定数、メソッドとフィールドのハンドル定数、初期化順を確認した。読み取りと公開の権限を段階的に追加しても、失敗済みの定数プール項目は最初の拒否理由を保持する。別のクラスからの初回参照には新しい権限を反映する。

**✅ メソッド参照と動的定数のモジュールアクセスを比較済み** [同じ 2 モジュールの比較](../tests/fixtures/ModuleLinkageProbe.java) でメソッド参照とコンストラクター参照、複数パッケージにまたがるメソッド型、動的定数の生成と再利用を Java 11・17・21・25 で確認した。メソッド型とクラス定数は別々に解決し、ブートストラップ引数と通常の命令が同じ定数プール項目を使う場合は結果を共有する。

**✅ モジュール照会のコードサイズ削減とサービス宣言の共有を確認済み** 共有ランタイムでは、読み取り権限・パッケージの公開範囲・サービス利用宣言のうち必要な表を本体の `javawc.module-graph.lz4.v1` にまとめる。動的クラス定義を含む配備物では 3 表すべてを保持する。Java 25 で同一 JAR を変更前後にコンパイルし、モジュール照会の例で 332,484 → 241,379 バイト、リフレクションを含む例で 1,666,912 → 1,562,729 バイトに縮小した。変更前の Wasm も新しいランタイムで実行し、OpenJDK と標準出力が一致した。数値は計測時の JAR に依存する。[計測スクリプト](../tests/measure-module-access.sh) は比較する CLI を引数で指定できる。`tests/compare-module-access-transfer.sh` では Java 25 で `Lookup.defineClass` により追加したクラスの `Module.canUse` を、クラスパスと名前付きモジュールの双方で照合した。

**✅ 動的に定義したクラスからのモジュールアクセス照会を比較済み** [比較テスト](../tests/compare-module-access-transfer.sh) で、元の JAR を移動した後の Wasm から `Lookup.defineClass` でクラスを追加し、別の Wasm インスタンスから渡されたモジュールの `canRead`、`isExported`、`isOpen` を OpenJDK 11・25 と照合した。クラスパス起動と名前付きモジュール起動で、起動オプションによる付与、無条件の公開、特定モジュールへの開放、自己アクセス、存在しないパッケージを確認した。リフレクションも同じアクセス判定を利用する。

**✅ Module.isNativeAccessEnabled の照会を比較済み** [モジュールのネイティブアクセス設定](../tests/compare-native-access.sh) を OpenJDK 21（プレビュー）と 25 で確認した。通常の起動と `ALL-SYSTEM` で解決した各モジュールの既定値、`--enable-native-access` による名前付き・無名モジュールの指定、実行可能 JAR と名前付きモジュール起動の違いを比較した。Java 25 の `Enable-Native-Access` 属性は `ALL-UNNAMED` のみ受理し、無効な値では終了コードと診断も照合した。`--transfer` では元の JAR を移動し、`Lookup.defineClass` で追加したクラスから起動時の設定を取得した。対象はモジュール属性の照会であり、任意の JNI ライブラリのロードは行わない。

**✅ 実行可能アーカイブの Add-Exports・Add-Opens を比較済み** [起動時のモジュールアクセス](../tests/compare-manifest-access.sh) を OpenJDK 11・17・21・25 で比較した。外側のマニフェストが指定したパッケージを無名モジュールに公開し、CLI オプションと併用できる。依存 JAR の属性、名前付きモジュール起動、不明なパッケージも検査した。動的クラス定義がない場合にも、Rust 側のリフレクションで必要なアクセス情報を Wasm に保持する。`AtomicInteger.value` の変更とモジュール照会の標準出力を確認した。Spring Boot Loader 4.2.0 の JAR・WAR は 17・21・25 で比較した。Java 11 の不正リフレクション警告は比較対象外。

`javawc-cli compile` とアーカイブを指定した `run` は、`--add-modules` で解決の起点を追加し、`--add-reads`、`--add-exports`、`--add-opens` を Wasm の生成に反映する。`setAccessible` と `trySetAccessible` は呼び出し元のモジュールを使って判定する。公開の追加は公開クラスの公開メンバーに作用し、開放の追加は非公開メンバーへのリフレクションにも作用する。[Java の起動オプション](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html#extra-options-for-java)

`Module.canRead`、`canUse`、`isExported`、`isOpen` は、バイナリ変換とリフレクションのアクセス判定に使う情報を Java コードから照会する。読み取りとパッケージアクセスに起動オプションを反映し、名前付きモジュールのパッケージには `ModulePackages` が宣言するリソース専用パッケージも含める。[Java Module](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html)

`ModuleLayer.boot()` は起動時に解決したモジュールと定義ローダーを `modules`、`findModule`、`findLoader` で返す。`Class.getModule()` と同じ `Module` オブジェクトを再利用し、ブートレイヤーの親は `ModuleLayer.empty()` とする。`configuration()` は解決済みのモジュールを `ResolvedModule` として返し、`reads()` で解決時の読み取り関係を照会できる。`--add-reads` は実行時の `Module.canRead()` に反映する。`ModuleReference` と `Module.getDescriptor()` は記述子を共有する。記述子から名前、open・automatic 属性、パッケージとサービスの `uses` を取得できる。配置先はシステムモジュールが `jrt:`、組み込みアーカイブが `javawc:` になる。動的な解決と残りの記述子 API は実装途上。[Java ModuleLayer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ModuleLayer.html) · [Java Configuration](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/Configuration.html)

アーカイブの名前付きモジュールと解決済みのシステムモジュールは、`ModuleReference.open()` で検索、列挙、ストリーム、`ByteBuffer` 用の `ModuleReader` を作る。クラスローダーと同じ埋め込みリソース表を使い、モジュール ID と対象リリースでエントリを選ぶ。標準型の仮想 `.class` は Rust ランタイムが登録した型とメンバーの宣言から生成し、Java 11 以降は `jrt:` URL を返す。`find()` が返した URI を URL に変換すると、そのエントリを開ける。システムモジュールの `module-info.class` はバージョン、修飾子、依存、公開・開放パッケージ、サービス宣言を保持する。クラス以外の標準リソースと汎用 URL ハンドラーは実装途上。[Java ModuleReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleReader.html) · [JVMS の Module 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.25)

`ModuleDescriptor.read` は `InputStream` と `ByteBuffer` からモジュール記述子を Rust で読み取る。`ModulePackages` がない場合は、指定されたパッケージ供給元を呼び出す。読み取った記述子と解決済みの記述子から、依存・公開・開放・サービス提供を型付きのオブジェクトとして取得できる。修飾子、公開・開放の相手先、サービス提供クラスの順序を保持し、バージョン解析と比較を Rust で行う。Java 21・25 では記述子と依存・公開・開放の `accessFlags()` を実装し、対象リリースとクラスファイル版ごとのフラグ定義を OpenJDK と照合した。記述子のビルダーは[比較済み](../tests/compare-module-builder.sh)。[Java ModuleDescriptor](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleDescriptor.html) · [Java AccessFlag](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AccessFlag.html)

例外のメッセージ、原因、抑制例外は同じ WasmGC オブジェクトに格納する。`getLocalizedMessage()` と `toString()` はアプリのオーバーライドを呼び出す。`initCause` は明示的な null も設定済みとして扱い、抑制を無効にした例外でも自己抑制と null を検査する。整数のゼロ除算、欠落したアーカイブクラス、初期化に失敗したクラスの再利用はメッセージを保持する。[例外の実装](../src/wasm/bytecode/exceptions/throwable.rs) · [Throwable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Throwable.html)

**✅ 実装・比較済み** `java.lang.ClassValue` はインスタンスごとに `Class` を弱キーとして値を保持する。異なるローダーが定義した同名のクラス、未初期化のクラス、配列、プリミティブ型、`null` の計算結果、失敗後の再計算を確認した。計算中の再帰呼び出しと別スレッドによる `remove` は対象バージョンの挙動に従う。Java 8・11・17・21・25 で `bash tests/compare-runtime.sh --class-value` を実行した。Java 25 では型変数、コンストラクターの可視性、メソッドの総称型宣言も [リフレクションで比較](../tests/fixtures/ClassValueMetadataProbe.java)した。[実装](../src/wasm/bytecode/language/class_value.rs) · [同名クラスと例外](../tests/fixtures/ClassValueProbe.java) · [スレッド間の競合](../tests/fixtures/ClassValueThreadsProbe.java)

**✅ クラス初期化の待機中に取得するスレッド情報を比較済み** `bash tests/compare-runtime.sh --initialization-wait` で Java 8・11・17・21・25 の初期化成功・失敗時の待機、割り込み状態、循環する初期化と通常のモニター競合を比較した。初期化待ちを `RUNNABLE` と表示し、内部の識別子を `ThreadMXBean` のロック情報、競合回数、デッドロック判定から除外する。Java 21・25 では待機中の仮想スレッドの表示も確認した。

**✅ スレッド表示と仮想スレッドでの初期化失敗を比較済み** `tests/compare-runtime.sh --thread-text` で Java 8・11・17・21・25 の `Thread.toString()` と状態を照合した。Java 21・25 では無名と名前付きの仮想スレッドで、初期化失敗後の再参照時にキャリア名が記録されることも確認した。協調スケジューラはキャリアを 1 本として扱う。

**✅ Class.forName 経由の初期化失敗を実装・比較済み** Wasm のスタック情報に標準ライブラリの呼び出し列を追加し、`forName0` の native フレームと `forName` の各オーバーロードを復元する。従来形式の Wasm も読み込める。`bash tests/compare-runtime.sh --initialization-traces` で [再帰初期化、失敗後の再アクセス、検索失敗時の Class とアプリのフレーム](../tests/fixtures/InitializationTraceProbe.java) を OpenJDK 8・11・17・21・25 と比較した。[モジュール情報](../tests/fixtures/PlatformFrameProbe.java) は 11・17・21・25 で各環境の java.base の記述子と照合した。行番号は参照ビルドに依存し、デバッグ情報のない Java 17 は Unknown Source になる。クラスローダー内部のフレームは次項で扱う。

**✅ 定数プールの解決失敗を再現する例外のスタックを比較済み** 解決失敗を記録した定数を再び使うと、その呼び出し位置で新しい例外を生成し、Java 17 以降では原因例外にも現在のスタックを設定する。[比較アプリ](../tests/fixtures/SymbolicLinkageProbe.java) でクラスリテラル、インスタンス・配列生成、キャスト、`instanceof`、静的フィールド・メソッド参照を検査した。`bash tests/compare-runtime-linkage.sh --symbolic <loader.jar>` で Java 8・11（Loader 2.7.18）、17・21（3.5.0）、25（4.2.0）の通常 JAR と Spring Boot 2 構成、計 15 構成で各 10 ケースを 2 回実行し、標準出力と例外の全文が OpenJDK と一致した。

**✅ 実行中のクラス定義失敗を比較済み** [比較アプリ](../tests/fixtures/RuntimeLinkageProbe.java) は起動後に受け取ったクラス名を `Class.forName` の 2 形式と `ClassLoader.loadClass` で検索する。クラス自体の欠落、親クラス・祖父クラス・インターフェースの欠落を区別し、原因例外と定義中のローダーのスタックを保持する。`bash tests/compare-runtime-linkage.sh <loader.jar>` で通常 JAR、Spring Boot の親委譲とアプリ内定義を比較した。Java 8・11（Loader 2.7.18）、17・21（3.5.0）、25（4.2.0）の計 15 構成、180 回の検索で標準出力と標準エラーが OpenJDK と一致した。Java 25 では既存の `--loader-delegation` も 2 件通過した。

**✅ 親ローダーへの委譲と検索失敗を実装・比較済み** [親ローダー](../src/wasm/bytecode/resource/delegation.rs) の `loadClass(name, false)` が null を返すか `ClassNotFoundException` を投げた場合は子の `findClass` を呼ぶ。その他の例外は呼び出し元へ伝える。`bash tests/compare-runtime.sh --loader-delegation` で [委譲先とロック](../tests/fixtures/LoaderDelegationProbe.java)、[検索失敗時のスタック、配列名、独自ローダーの不正な戻り値](../tests/fixtures/LoaderTraceProbe.java) を OpenJDK 8・11・17・21・25 と比較した。システム、プラットフォーム、親のないローダー、独自ローダーを対象とし、Spring Boot 独自のフレームは後述の起動テストで検証した。

**✅ 隠しクラスの初期化失敗を実装・比較済み** [比較テスト](../tests/compare-hidden-initialization.sh) で OpenJDK 17・21・25 と照合した。同一の仮想クラスから通常と `STRONG` の 2 定義を作り、初期化失敗後の `Method.invoke` と `Lookup.ensureInitialized` で `NoClassDefFoundError` が定義ごとの名前を示すこと、原因の同一性、初期化回数、二次元配列の名前と要素型を確認した。

**✅ Lookup.ensureInitialized の例外スタックを比較済み** [比較アプリ](../tests/fixtures/LookupInitializationTraceProbe.java) で null、プリミティブ型、配列型、アクセス拒否、初回の初期化失敗と再試行を検査した。Java 17・21・25 の OpenJDK と原因例外を含む各フレームが一致した。`bash tests/compare-runtime.sh --lookup-class` と `--initialization-failure` で確認できる。

アーカイブのクラス初期化に失敗すると、初回は元の `Error`、または元の例外を原因とする `ExceptionInInitializerError` が伝わる。後続の `NoClassDefFoundError` は Java 17・21・25 ではクラスごとに原因オブジェクトを共有し、初期化スレッド名、元の例外型・詳細メッセージ・スタックを保持する。Java 8・11 では原因を未設定のままにする。親クラスの初期化失敗、待機スレッドへの伝播、`getStackTrace()` を上書きした例外を OpenJDK と照合した。[初期化処理](../src/wasm/bytecode/link.rs) · [OpenJDK の初期化失敗の保持](https://raw.githubusercontent.com/openjdk/jdk/jdk-25%2B36/src/hotspot/share/classfile/javaClasses.cpp)

**✅ 引数の型によるメソッド検索の絞り込みを比較済み。** `Class.getMethod` と `getDeclaredMethod` の直前で作った `Class[]` の型と順序が確定していれば、クラスや名前の候補と組み合わせて呼び出し先を絞る。戻り値で絞らず、共変戻り値とブリッジメソッドを維持する。`tools/low-load bash tests/compare-runtime.sh --branch-reflection` の[比較アプリ](../tests/fixtures/MethodParametersLookupProbe.java) で、継承、インターフェイスの既定メソッド、非公開メソッド、配列の書き換えと生成したフレーム数を確認した。Java 21・25 で OpenJDK の出力と一致した。Java 25 で同一 JAR の Wasm は 3,312,508 バイトから 3,035,060 バイトに減った。

**✅ 比較済み** [分岐で選ぶクラスと名前](../tests/fixtures/BranchReflectionProbe.java) は、前方分岐の合流地点でスタックとローカル変数の候補を統合する。全経路で候補が判明し、合流後の値ごとに64件以内なら、コンストラクターや継承メソッドの探索に使う。[実行時引数、ループの戻り辺、例外ハンドラー](../tests/fixtures/BranchReflectionFallbackProbe.java) では不確かな候補で検索範囲を限定しない。`bash tests/compare-runtime.sh --branch-reflection` で OpenJDK 8・11・17・21・25 と比較した。Java 25 設定で同じ前者の JAR から生成した Wasm は 32,968,674 バイトから 3,382,347 バイトになった。

**✅ 比較済み** [メソッド名とフィールド名の選択](../tests/fixtures/MemberNameSelectionProbe.java) では、分岐や最大32要素の文字列リテラル配列から候補を求め、リフレクションとメソッドハンドルの探索範囲を絞る。継承メンバーを保持し、引数の型が確定していない場合は同名のオーバーロードも保持する。拡張 for 文の参照コピーも追跡し、[配列の書き換え、外部への受け渡し、再代入](../tests/fixtures/MemberNameEscapeProbe.java) がある場合は配列による限定を解除する。`bash tests/compare-runtime.sh --member-names` で OpenJDK 8・11・17・21・25 と出力が一致した。Java 25 設定で前者の同一 JAR から生成した Wasm は 32,961,069 バイトから 3,487,763 バイトになった。

**✅ リフレクションでの型欠落を比較済み** [配備時にリンクしたクラス](../src/wasm/bytecode/reflection/resolution.rs) と [別のローダーで定義したクラス](../tests/fixtures/ReflectionLinkageLoader.java) で、公開範囲、継承、配列、宣言例外、型消去、コンストラクターのオーバーロードを比較した。宣言例外は定数プールのクラス参照として解決し、同じ参照の解決に再び失敗した場合、Java 8・11 では原因が `null`、17・21・25 では `ClassNotFoundException` になる。Java 8 の公開メソッド検索は親クラスの検索結果を優先し、列挙では先にインターフェースをたどる。Java 11 以降は親クラスに一致するメソッドがあっても子クラスの直接のインターフェースを確認する。異なる経路で異なる型が欠ける場合を含む [45 ケース](../tests/fixtures/ReflectionLinkageProbe.java) を `bash tests/compare-runtime.sh --reflect-linkage` と `bash tests/compare-runtime.sh --defined-reflect-linkage` で検証し、各世代の OpenJDK と単体の Wasm の出力が一致した。

**✅ 定数プールの解決失敗を共有・比較済み** [同じ例外型を宣言とクラスリテラルで使う比較](../tests/fixtures/ReflectionCacheProbe.java) を `bash tests/compare-runtime.sh --reflection-cache` で実施した。OpenJDK 8・25 と同じく、コンストラクター検索と `ldc` のどちらを先に実行しても、失敗後に対象の型を定義しただけでは同じ参照を再解決しない。別のローダーでは解決に成功し、同名の型を 3 つのローダーで定義してもコンストラクターの引数型の同一性を区別できた。

**✅ VarHandle による静的フィールドの初期化を比較済み** `tests/compare-runtime.sh --var-handle-initialization` で Java 11・17・21 の取得時と Java 25 のアクセス時の初期化を照合した。継承フィールド、`unreflectVarHandle`、初期化失敗と再参照を含む。Java 25 では [比較用コードの生成](../tests/fixtures/GenerateVarHandleModes.java) により、プリミティブ 8 型と `String` の静的フィールドに対する 31 モード、計 279 件の例外とスタックを照合した。非対応操作の例外メッセージには Java 25 で操作名を含める。`final` フィールド、配列、バッファの非対応操作も 4 バージョンで比較した。

**✅ MethodHandles.varHandleInvoker・varHandleExactInvoker を比較済み** `bash tests/compare-runtime.sh --var-handle-invoker` で OpenJDK 11・17・21・25 と比較した。整数配列の全 31 モード、対象の切り替え、静的フィールドの更新、型変換、未対応モード、null、253～255 引数スロットの境界を確認した。11 では呼び出しごとに新しいハンドルを作成し、17・21・25 では型・モード・呼び出し方式ごとに再利用する。17 以降では厳密呼び出し設定の VarHandle を通常の invoker に渡した場合の型検査も比較した。

**✅ VarHandle.toMethodHandle を比較済み** `bash tests/compare-runtime.sh --var-handle-method` で OpenJDK 11・17・21・25 と比較した。整数配列で全 31 モードを確認し、静的・インスタンスフィールド、バイト配列と直接バッファのビュー、非対応モードの呼び出し時例外も確認した。17 以降では厳密呼び出し用の VarHandle から生成したハンドルの `bindTo` と `asType` も比較した。メモリ順序は既存の協調実行モデルに従う。

<a id="scope-workers"></a>

**✅ VarHandle のメモリフェンス 5 メソッドを実装・呼び出し確認済み** `tests/compare-runtime.sh --var-handle-fence` で Java 11・17・21・25 の直接呼び出し、修飾子、戻り値型とリフレクション経由の呼び出しを確認した。Rust のアトミックフェンスを使用する。比較には協調スケジューラを使った。[残課題「ゲスト Java の並列実行」](#todo-workers)。

**✅ MethodHandle 経由のクラス初期化失敗を比較済み** `bash tests/compare-runtime.sh --handle-initialization` で Java 8・11・17・21・25 の同一 JAR を照合した。`Lookup` と `ldc` の両方で静的フィールドの読み書き、静的メソッド、コンストラクターを呼び出し、初回失敗と再参照時のスタックを比較した。静的メソッドの実行前に行う初期化と、メソッド本体から別のクラスを初期化する場合を区別する。行番号は比較用 OpenJDK のビルドに依存する。

**✅ 抽象クラスと列挙型のコンストラクター呼び出しを OpenJDK 8・11・17・21・25 と比較済み** [比較アプリ](../tests/fixtures/DefinedConstructionProbe.java) は同一クラスファイルをアーカイブと独自の ClassLoader から読み込む。各バージョンで引数不足・型違い・正しい引数の計12件を照合し、初期化せずに抽象クラスは `InstantiationException`、列挙型は専用メッセージ付きの `IllegalArgumentException` を返すことを確認した。[比較スクリプト](../tests/compare-defined-validation.sh) の `--construction` で再実行できる。

**✅ 動的クラスのフィールドアクセスと初期化順序を OpenJDK 8・11・17・21・25 と比較済み** [比較アプリ](../tests/fixtures/DefinedFieldOrderProbe.java) は独自 ClassLoader で2クラスを定義する。各12件で、アクセス検査を省略した null への書き込み、型違いのインスタンス、正常な読み書き、初期化失敗の原因と静的フィールド経由の再試行を照合した。Java 21・25 はアクセス検査後にインスタンスフィールドの宣言クラスを初期化する。Java 8・11・17 は不正なインスタンスへのアクセスでは初期化しない。[比較スクリプト](../tests/compare-defined-validation.sh) の `--field-order` で再実行できる。

**✅ 動的クラスの初期化順序を OpenJDK 8・11・17・21・25 と比較済み** [比較アプリ](../tests/fixtures/DefinedAccessorOrderProbe.java) で独自の ClassLoader が JAR 内のバイナリリソースから3クラスを定義する。同一 JAR で各9件の初期化出力、例外の型、再試行結果を照合した。Java 8 は呼び出し先の null 検査前にクラスを初期化し、Java 11 以降はアクセス検査を省略した場合のみこの順序となる。全バージョンでメソッドとコンストラクターの引数検査前に初期化する。[比較スクリプト](../tests/compare-defined-validation.sh) の `--order` で再実行できる。

**✅ 動的クラスの初期化と引数検査の順序を OpenJDK 21・25 と比較済み** [初期化比較](../tests/fixtures/DefinedInitializationProbe.java) の11回の呼び出しで、例外と原因のメッセージ、スタックフレームを照合した。メソッドの引数不足、コンストラクターの型違い、初期化失敗後の不正な呼び出し先、アクセス検査の有無による null の扱いを含む。この例外履歴の比較は Java 21・25 が対象。

**✅ 動的クラスの初期化失敗と再試行を比較済み** [DefinedInitializationProbe](../tests/fixtures/DefinedInitializationProbe.java) で `Lookup.defineClass` により定義したクラスを `Method.invoke`、`Constructor.newInstance`、`Class.forName` から初期化した。初回の `ExceptionInInitializerError` または `AssertionError` と再試行時の `NoClassDefFoundError` について、原因を含む例外メッセージと全フレームが OpenJDK 21・25 と一致した。[比較スクリプト](../tests/compare-defined-validation.sh) の `--initialization` で実行できる。

**✅ 動的クラスから伝わる例外の履歴を比較済み** [DefinedValidationProbe](../tests/fixtures/DefinedValidationProbe.java) を 26 件に拡張し、OpenJDK 21・25 と照合した。動的 Wasm のソース位置を登録し、メソッドとコンストラクター内で生成された例外がアプリケーションに戻るまでの行番号を確認した。呼び出し元で作成した例外を再送出した場合のオブジェクトの同一性と、`InvocationTargetException` と原因例外の独立した履歴も一致した。

**✅ 実行時に定義したクラスのリフレクション引数検査を比較済み** [比較テスト](../tests/compare-defined-validation.sh) で `Lookup.defineClass` から読み込んだクラスのコンストラクターとメソッドを呼び出した。型違い、引数の過不足、アクセス検査の有無による null の扱い、正常な拡大変換など各 22 件の出力が OpenJDK 21・25 と一致した。複数の引数が同時に不正な場合の報告順は [互換性の注意点](COMPATIBILITY.md) に記載した。

**✅ リフレクションの引数変換を比較済み** [ReflectValidationProbe](../tests/fixtures/ReflectValidationProbe.java) を 35 件に拡張し、OpenJDK 21・25 と照合した。8 種類のプリミティブ型への null、正常な拡大変換、数値の縮小や参照型の不一致を検査した。`Constructor.newInstance` が保持する `ClassCastException` と `Method.invoke` での原因の有無、メッセージ、原因を含むスタックトレースが一致した。

**✅ リフレクションの引数個数とレシーバー検査を比較済み** [ReflectValidationProbe](../tests/fixtures/ReflectValidationProbe.java) の 14 件を OpenJDK 21・25 と照合した。引数配列が null の場合、引数の過不足、レシーバーの型違い、アクセス検査を省略する前後の null、メソッドとコンストラクター本体が投げる `ClassCastException` と `NullPointerException` について、例外の詳細、原因とスタックトレースが一致した。

**✅ コンストラクターの例外履歴を比較済み** [ReflectConstructorTraceProbe](../tests/fixtures/ReflectConstructorTraceProbe.java) で `Constructor.newInstance`、`Class.newInstance`、コンストラクターの入れ子、`Method.invoke` 経由の生成を検査した。原因例外と `InvocationTargetException` の全フレームが OpenJDK 21・25 と一致した。クラス初期化とメンバー検索を含む `--reflect-initialization` の各 4 件も通過した。

**✅ リフレクションからの初期化失敗と再参照を比較済み** [ReflectInitializationTraceProbe](../tests/fixtures/ReflectInitializationTraceProbe.java) で Java 8・11・17・21・25 のフィールド読み書き、メソッド呼び出し、コンストラクター、`Class.newInstance()` からの初期化失敗を確認した。初回と再参照時のスタックを照合し、呼び出し先の本体で起きた別クラスの初期化失敗と区別した。ソース位置は比較用 OpenJDK のビルドに依存する。`Class.newInstance()` の暗黙のコンストラクター検索にもコンパイル時に判明した候補を利用する。

**✅ 比較済み** [リフレクションによる初期化](../tests/fixtures/ReflectInitializationProbe.java) と [メンバークラスの参照](../tests/fixtures/MemberLiteralLookupProbe.java) を OpenJDK 8・11・17・21・25 と比較した。通常のアクセス検査と `setAccessible(true)`、null レシーバー、引数変換エラー、初期化失敗後の再呼び出しで初期化の順序と例外・原因の型を確認した。アーカイブの同一ローダーで定義されるメンバークラスのリテラルは、定数プールの実行時解決を保ち、反射検索の候補を宣言クラスと必要な祖先に絞る。継承メソッド、インターフェースの定数とデフォルトメソッド、欠落クラスの再参照も `bash tests/compare-runtime.sh --reflect-initialization` で確認できる。

**✅ 実装・比較済み** [暗黙の NullPointerException の詳細](../tests/fixtures/NullDetailProbe.java) を Java 17・21・25 で生成する。フィールド、配列、メソッド呼び出し、同期ブロック、`throw null` について基本ブロック内の値の出所を追跡し、利用可能な場合は `LocalVariableTable` の名前を使う。初期化失敗時の保存メッセージから暗黙の詳細を除き、修正 UTF-8 のバイト上限を適用する。`bash tests/compare-runtime.sh --null-detail` で、引数評価の順序、長い日本語の例外メッセージとスレッド名、Java 8・11 の従来動作を含め、対象 5 バージョンで `javac -g` と `-g:none` の両方が OpenJDK と一致した。

**✅ 比較済み** [分岐後の NullPointerException](../tests/fixtures/NullFlowProbe.java) では、前方分岐の全経路で同じ命令が生成した値に限り、原因となる式の情報を引き継ぐ。同名の変数を別の命令で読み込んだ場合は名前を省く。引数への代入は到達する経路だけに反映し、例外ハンドラーでは新しいスタックから追跡を始める。フィールドと配列の表示は最大 5 段とした。`bash tests/compare-runtime.sh --null-flow` で条件式、switch、ループ、catch を含む 20 ケースを対象 5 バージョンの OpenJDK と比較し、`-g` と `-g:none` の両方で一致した。

**✅ 初期化失敗時の原因取得と同期を比較済み** [例外の比較](../tests/fixtures/ThrowableCauseProbe.java) と [仮想クラスの比較](../tests/compare-throwable-declarations.sh) で Java 8・11・17・21・25 の `getCause()` の宣言元、修飾子、呼び出し結果を確認した。`ExceptionInInitializerError` など 4 型は Java 8・11 で独自に宣言し、17 以降は `Throwable` から継承する。初期化に失敗したときの例外のモニターを保持し、別スレッドの `getCause()`、`addSuppressed()`、`getSuppressed()` の待機状態を照合した。

**✅ 完了** [初期化失敗の比較](../tests/fixtures/InitializationFailureProbe.java) で原因の共有、`initCause` の可否、独自の `getStackTrace()` が配列や null を返す場合と例外を投げる場合を Java 8・11・17・21・25 で確認した。再検証は `bash tests/compare-runtime.sh --initialization-failure`。

**✅ クラス初期化中の再アクセス**　[比較テスト](../tests/fixtures/InitializationReentryProbe.java)で OpenJDK 8・11・17・21・25 と照合した。親の初期化中に子が読み取る設定済みの値と既定値、親の失敗後も残る子の状態、例外の `getStackTrace()` からの再アクセスを確認した。空メッセージ、暗黙の NullPointerException、スタック記録を無効にした Error、長い日本語のメッセージとスレッド名で再試行時の原因も比較した。

**✅ 比較済み** `--initialization-failure` に[インターフェイスの初期化順序と失敗](../tests/fixtures/InterfaceInitializationProbe.java)を追加した。共通の親を持つインターフェイス、非公開のインスタンスメソッドと静的メソッドの違い、途中の失敗で後続の初期化が止まること、子クラス・親クラス・失敗したインターフェイスを再度参照したときの例外と原因のスタックトレースを OpenJDK 11・17・21・25 と比較した。

**✅ 継承をまたぐクラス初期化の最適化を比較済み** リンク後に親クラスとデフォルトメソッドを持つインターフェースの初期化をたどる。パッケージ名の登録だけが残る場合は登録順を保ち、不要な状態検査・モニター・例外処理を省く。[比較テスト](../tests/compare-init-chain.sh) で別 JAR に親クラスを置いたアプリを通常 JAR・WAR・Spring Boot 形式の `--entry` で実行し、Java 8・11・17・21・25 の計 15 組で OpenJDK と一致した。Java 25 のこの例では生成 Wasm が各 500 バイト縮小した。初期化失敗の再参照と、Java 25 の BootPackageProbe の入れ子 JAR での 3 種類の読み込み順も確認した。

**✅ 実装済み** リンク後に処理が空と確定したクラス初期化関数への直接呼び出しを Wasm の出力時に省く。検証、実行時定義クラスの準備、パッケージ登録、定数の設定が必要な場合は呼び出しを残す。関数参照とリンク時の依存関係は保持する。

バイナリ経路の `getStackTrace` は Wasmtime の呼び出しフレームを、コンパイル時に取り込んだクラスファイルの `SourceFile` と `LineNumberTable` に対応付ける。作成時に取得したスナップショットは再送出でも保持される。`fillInStackTrace` で更新でき、`setStackTrace` と取得時は配列をコピーする。コンパイル済み Java メソッドのフレームを扱う。Rust ランタイムが実装するメソッドのフレームは実装途上。[フレーム取得](../src/runtime_cli/archive/stack_trace.rs) · [クラスファイル仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.12)

バイナリ経路の `printStackTrace` は、標準エラー、Java の `PrintStream`、Servlet 応答の `PrintWriter` に出力する。抑制例外と原因の順序を保ち、共通する末尾フレームと参照が循環する箇所を OpenJDK と同じ形式で表示する。[例外の出力](../src/wasm/bytecode/stack_trace/print.rs) · [OpenJDK の Throwable](https://raw.githubusercontent.com/openjdk/jdk/jdk-25%2B36/src/java.base/share/classes/java/lang/Throwable.java)

**✅ 継承した main の選択と起動を比較済み** `bash tests/compare-inherited-main.sh` で親クラスとインターフェースから継承する起動メソッドの選択、初期化順、インスタンスの生成、エラーに示す宣言元を検査した。Java 8・11・17・21・25 と Java 21 の `--enable-preview` で各 8 件の標準出力、標準エラー、終了コードが OpenJDK と一致した。Java 25 では `tests/compare-runtime.sh` の `--launch-selection` と `--launch-signatures` も計 27 件通過した。

**✅ Java 25 の起動時に継承した main の競合と再抽象化を比較済み** [コンパイル後にインターフェースを差し替えた JAR](../tests/fixtures/main-change/UpdatedMain.java) を追加した。コンストラクターで登録したハンドラーに届く `IncompatibleClassChangeError` と `AbstractMethodError` のメッセージを含め、[起動比較](../tests/compare-inherited-main.sh) の計 10 件で標準出力、標準エラー、終了コードが OpenJDK 25 と一致した。

**✅ JAR 起動時の未捕捉例外を実装・比較済み** [ランチャー](../src/wasm/bytecode/command.rs) は通常の JAR で起動クラスの初期化やコンストラクターに失敗すると、その時点のスレッド名を出力し、例外の `printStackTrace()` を呼ぶ。`main` に入った後はワーカーと同じ[ハンドラー選択処理](../src/wasm/bytecode/threads.rs)を使い、個別ハンドラー、スレッドグループ、デフォルトハンドラーを考慮する。ハンドラー自身の例外は再配送せず標準エラーへ報告する。起動時と `main` の失敗は終了コード 1 を返す。`bash tests/compare-runtime.sh --uncaught-launch` で [同じ JAR](../tests/fixtures/UncaughtLaunchProbe.java) の標準出力・標準エラー・終了コードを OpenJDK と javawc-cli/Wasmtime で比較した。Java 8・11・17・21・25 の各 8 件と Java 25 のインスタンス起動 1 件が一致した。

**✅ Spring Boot の例外配送を実装・比較済み** `Start-Class` の初期化失敗はそのまま、起動メソッド本体から出た例外は `InvocationTargetException` に包んでハンドラーに渡す。[比較テスト](../tests/compare-boot-failure.sh) は Spring Boot Loader 4.2.0 の JarLauncher・WarLauncher・PropertiesLauncher と OpenJDK 17・21・25 を使い、[ネストした JAR で発生する例外](../tests/fixtures/boot/BootFailureProbe.java)の同一性、抑制例外、先頭フレーム、初期化失敗を検証した。計 36 件で標準出力、標準エラー、終了コードが一致した。

**✅ Spring Boot 起動時のスタックトレースを実装・比較済み** [起動処理](../src/wasm/bytecode/command/boot.rs) は、配備物のローダーから呼び出し位置と行番号を読み取り、初期化、起動メソッド、例外のラップに対応する JDK の反射処理のフレームを記録する。[比較テスト](../tests/compare-boot-traces.sh) で Spring Boot Loader 4.2.0 の JarLauncher・WarLauncher・PropertiesLauncher と外部ディレクトリ付き PropertiesLauncher を OpenJDK 17・21・25 で検証した。アプリとネストした JAR からの検索失敗、未捕捉例外の標準エラー、終了コードを比較した。外部ディレクトリのリソースは元の配備物を移動してから Wasm で読み取った。

**✅ Spring Boot の間接依存が欠ける場合を比較済み** クラス定義中に親型が見つからないときは、定義を待つクラスの段数と親ローダーへの委譲を例外のスタックトレースに反映する。起動クラス自体と宣言メソッドの型の両方を検査した。[起動テスト](../tests/compare-boot-main.sh) で Loader 2.7.18（Java 8・11）、3.5.0（17・21）、4.2.0（25）の各 20 件、追加 30 件を含む計 100 件で標準出力・標準エラー・終了コードが OpenJDK と一致した。

**✅ Spring Boot の宣言メソッドの型解決を比較済み** `Start-Class` の初期化前に、非公開を含む宣言メソッドの引数・戻り値・宣言例外を解決する。親クラスだけが欠落型を参照する場合は起動できる。配列の型記述子と原因例外の要素型名を区別し、起動クラスの定義ローダーに応じてスタックトレースを生成する。`bash tests/compare-boot-main.sh <loader.jar>` で Loader 2.7.18（Java 8・11）、3.5.0（17・21）、4.2.0（25）を使い、追加 30 件を含む計 70 件で標準出力・標準エラー・終了コードが OpenJDK と一致した。

**✅ Spring Boot 起動時のクラス検索失敗を比較済み** [起動テスト](../tests/compare-boot-main.sh)では、起動クラスが見つからない場合の `ClassNotFoundException` と、アプリの親クラスや[実装インターフェース](../tests/fixtures/boot/BootInterfaceProbe.java)が欠けた場合の `NoClassDefFoundError` を Wasm 実行時に確認した。後者では原因例外にドット区切りのバイナリ名を残し、定義失敗のメッセージにはスラッシュ区切りの内部名を使う。Loader 2.7.18（Java 8・11・25）、3.5.0（17・21）、4.2.0（25）で起動処理の計48ケースを OpenJDK と比較した。破損した起動クラスはコンパイル時に検出する。

**✅ Spring Boot 旧版の起動と例外を比較済み** 同じ[比較テスト](../tests/compare-boot-traces.sh)で Loader 2.7.18（OpenJDK 8・11・25）と 3.5.0（17・21・25）を検証した。2.7 の `MainMethodRunner` と `LaunchedURLClassLoader`、3.5 の `JarUrlClassLoader` の呼び出し位置を復元する。引数なしの `main()` だけを宣言した場合、2.7.18 と 3.5.0 では実行時に `NoSuchMethodException` が発生し、4.2.0 では起動する。

**✅ Java 8 のリソース検索を修正・比較済み** [Class.getResource と getResourceAsStream](../src/wasm/bytecode/resource/loader.rs) はブートストラップクラスの場合だけシステムローダーに委譲し、アプリのクラスとその配列は定義元の検索範囲を使う。Loader 2.7.18 で親アーカイブ、アプリ、ネストした JAR、外部ディレクトリのリソースの可視性を確認した。

バイナリ経路の文字列連結は Java 9 以降の `StringConcatFactory` と Java 8 の `StringBuilder` を扱う。固定レシピの定数が文字列と数値だけならコンパイル時にまとめ、実行時は演算項を順番に変換して UTF-16 の結果配列を一度だけ割り当てる。[文字列連結の変換](../src/wasm/bytecode/concat.rs) · [StringConcatFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/StringConcatFactory.html)

**✅ 実装・比較済み** `Object.toString()` は実行時クラス名と仮想呼び出しの `hashCode()` を使う。Java 21・25 で利用できる `Objects.toIdentityString()` は、上書きされた `hashCode()` と `toString()` を呼ばずに `System.identityHashCode()` を使う。通常のオブジェクト、配列、上書きのあるクラス、`null` を OpenJDK 21・25 と比較した。[比較用アプリ](../tests/fixtures/IdentityTextProbe.java)

**✅ 実装・比較済み** WasmGC 配列の同一性ハッシュを Wasmtime ストアごとに弱参照で管理する。コピー GC 後は生存する配列の検索用索引を再構築し、Java に返す値を維持する。Java 8・11・17・21・25 の `--array-identity` で同じ長さの配列128個、3回の GC 後の `IdentityHashMap` 検索、弱参照だけが残った配列の回収を比較した。[ランタイム](../src/runtime_cli/archive/array_classes.rs) · [比較用アプリ](../tests/fixtures/ArrayIdentityProbe.java)

**✅ 文字列連結のレシピ検査を OpenJDK 11・17・21・25 と比較済み。** `bash tests/compare-runtime.sh --concat-recipes` で [13 ケース](../tests/fixtures/ConcatRecipeProbe.java) を各 2 回実行し、定数の文字列化順序、引数・定数の過不足、`null`、例外原因とメッセージを確認した。

**✅ 文字列連結の呼び出し型と引数の検証を比較済み。** `bash tests/compare-runtime.sh --concat-types` で [14 ケース](../tests/fixtures/ConcatTypeProbe.java) を各 2 回実行し、OpenJDK 11・17・21・25 と比較した。戻り値の互換性、200・201・202 スロット、レシピの欠落、余分な静的引数、`BootstrapMethodError` の原因と再実行時の扱いを確認した。動的定数の `toString()` と型検査の順序は Java 11 と 17 以降で異なる。

**✅ 実装・比較済み** `makeConcatWithConstants` のレシピ自体が動的定数の場合と、定数に `Class`、`MethodType`、`MethodHandle`、動的定数を使う場合を扱う。動的定数は定数プールの項目ごとに解決し、文字列化した値は各 `invokedynamic` 命令で再利用する。クラスリテラル取得時の初期化の有無、解決と文字列化の順序、空レシピ、`null`、引数の個数の不一致、失敗後の再実行を OpenJDK 11・17・21・25 と比較した。再現には JDK 25 で `bash tests/compare-runtime.sh --concat-constants` を実行する。[比較用アプリ](../tests/fixtures/ConcatConstantProbe.java) · [クラスファイル生成](../tests/fixtures/WriteConcatSites.java)

浮動小数点の十進表記は対象リリースで切り替える。Java 8・11・17 の変換は `FloatingDecimal` の丸め境界を Rust で再現し、`Float` と `Double` の文字列化、`Formatter`、連結、コンパイル時の定数評価、Jakarta JSON の数値生成で共有する。`1e23`、非正規数、2 のべき乗とその隣接値を含む274,435個のビットパターンを Java 8・11・17・21・25 の OpenJDK と比較した。[Rust の変換](../src/wasm/strings/legacy.rs) · [OpenJDK 17 の FloatingDecimal](https://raw.githubusercontent.com/openjdk/jdk17u/jdk-17.0.17%2B10/src/java.base/share/classes/jdk/internal/math/FloatingDecimal.java)

**✅ メソッド参照のリンク失敗を比較済み** [比較テスト](../tests/compare-lambda-linkage.sh) で型やメソッドの欠落、コンストラクター削除、静的・インスタンス間の変更、非公開化を OpenJDK 8・11・17・21・25 と照合した。通常のラムダ本体とメソッド参照の失敗時点、直列化可能な参照、初回と再実行の例外と原因を確認した。

**✅ ラムダの共変戻り値とブリッジを比較済み** `bash tests/compare-lambda-evolution.sh --bridge` で戻り値が `String` と `Object` の 2 つのインターフェースから同じラムダを呼び出し、宣言メソッドの修飾子を照合。追加メソッドの `isBridge()` は OpenJDK 8・11・25 で真、17・21 で偽。

**✅ ラムダの型階層変更を比較済み** [差し替えテスト](../tests/compare-lambda-evolution.sh) で親クラスと実装インターフェースを除去し、束縛済み・未束縛のレシーバー、配列、引数、ジェネリクスの消去前後の型を全 5 版で照合。Java 17・21・25 では関数型・マーカーインターフェースが `sealed` に変わったとき、毎回 `InternalError` と原因の `IncompatibleClassChangeError` を確認。VM 固有の隠しクラス識別子は正規化して比較し、javawc の識別子は再試行時に同じ値になる場合がある。

**✅ 配備時の関数型インターフェース差し替えを比較済み** [比較テスト](../tests/compare-lambda-evolution.sh) でメソッド削除、静的化、デフォルトメソッド化、通常クラスへの差し替えを全 5 版で照合した。関数型・マーカーインターフェースが通常クラスに変わった場合の `BootstrapMethodError` と `LambdaConversionException`、再実行時の原因の有無、同例外の 5 コンストラクターを確認した。

`LambdaMetafactory` と `altMetafactory` は、ラムダとメソッド参照をキャプチャ用フィールドを持つ WasmGC クラスに変換する。キャプチャのない呼び出し位置はインスタンスを再利用する。コンストラクター、通常の仮想呼び出し、型消去後の実引数のキャスト、ボックス化、追加インターフェースとブリッジを扱う。任意のブートストラップの実行は実装途上。[ラムダの変換](../src/wasm/bytecode/lambda.rs) · [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

**✅ 実装・比較済み** 直列化可能なラムダとメソッド参照に `writeReplace` を生成し、`SerializedLambda` の復元をリンク済みのキャプチャ元クラスの `$deserializeLambda$` に委ねる。キャプチャするオブジェクトはランタイムが直列化に対応している型に限る。[相互運用テスト](../tests/fixtures/SerializedLambdaProbe.java) でプリミティブ 8 型、文字列、キャプチャなしのメソッド参照、同一参照の再利用を検証した。OpenJDK 8・11・17・21・25 と各プロファイルの Wasmtime 間でストリームを双方向に交換し、復元後の呼び出し結果が一致した。[メタデータの比較](../tests/fixtures/LambdaMetadataProbe.java) では反射呼び出しと配列の防御的コピーも確認する。

**✅ 実装・比較済み** `Consumer`・`BiConsumer`・プリミティブ型の Consumer の `andThen`、単項演算子の `identity` とプリミティブ型の合成、`BiFunction.andThen`、`BinaryOperator.minBy/maxBy` を WasmGC で実行する。[比較アプリ](../tests/fixtures/FunctionalCompositionProbe.java) で呼び出し順、例外時の中断、同順位での先頭要素の選択、リフレクションの型引数を確認した。`bash tests/compare-runtime.sh --functional-composition` で OpenJDK 8・11・17・21・25 と各プロファイルの出力が一致した。

**✅ Scanner の文字列入力を比較済み** [正規表現の比較](../tests/compare-scanner-pattern.sh) と既存の ScannerProbe で OpenJDK 8・11・17・21・25 と照合した。String・Pattern を指定した hasNext と next、真偽値、match() のキャプチャと位置、失敗後の再読み取りを確認した。

**✅ Scanner の逐次読み取りを比較済み** [比較テスト](../tests/compare-scanner-stream.sh) で Readable と InputStream を OpenJDK 8・11・17・21・25、Charset 指定を 11・17・21・25 と照合した。入力の遅延読み取り、分割された UTF-8・CRLF・区切り、長いトークン、ioException() と close() を確認した。

**✅ 最小値・最大値・畳み込みのコレクターを実装・比較済み** [比較テスト](../tests/compare-reducing-collectors.sh) で `minBy`、`maxBy`、`reducing` の 3 種のオーバーロードについて、空入力、同順位、null、部分結果の結合、`groupingBy` との組み合わせを OpenJDK 8・11・17・21・25 と照合した。

**✅ 変更不可のコレクションを返すコレクターを実装・比較済み** [比較テスト](../tests/compare-unmodifiable-collectors.sh) で `toUnmodifiableList`、`toUnmodifiableSet`、`toUnmodifiableMap` の 2 形式を OpenJDK 11・17・21・25 と照合した。変更禁止、重複キー、null、部分結果の結合、グループ化を確認した。

**✅ SplittableRandom のシード指定と分割を比較済み** [比較テスト](../tests/compare-splittable-random.sh) で Java 8・11・17・21・25 の生成列、範囲指定、分割後の親子と数値ストリームを確認した。シード無指定の場合、最初の無引数生成時に `java.util.secureRandomSeed` が true ならホストの乱数 8 バイト、それ以外は時刻を初期値に使う。以降はカウンターを進める。明示したシードはこの設定の影響を受けない。Java 11 以降の `nextBytes`、Java 17 以降の `split(source)` と遅延生成する `splits`・`rngs` も比較した。

**✅ 名前による乱数生成器の選択を比較済み** [比較テスト](../tests/compare-random-generator-factory.sh) で Java 17・21・25 の `Random`、`SplittableRandom`、`SecureRandom` のファクトリ、シード指定、特性、例外を確認した。

**✅ 既定の乱数生成器を比較済み** Java 17・21・25 の `RandomGeneratorFactory.getDefault()` と `RandomGenerator.getDefault()` で `L32X64MixRandom` を選択する。[比較テスト](../tests/compare-l32x64-mix-random.sh) で整数・バイト配列のシード、範囲指定、分割後の乱数列を確認した。分割用の値を求める乗算は Java 17 で符号付き、21・25 で符号なしに切り替える。

**✅ L64X128MixRandom、L64X128StarStarRandom、L64X256MixRandom、L64X1024MixRandom を比較済み** [比較テスト](../tests/compare-l64x128-mix-random.sh) で Java 17・21・25 のシード指定、ゼロ状態の復元、別の生成器を指定した分割、ストリームの分割と特性を確認した。

**✅ L128 系の乱数生成器を比較済み** [比較テスト](../tests/compare-l64x128-mix-random.sh) で `L128X128MixRandom`、`L128X256MixRandom`、`L128X1024MixRandom` のシード、分割、乱数列を Java 17・21・25 と照合した。Java 17 の `L128X256MixRandom.create(byte[])` は OpenJDK に合わせて既定のシードを使う。21・25 では指定したバイト列を使う。

**✅ 乱数生成器の列挙を比較済み** [比較テスト](../tests/compare-random-generator-all.sh) で Java 17・21・25 の `RandomGeneratorFactory.all()` が返すストリームの総称型、登録した 13 種の名前、周期、状態ビット数、生成したクラスと固定シードの出力を確認した。[ジャンプ比較](../tests/compare-jump-generators.sh) で `Xoroshiro128PlusPlus` と `Xoshiro256PlusPlus` のコピー、ジャンプ、ストリーム、アプリ定義の任意距離ジャンプも照合した。

**✅ SortedSet の逆順ビューを比較済み** [比較プログラム](../tests/fixtures/SortedSetReversedProbe.java) で Java 21・25 の独自実装、範囲の入れ子、元の集合との変更共有を確認した。

**✅ Collectors.groupingByConcurrent の全3形式を実装・比較済み** [比較テスト](../tests/compare-concurrent-grouping.sh) で Java 8・11・17・21・25 の結果、非並行の下流コレクターに対するグループ単位のロックと例外時の解放を確認した。同時更新の負荷試験は未実施。

**✅ Collectors.toConcurrentMap の 3 形式を実装・比較済み** [比較テスト](../tests/compare-concurrent-map-collector.sh) で既定の ConcurrentHashMap、独自のマップとマージ処理、部分結合、特性、重複キーの例外と null 処理を OpenJDK 8・11・17・21・25 と照合した。[残課題「並列ストリーム」](#todo-streams)。

**✅ Collectors.partitioningBy の 2 形式を実装・比較済み** [収集と結合](../tests/compare-partitioning.sh) と [マップのビュー](../tests/compare-partition-views.sh) を OpenJDK 8・11・17・21・25 と照合した。空の区分、下流コレクター、存在しないキーへの変更、エントリーの変更禁止、ビューの再利用を検証した。内部ビューやイテレーターのクラス名と一部の例外文言に差が残る。

**✅ Collectors.flatMapping を実装・比較済み** [比較テスト](../tests/compare-flat-mapping.sh) で空入力と null、下流への逐次転送、ストリームのクローズと例外抑制、部分結果の結合、グループ化を OpenJDK 11・17・21・25 と照合した。処理とクローズで同じ例外を投げた場合も比較した。`Throwable.addSuppressed` の自己抑制エラーは元の例外を原因とする `IllegalArgumentException` になる。一方、2つの `onClose` ハンドラーが同じ例外を投げると元の例外が伝わる。[mapMulti 直後の flatMap](../tests/fixtures/MapMultiFlatProbe.java) でも自己抑制を Java 17・21・25 と照合した。

**✅ Collectors.teeing を実装・比較済み** [比較テスト](../tests/compare-teeing.sh) で 2 つのコレクターの処理順、独立した状態、部分結果の結合、特性の共通部分、入れ子とグループ化を OpenJDK 17・21・25 と照合した。[残課題「並列ストリーム」](#todo-streams)。

**✅ 統計コレクター 3 種を実装・比較済み** [比較テスト](../tests/compare-summary-collectors.sh) で `summarizingInt`、`summarizingLong`、`summarizingDouble` の部分結果の結合、グループ化、結果への追加入力、空入力、オーバーフロー、負のゼロ、NaN と無限大を OpenJDK 8・11・17・21・25 と照合した。

**✅ 数値コレクター 7 種を実装・比較済み** [比較テスト](../tests/compare-numeric-collectors.sh) で `counting`、`summingInt`、`summingLong`、`summingDouble`、`averagingInt`、`averagingLong`、`averagingDouble` の単独使用と `groupingBy` との組み合わせを OpenJDK 8・11・17・21・25 と比較した。

**✅ 正規表現の名前付きグループを比較済み** [比較テスト](../tests/fixtures/RegexNamesProbe.java) で Java 20 以降の `Pattern`・`Matcher`・`MatchResult` の `namedGroups()`、変更不可の対応表、パターン変更後のスナップショット、独自の `MatchResult` に対する `start/end/group(String)` を OpenJDK 21・25 と照合。

**✅ 関数による正規表現置換を比較済み** [比較テスト](../tests/fixtures/RegexFunctionProbe.java) で `Matcher.replaceAll(Function)` と `replaceFirst(Function)` の番号・名前付き参照、空一致、マッチ状態、コールバックによる変更や例外、null と不正な戻り値を OpenJDK 11・17・21・25 と照合。

**✅ 正規表現の遅延ストリームを比較済み** [比較テスト](../tests/compare-regex-streams.sh) で `Pattern.splitAsStream` は全 5 版、`Matcher.results` は 11 以降の 4 版で確認。空入力・ゼロ幅一致・可変入力、短絡、領域指定、結果の保持、変更検出を含む。[残課題「並列ストリーム」](#todo-streams)。

**✅ Scanner のストリームを比較済み** [比較テスト](../tests/compare-scanner-pipeline.sh) で `tokens()` と `findAll(Pattern/String)` の遅延読み取り、短絡、クローズ、空一致、結果の保持、変更検出と分割を OpenJDK 11・17・21・25 と照合した。並列処理の分割サイズと内部クラス名は JDK と異なる場合がある。

**✅ Scanner の範囲内・行内検索を比較済み** [比較テスト](../tests/compare-scanner-find.sh) で `findWithinHorizon` と `findInLine` の文字列・Pattern 指定を OpenJDK 8・11・17・21・25 と照合した。検索範囲をまたぐ先読み・後読み、行区切り、追加入力、末尾アンカー、失敗後の位置と入出力例外を確認した。

**✅ Scanner.skip を比較済み** [比較テスト](../tests/compare-scanner-skip.sh) で `skip(Pattern)`・`skip(String)` を OpenJDK 8・11・17・21・25 と照合した。現在位置からの一致、空一致、先読み・後読み、失敗後の位置、分割入力にまたがる貪欲な一致、読み取り失敗時の動作を確認した。正規表現の対応範囲はランタイムの実装に従う。

**✅ Scanner のファイル・チャネル入力を比較済み** [比較テスト](../tests/compare-scanner-files.sh) で `File`・`Path`・`ReadableByteChannel` の既定および文字コード名指定を OpenJDK 8・11・17・21・25、`Charset` 指定を 11・17・21・25 と照合した。ファイルが存在しない場合の例外、チャネルのクローズ、不正な UTF-8 の処理を確認した。ファイルは WASI で公開したディレクトリから読み込む。

**✅ Scanner の短い読み取り** [1文字ずつ返す入力](../tests/fixtures/ScannerFragmentProbe.java) では、既定の空白区切りと行の読み取りで追加入力だけを調べ、境界に達した時点で照合を再開する。任意の正規表現は前後の文字で一致が変わり得るため、再照合を維持する。Java 25 用の変換前後の Wasm を同じ開発用 CLI で各6回交互に実行すると、ユーザー CPU 時間の中央値は 1.97 秒から 0.27 秒になった。出力は一致し、Wasm は 207 バイト増えた。この測定は細切れ入力のテストに限る。

**✅ Scanner の可変長バッファ** [比較テスト](../tests/fixtures/ScannerWindowProbe.java)で、OpenJDK 8・11・17・21・25 と読み取り位置、上限、バッファの再利用、トークンの長さとハッシュを照合した。初期容量は1,024文字。満杯になったら消費済みの部分を詰め、詰められないときだけ容量を倍にする。65,536文字の単語で EOF を含む読み取りとバッファ確保が各65回から各8回に減った。最大211文字ずつ返すケースでは、確保が17回から3回になり、読み取りは JDK と同じ18回になった。

Java 25 向けに変換した上記3ケースを含む Wasm を同じ開発用 CLI で実行した。各1回予熱後、実行順を入れ替えた各5回の中央値は起動込みで1.45秒から0.36秒、ピーク RSS は127,204 KiB から126,516 KiB。Wasm は332,021 B から334,358 B に増えた。拡張した領域は EOF・入出力エラー・close まで保持する。少量ずつ返す入力では、読み取りごとに未確定の文字列を作り直して走査するコストが残る。

**✅ Scanner の数値読み取りを比較済み** [数値テスト](../tests/compare-scanner-number.sh) で OpenJDK 8・11・17・21・25 と照合した。整数 4 型、float、double、BigInteger、BigDecimal の hasNext と next、基数、米国・ドイツの数値表記、全角数字、範囲外の値を別の型で読み直す動作を確認した。 `match()` の呼び出し時だけ数値のキャプチャを復元する。整数の35組、BigDecimal の124組、float・double の132組について、グループごとの開始・終了位置、文字列、未一致の null を検証した。桁区切り、指数、16進浮動小数点、NaN、Infinity、照合後のロケール変更、close 後の結果も比較した。[ロケール別のテスト](../tests/compare-scanner-locales.sh) では、OpenJDK 8・11・17・21・25 の NumberFormat が提供する全タグ（順に160・747・1,016・1,068・1,157件）で、負数や非数を含む11種類の入力を比較した。

**✅ RandomGenerator の委譲を実装・比較済み** [比較テスト](../tests/compare-random-wrapper.sh) で Java 17・21・25 の `isDeprecated()`、Java 21・25 の `Random.from()` を照合。既存の Random と派生クラスの同一性、独自ジェネレーターへの範囲指定・バイト配列・乱数ストリームの委譲、再シード時の例外を確認した。ガウス分布と指数分布も独自実装に委譲する。ラッパーの直列化時は親クラスがシードの取得に失敗し、OpenJDK 21・25 と同じ NullPointerException とメッセージを返す。失敗前の部分出力は未比較。

**✅ 乱数の分布生成を比較済み** [既定メソッドの比較](../tests/fixtures/RandomDistributionProbe.java) で Java 17・21・25 の独自生成器、Random、SplittableRandom ごとに正規分布、平均と標準偏差指定の正規分布、指数分布を各 32,768 回生成し、結果のビット列から計算したハッシュと次の乱数が一致した。独自生成器では nextLong の呼び出し回数も一致した。[Ziggurat 法の表](../build/RandomTables.java) は3版で同一の 12,800 バイトをランタイム側に一つ置く。途中の状態は Wasm のローカル変数に保持する。

**✅ 乱数生成器の公開メソッドと等間隔の値の生成を比較済み** `bash tests/compare-random-wrapper.sh --methods` で RandomGenerator、RandomGeneratorFactory、入れ子の5インターフェースの公開メソッド名と引数・戻り値を照合する。Java 17・21 は各92件、25 は93件で一致した。Java 22 で追加された `equiDoubles` は区間を先に検査し、消費時に `nextLong(bound)` を使って等間隔の候補から選ぶ。[Java 25 の比較](../tests/fixtures/EquiDoublesProbe.java) で端点の開閉、空区間、符号付きゼロ、非正規化数、最大有限値、乱数を消費する順序を確認した。

**✅ 乱数ストリームの逐次処理を実装・比較済み** [乱数ソース](../src/wasm/bytecode/collections/random/stream.rs) は `Random` と `RandomGenerator` の `ints`・`longs`・`doubles` 各 4 形式を遅延生成する。`bash tests/compare-runtime.sh --random-streams` で [Random](../tests/fixtures/RandomStreamProbe.java) の乱数列、範囲検査、`count()` 後の状態、`OfLong.trySplit()` の残数と消費順を OpenJDK 8・11・17・21・25 と比較した。[独自の生成器](../tests/fixtures/GeneratorStreamProbe.java) のオーバーライド呼び出しと生成回数は 17・21・25 で比較した。[残課題「並列ストリーム」](#todo-streams)。

**✅ RandomGenerator の範囲指定とバイト配列を実装・比較済み** [範囲指定](../src/wasm/bytecode/collections/random/range.rs) は int・long の範囲幅が符号付き整数に収まらない場合、2 の累乗、棄却と再抽選に対応した。浮動小数点の範囲幅が無限大になると Java 17 では例外を投げ、21・25 では両端を半分にして計算する。上限に丸められた float の補正もリリース別に処理する。[nextBytes](../src/wasm/bytecode/collections/random.rs) は既定実装で 8 バイト、Random で 4 バイト単位に乱数を消費する。`bash tests/compare-runtime.sh --random-ranges` で [比較用 JAR](../tests/fixtures/RandomRangeProbe.java) の出力が OpenJDK 17・21・25 と一致した。既存の RandomProbe は 8・11 を含む全 5 バージョンで一致した。

**✅ Collections.nCopies とストリームの特性を実装・比較済み** [繰り返しリスト](../src/wasm/bytecode/collections/list/copies.rs) は参照と個数を保持し、ハッシュ値を対数時間で計算する。`bash tests/compare-runtime.sh --copies-list` で空から `Integer.MAX_VALUE` 件までのリスト、部分リスト、配列変換、例外、遅延走査と、プリミティブ型ストリームの変換時の `Spliterator` の特性を Java 8・11・17・21・25 で比較した。Java 25 では [Spring Boot の比較](../tests/compare-boot-copies.sh) でも要素のクラスを内包 JAR に分け、JarLauncher と WarLauncher の両方で出力の一致を確認した。

**✅ キューのビューを実装・比較済み** `Collections.asLifoQueue` は元の両端キューの先頭で追加・取得・削除し、容量制限に対する `add` と `offer` の違いを保つ。`Collections.checkedQueue` は `offer` と `add` の型を検査し、`addAll` は全要素を検査してから追加する。[ビューの組み合わせ](../tests/fixtures/QueueViewProbe.java) を Java 8・11・17・21・25 で、[配列生成と走査](../tests/fixtures/QueueArrayProbe.java) を Java 11・17・21・25 で OpenJDK と比較した。再検証には `bash tests/compare-runtime.sh --queue-views` を使う。

**✅ Collections.synchronizedList の同期とビューを実装・比較済み** [同期付きリスト](../src/wasm/bytecode/collections/map/synchronized.rs) は元のリストの `RandomAccess` を維持し、入れ子の `subList` でも最初のラッパーのモニターを共有する。[基本操作と競合の比較](../tests/fixtures/SynchronizedListProbe.java) で別スレッドの更新がロック解放まで待機し、その後元のリストに反映されること、例外時にロックが解放されることを確認した。[逆順ビューの比較](../tests/fixtures/SynchronizedReverseProbe.java) では Java 21 のデフォルト実装と Java 25 の同期付きビューの再利用を検証した。再検証には `bash tests/compare-runtime.sh --synchronized-list` を使う。

**✅ 同期付きマップと順序付きビューを実装・比較済み** `Collections.synchronizedMap`、`synchronizedSortedMap`、`synchronizedNavigableMap`、`synchronizedSortedSet`、`synchronizedNavigableSet` を追加した。[マップの比較](../tests/fixtures/SynchronizedMapProbe.java) では更新中のコールバック、例外後のロック解放、キー集合を通した別スレッドの変更と待機を確認した。[範囲と降順の比較](../tests/fixtures/SynchronizedSortedProbe.java) では入れ子のビューと元のラッパーがモニターを共有し、変更が元のデータに反映されることを確認した。`bash tests/compare-runtime.sh --synchronized-map` で OpenJDK 8・11・17・21・25 と比較した。

**✅ Collections.shuffle の 3 オーバーロードを実装・比較済み** [WasmGC の並べ替え](../src/wasm/bytecode/collections/utility/shuffle.rs) は乱数を指定しないときに同じ生成器を再利用する。逐次リストが 5 要素以上なら一時配列を並べ替えてから書き戻し、それ以外は添字で交換する。Java 17 以降は [RandomGenerator の基本操作](../src/wasm/bytecode/collections/random.rs) を実装し、21 以降は同インターフェイスを受け取る shuffle に対応した。`bash tests/compare-runtime.sh --shuffle` で [並び順と例外](../tests/fixtures/ShuffleProbe.java)、[既定メソッド](../tests/fixtures/RandomGeneratorProbe.java)、[メソッド参照](../tests/fixtures/ShuffleGeneratorProbe.java) を OpenJDK と javawc-cli/Wasmtime で比較し、Java 8・11・17・21・25 の計 10 件が一致した。シードなしの場合は要素が過不足なく残ることを検証した。

**✅ 部分リストの検索を実装・比較済み** [WasmGC の探索処理](../src/wasm/bytecode/collections/utility/search.rs) は `Collections.indexOfSubList` と `lastIndexOfSubList` で、35 要素以上のときに `RandomAccess` を確認する。前方探索では両方のリスト、後方探索では探索元を判定し、逐次探索では同じイテレーターを次の候補まで戻す。`bash tests/compare-runtime.sh --sublist-search` で [同一 JAR](../tests/fixtures/SubListSearchProbe.java) を OpenJDK と javawc-cli/Wasmtime で比較した。Java 8・11・17・21・25 の各 418 通りの一致位置に加え、重複、null、空リスト、該当なし、境界前後のアクセス回数、反射呼び出しの結果が一致した。

バイナリ経路の `ArrayList` は WasmGC 配列に Java オブジェクトの参照を格納する。添字による取得・更新、挿入・削除、検索、`addAll`、型付き `toArray`、`Iterator` と `ListIterator` を扱う。`subList` は同じ配列を参照する。ルートからの `sort` と `replaceAll` が成功すると、既存のビューやイテレーターは無効になる。`sort` は安定なマージソートを使う。比較器の正確な呼び出し順と例外後の途中状態は実装途上。Java 21 以降は `SequencedCollection` の先頭・末尾操作に対応する。[コレクションの実装](../src/wasm/bytecode/collections/list.rs) · [一括操作の比較](../tests/fixtures/ArrayListBulkProbe.java)

Java 21 以降の `List.reversed()` は添字と走査方向を反転したライブビューを返す。編集は元のリストに反映され、再度 `reversed()` を呼ぶと元のリストを返す。共変戻り値の `LinkedList.reversed()` は `List` と `Deque` の逆順操作を同じビューから公開する。`AbstractList.subList()` は元のリストの仮想メソッドとイテレーターを使い、入れ子の編集に伴う親の範囲と変更カウントを更新する。[逆順ビューの実装](../src/wasm/bytecode/collections/list/reverse.rs) · [LinkedList の比較](../tests/fixtures/ReversedLinkedListProbe.java) · [AbstractList の範囲の比較](../tests/fixtures/AbstractListSubListProbe.java)

`AbstractCollection.toArray()` は `size()` を初期容量の目安に使い、イテレーターの結果に合わせて配列を伸縮する。型付きの配列では要素を読むたびに格納型を検査する。渡された配列に走査中に書き込んだ範囲は、イテレーターや型検査の例外が発生した場合も保持する。[配列化の実装](../src/wasm/bytecode/collections/list/abstract_methods/array.rs) · [比較用フィクスチャ](../tests/fixtures/AbstractCollectionArrayProbe.java)

`List.of` は固定引数と可変引数の各オーバーロードを扱い、配列を受け取ると独立したスナップショットを作る。`List.copyOf` は可変入力をコピーし、同じファクトリーで作成したリストを再利用できる。どちらも null 要素を拒否する。[変更不能リストの実装](../src/wasm/bytecode/collections/singleton.rs) · [比較用フィクスチャ](../tests/fixtures/ImmutableListFactoriesProbe.java)

`ArrayList.removeIf` は述語を評価して削除位置をビット集合に記録し、評価が成功した時点で要素を詰める。`removeAll` と `retainAll` は生存要素を走査中に詰め、`contains` の例外時までに決まった削除を反映する。Java 11 以降のサブリストにもルートの範囲操作を適用し、削除が成功すると親のサイズを更新する。Java 8 のサブリストはイテレーターで要素を削除する。[述語による削除の比較](../tests/fixtures/ArrayListRemoveIfProbe.java) · [包含判定による削除の比較](../tests/fixtures/ArrayListMembershipProbe.java)

`ArrayList` の `Spliterator` は WasmGC 配列の添字範囲を定数時間で二分し、要素をコピーせずに分割する。Java 8 のサブリストは生成時に範囲を固定し、Java 11 以降は利用時にビューの範囲を取得する。`Collection.stream()` と `parallelStream()` は仮想呼び出しで `spliterator()` を取得し、正確な要素数が取れる場合は Java 11 以降の `count()` で使う。[分割の比較](../tests/fixtures/ArrayListSpliteratorProbe.java) · [ストリームの比較](../tests/fixtures/CollectionStreamSpliteratorProbe.java)

`PriorityQueue.spliterator()` は最初の走査やサイズ取得時に範囲を確定し、ヒープの添字範囲をコピーなしで二分する。Java 8 では `tryAdvance()` のコールバック後に構造変更を検査し、Java 11 以降はコールバック前に検査する。Java 11 以降の一括削除は削除位置をビット集合に記録し、評価後に生存要素を詰めてヒープを再構築する。Java 8 の一括削除は継承元のイテレーターを使う。Java 8・11・17・21・25 の各対象向け JAR を OpenJDK と Wasmtime で実行して照合した。[走査の実装](../src/wasm/bytecode/collections/priority_queue/spliterator.rs) · [一括操作の実装](../src/wasm/bytecode/collections/priority_queue/bulk.rs) · [比較用フィクスチャ](../tests/fixtures/PriorityQueueTraversalProbe.java)

<a id="scope-serialization"></a>

**✅ 不変マップの直列化を比較済み** [相互運用テスト](../tests/compare-serialized-collections.sh) で `Map.of`、`Map.ofEntries`、`Map.copyOf` を OpenJDK 11・17・21・25 と照合した。`java.util.CollSer` のマップ形式で空・単要素・ハッシュ衝突を含む複数要素、共有参照、復元後の更新拒否、出力バイト列を確認した。書き込み時の置換で重複キーや null 値が生じた場合は、復元時の `InvalidObjectException` と原因の例外も比較した。

**✅ singletonMap と LinkedList の直列化を比較済み** [相互運用テスト](../tests/compare-serialized-collections.sh) で OpenJDK 8・11・17・21・25 と双方向に読み書きし、出力バイト列の一致を確認した。`Collections.singletonMap` はキーと値だけを保存し、ビューのキャッシュを除外する。null、共有参照、循環参照、復元後の更新拒否を確認した。`LinkedList` は既存の実装でサブクラス、自己参照、別のリストとの相互参照を検証した。

**✅ 変更不可の NavigableMap と空のソート済みコレクションを比較済み** [比較テスト](../tests/compare-unmodifiable-navigable.sh) で OpenJDK 8・11・17・21・25 と一致。`Collections.unmodifiableNavigableMap` の部分範囲・降順・キーの各ビューへの更新反映、近傍エントリーの変更拒否、再包装時の同一性のバージョン差、空の SortedMap・NavigableMap・SortedSet・NavigableSet の共有を確認した。[直列化テスト](../tests/compare-serialized-collections.sh) では変更不可のマップと集合を復元し、元データの更新反映と変更拒否、空のインスタンスの同一性、出力バイト列を比較した。

**✅ 変更不可の順序付きコレクションを比較済み** [比較テスト](../tests/compare-unmodifiable-sequenced.sh) で Java 21・25 の Collections.unmodifiableSequencedCollection、unmodifiableSequencedSet、unmodifiableSequencedMap を照合した。元データの変更反映、反転ビュー、先頭と末尾、イテレーターやエントリー経由の更新拒否、空の場合と null 引数を確認した。[直列化テスト](../tests/compare-serialized-collections.sh) では3種類とも復元後の先頭・末尾、元データの更新反映、変更拒否と出力バイト列を比較した。

`SortedSet` の分割走査は元の比較器を公開する。`Collections.unmodifiableSortedSet()` と `unmodifiableNavigableSet()` は同じ集合を参照し、部分集合を返す場合も変更を拒否する。Java 21 以降の `NavigableSet.reversed()` は `descendingSet()` を呼ぶ。`PriorityQueue` は順序付き集合を受け取る両方のコンストラクターで比較器を保持し、整列済みの要素を再比較せずにヒープへコピーする。一般の `SortedSet.reversed()` は実装途上。[順序付き集合の実装](../src/wasm/bytecode/collections/sorted_set.rs) · [比較用フィクスチャ](../tests/fixtures/SortedSetProbe.java)

`TreeSet` は WasmGC ノードの AVL 木を用いる。検索・挿入・削除は対数時間で、前後の要素の検索、昇順・降順イテレーター、共有ノードへの逆順ビューを扱う。比較器が等しい順序付き入力からは、要素を再比較せずに木を構築できる。OpenJDK の赤黒木とは比較器の呼び出し順が異なり得る。`subSet()`・`headSet()`・`tailSet()` は元の木を参照し、逆順ビューでも境界を保持する。境界までの走査で範囲のサイズを計算し、構造変更まで結果を再利用する。全体の spliterator は最初の走査・分割・サイズ取得まで木を確定せず、既存ノードを境界として分割する。範囲ビューは境界付きのイテレーターを再利用する。AVL 木と赤黒木では分割位置が異なり得る。直列化は実装途上。[TreeSet の実装](../src/wasm/bytecode/collections/tree_set.rs) · [平衡化](../src/wasm/bytecode/collections/tree_set/balance.rs) · [比較用フィクスチャ](../tests/fixtures/TreeSetProbe.java) · [範囲ビューの比較](../tests/fixtures/TreeSetRangeProbe.java) · [分割走査の比較](../tests/fixtures/TreeSetSpliteratorProbe.java)

`LinkedList.spliterator()` は初回利用時に先頭ノードと要素数を取得する。通常の走査はノードをたどり、分割すると先頭の区間を独立した WasmGC 配列に格納する。分割する区間は 1,024 要素ずつ増える。リストの構造変更はコールバック後に検査する。[分割走査の実装](../src/wasm/bytecode/collections/list/linked/spliterator.rs) · [比較用フィクスチャ](../tests/fixtures/LinkedListSpliteratorProbe.java)

**✅ HttpClient の TLS 接続中と HTTP 応答待ちのタイムアウトを比較済み** `bash tests/compare-http-timeout-phase.sh` で OpenJDK 11・17・21・25 と照合した。ローカルサーバーが TLS ハンドシェイクに応答しない場合は、接続期限とリクエスト期限のどちらが先でも `HttpConnectTimeoutException` になり、原因に `ConnectException` を保持する。接続後に HTTP 応答が届かない場合は `HttpTimeoutException` になる。同期・非同期と独自の BodyHandler を含む各 8 条件で、例外の型、メッセージ、原因の連鎖を比較した。

**✅ Java アーカイブの HTTP 通信から暗黙の 600 秒上限を削除** 接続、プロキシトンネル、応答ヘッダー、本文の受信間隔に対して、WASI HTTP コンポーネント用の既定値を Java 側に適用しないようにした。`cargo test --bin javawc-cli runtime_cli::http_tls::tests::archive_` で仮想時計を使い、HTTP/1.1 のヘッダーと本文を各 601 秒遅らせた受信、明示的な 900 秒の期限の共有、外部からのキャンセルを検証した。Java 25 の直接接続とプロキシ・HTTP/2 の比較も再実行した。WASI コンポーネントの既定値は 600 秒のまま。

**✅ HTTPS プロキシトンネルと確立済み HTTP/2 のタイムアウトを比較済み** `bash tests/compare-http-timeout-route.sh` で OpenJDK 11・17・21・25 と照合した。プロキシへの TCP 接続後にクライアントの接続期限を解除し、CONNECT 応答とトンネル内の TLS 転送をそれぞれ 750 ミリ秒遅らせても、350 ミリ秒の接続期限で成功することを確認した。応答が止まった場合はリクエスト期限で接続タイムアウトになる。確立済み HTTP/2 では同期・非同期の 2 ストリームでキャンセルを受信し、それぞれの直後に同じセッションで通信できた。

**✅ TCP 接続拒否時の HttpClient 再試行を比較済み** `bash tests/compare-http-connect-retry.sh` で Linux 上の OpenJDK 11・17・21・25 と javawc を比較した。未待受のループバックポートへ HTTP・HTTPS の POST を送り、HTTP/1.1 と HTTP/2 の希望設定、同期・非同期、`jdk.httpclient.disableRetryConnect`、試行上限 1 を含む各 8 条件で例外の型・メッセージ・原因を照合した。再試行時に接続タイムアウトの残り時間を使用する。接続拒否以外のネットワーク障害とタイムアウト境界はこのテストの対象外。

**✅ HTTP/2 の未処理ストリームの再送を実装・比較済み** [比較テスト](../tests/compare-http2-retry.sh) で h2c と TLS を検証した。OpenJDK 25 は応答ヘッダー受信前の拒否、GOAWAY、POST の再購読、再送上限、応答後の再送抑止を含む 22 ケースで一致した。OpenJDK 21 は再送しないことと例外の型を 6 ケースで照合した。

**✅ HTTP/1.1 の応答前切断と再送を比較済み** `bash tests/compare-http-method-retry.sh` で OpenJDK 11・17・21・25 と javawc の同期・非同期送信を比較した。既定では GET と HEAD のみを一度再送する。`jdk.httpclient.enableAllMethodRetry` が空文字列または大文字小文字を区別せず true のときは POST・PUT・DELETE・PATCH でも同じ本文を再送する。初回送信後の設定変更、部分ヘッダー、再切断、307 転送、`jdk.httpclient.redirects.retrylimit` による上限を含む 8 条件で、Java 側の結果とサーバー側の受信記録を照合した。

**✅ 比較済み** [HttpResponse の応答履歴](../tests/fixtures/HttpResponseHistoryProbe.java) では送信ごとにリクエストを複製し、各応答の `request()` が同じオブジェクトを返すようにした。`headers()` とそのマップを再利用し、空のヘッダーは `HttpHeaders.of` と共有する。直接送信、307 → 302 の POST、クエリとフラグメントを含む非同期リダイレクトについて、`previousResponse()`、本文の発行元、ヘッダー、URI、`toString()` を `bash tests/compare-runtime.sh --http-response-history` で OpenJDK 11・17・21・25 と比較した。HTTP/2 プッシュは Java 25 の `--http2-push` で確認した。

**✅ リダイレクト後の送信ヘッダーを比較済み** 同一オリジンでは `HttpHeaders` の参照を共有し、オリジン変更時には転送対象の名前と値だけを元の表記と順序で残す。`version()` が返す `Optional` は引き続き共有する。上記の比較で OpenJDK 11・17・21・25 と参照の同一性、重複ヘッダーの値、URI のユーザー情報が変わった後に受信側から見える `Origin` の有無を照合した。21 は 21.0.13.1 を基準とし、21.0.2 ではこの場合に `Origin` が残る。

バイナリ経路の `HttpClient.send` と `sendAsync` は、WasmGC 上のリクエストとレスポンスを Rust のホスト境界で Wasmtime の WASI HTTP 送信処理につなぐ。組み込みの文字列・バイト配列の送受信と、接続・リクエストのタイムアウトを扱う。`NEVER`、`NORMAL`、`ALWAYS` のリダイレクトポリシー、相対 `Location`、ステータスに応じたメソッドと本文の扱い、オリジン変更時のヘッダーの除外、`previousResponse()` に対応する。リクエストのタイムアウトはホップごとに適用する。[Java 側の型とメソッド](../src/wasm/bytecode/http.rs) · [WASI HTTP 送信境界](../src/runtime_cli/archive/http.rs) · [OpenJDK のリダイレクト処理](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/java.net.http/share/classes/jdk/internal/net/http/RedirectFilter.java)

**✅ HttpClient の空の本文とリダイレクト時の送信内容を比較済み。** OpenJDK 11・17・21・25 で [TLS サーバー](../tests/fixtures/http2_target.mjs) が受け取る HTTP/2 と HTTP/1.1 のヘッダーを比較した。HTTP/2 では自動追加された `Content-Length: 0` を除き、明示的に許可・指定された値は保持する。[HTTP/1.1 の比較](../tests/fixtures/HttpRedirectFramingProbe.java) では 301・302・303・307・308 の転送後のメソッド、本文、リクエストヘッダー、パブリッシャーの同一性を確認した。

**✅ HTTP/2 と HTTP/1.1 の送信先を比較済み** [プロトコル決定後の処理](../src/runtime_cli/archive/http/request_headers.rs) で、HTTP/2 の `:path` に空クエリの `?` を残し、パスもクエリもない `OPTIONS` を `*` にする。明示した `/` は維持する。[同じ JAR](../tests/fixtures/Http2TargetProbe.java) を [TLS のローカルサーバー](../tests/fixtures/http2_target.mjs) に接続する `bash tests/compare-runtime.sh --http2-target` で、OpenJDK 11.0.30・17.0.21.1・21.0.13.1・25.0.2 と Wasmtime を比較した。各 32 件で応答内容とプロトコル、または IOException の発生が一致した。パスなしでクエリ付きの HTTP/2 `OPTIONS` は OpenJDK が送った `*?x=1` をサーバーが拒否する。javawc は送信前に拒否するため通信内容とエラー詳細には差がある。11.0.30 はユーザー情報付きの `:authority` を送って拒否されたので、Java 11 の TLS 比較はユーザー情報なしで実施した。

**✅ HTTPS とプロキシ経由の HTTP/1.1 接続再利用を比較済み** `bash tests/compare-runtime.sh --http-route-pool` で OpenJDK 11・17・21・25 と Wasmtime に同じ JAR を渡し、[ローカルの TLS サーバー 2 台と HTTP プロキシ 2 台](../tests/fixtures/http_route_pool.py) で接続の同一性を比較した。同期 GET、非同期 POST、直接接続と CONNECT トンネルの分離、接続先とプロキシの切り替え、切断後の再接続、TLS セッションの相手先、ALPN で HTTP/1.1 が選ばれた後の再利用を確認した。平文の転送用プロキシでは Java 11 は毎回接続し、17・21・25 はプロキシ単位で再利用する。Java 25 の `--http2-tls-push` も 3 件が一致した。

**✅ 別の Wasm から受け取った URI の呼び出しを修正** [クラスのリンク処理](../src/runtime_cli/archive/dynamic_classes/linkage.rs) は、クラス検索用の関数を公開しないアーカイブでも、組み込み型の表現をコールバック側のコンパイルに引き継ぐ。仮想メソッドの引数で受け取る具体的な組み込み型を到達可能な呼び出し先の解析に含める。[プロキシ選択の比較](../tests/fixtures/HttpRoutePoolProbe.java) で `ProxySelector.select` 内の `URI.getPath()` とルート選択を確認した。Java 25 では `bash tests/compare-runtime.sh --http-cross-image` で別モジュールが構築したクライアントの Cookie とリダイレクトも照合した。

**✅ HTTP/2 のアイドルタイムアウトを OpenJDK 25 と比較済み。** Java 21 以降は平文と TLS で [接続の使用状況](../src/runtime_cli/http_tls/idle.rs) を追跡し、最後の通信が終わってから `jdk.httpclient.keepalive.timeout.h2` を適用する。`tools/low-load bash tests/compare-http2-idle.sh` で共通設定より短い値、負数による共通設定への復帰、共通設定より長い値の計 6 ケースを確認した。

**✅ HttpClient の HTTP/1.1 中間応答と予期しない 101 を比較済み** [ループバック比較](../tests/compare-http-interim.sh)で OpenJDK 11・17・21・25 と `jdk.httpclient.maxNonFinalResponses` の 2・0 の組み合わせ 8 件を照合した。通常送信と `100 Continue` 後の未要求の `101` は本文ハンドラーを呼ぶ前に `ProtocolException` となる。送信許可を待つ間は本文が空の場合も `101` を応答として返す。同期・非同期の例外メッセージ、`103` の選択と本文、ハンドラーの呼び出し回数を確認した。

**✅ HttpClient の h2c 切り替えと接続の再利用を比較済み** [HttpUpgradeProbe](../tests/fixtures/HttpUpgradeProbe.java) を OpenJDK 11・17・21・25 と javawc で同期・非同期ともに照合した。h2c を要求して `100 Continue` を待つ間に `101` が届くと、空の POST でも `IOException` となり、本文や HTTP/2 の接続プリフェイスを送らない。`100` の後に本文を送信してから `101` が届くと、ストリーム 1 で応答本文を受け取る。HTTP/1.1 で未要求の `101` を受けた後は新しい接続を使い、次のリクエストでその接続を再利用する。

**✅ 平文の直接接続で HTTP/1.1 の再利用を実装・比較済み** [接続プール](../src/runtime_cli/archive/http/keep_alive.rs) は `HttpClient` ごとに送信先別の接続を保持する。明示的な HTTP/1.1 と、サーバーが h2c への移行を受け入れなかった場合が対象。`bash tests/compare-runtime.sh --http-keep-alive` で OpenJDK 11・17・21・25 と同期 GET、非同期の 100 Continue 付き POST、チャンク・空本文、Connection close、未読ストリームと別クライアントの分離を比較した。2 台のローカルサーバーを使い、`jdk.httpclient.connectionPoolSize=1` での入れ替えと `jdk.httpclient.keepalive.timeout=2` による切断も照合した。

**✅ URI の authority 指定とサーバー検証を実装・比較済み** `bash tests/compare-runtime.sh --uri-authority` で Java 8・11・17・21・25 の全 5 種類の公開コンストラクター、`URI.create`、`parseServerAuthority()` を OpenJDK と比較した。レジストリ形式の受理とサーバー形式の検証、IPv6 スコープ ID、ポートのエラー、UTF-16 単位の例外位置、例外の宣言を確認した。`--http-target` では 5 引数で構築して検証した URI を基点に、Java 11・17・21.0.13.1・25 の同期・非同期 HTTP 送信を照合した。

**✅ URI の相対化と順序比較を実装・比較済み** `bash tests/compare-runtime.sh --uri-ordering` で、Java 8・11・17・21・25 の `URI.relativize`、再解決、`compareTo` と `Comparable` 経由の全 400 組の順序比較を OpenJDK と照合した。`--http-target` では相対化と再解決を経たパスの `%2F` とクエリの `%2B` が同期・非同期送信で保持されることを確認した。

**✅ HttpClient の送信用 URI を実装・比較済み** [Rust 側の URI 処理](../src/runtime_cli/archive/uri.rs) は Java に返す各ホップの URI を保持し、送信時にユーザー情報、フラグメント、空のクエリ区切りを除く。パスとクエリの Unicode 文字は NFC 正規化後に UTF-8 でパーセント符号化し、既存のエスケープ表記は保つ。[リダイレクト](../src/runtime_cli/archive/http/redirect.rs) は元の authority で比較する。[比較テスト](../tests/fixtures/HttpTargetProbe.java) `bash tests/compare-runtime.sh --http-target` で OpenJDK 11.0.30・17.0.21.1・21.0.13.1・25.0.2 と Wasmtime の HTTP/1.1 同期・非同期送信を比較し、各 18 件が一致した。21.0.2 ではユーザー情報だけが変わる転送先に Cookie を残す差があり、Java 21 は更新版に合わせた。

**✅ HTTP 例外の詳細表示を実装・比較済み** [比較テスト](../tests/compare-http-exception-details.sh) で OpenJDK 11・17・21・25 の各 5 条件を照合した。Java 25 の `jdk.includeInExceptions` は初回の対象例外で設定を保持する。HTTP と WebSocket の URI、ファイルダウンロード時の応答ヘッダー、ファイル所有者検索時のユーザー名について、既定値、空文字、複数指定、実行時の変更を検証した。Java 25 の HTTP リクエスト検査には再コンパイルが必要。

**✅ HTTP の接続先にホスト名がない場合と本文付き GET の転送を比較済み。** `bash tests/compare-runtime.sh --http-redirect-target` を OpenJDK 8・11・17・21・25 と比較した。`HttpURLConnection` ではホスト名のない HTTP・HTTPS URL への接続と同一プロトコルの HTTP リダイレクトで、8・11 はプロキシ選択時の `IllegalArgumentException` を直接送出し、17・21・25 は `IOException` の原因として保持する。11 以降では `HttpClient` の同期・非同期送信について、303 と 307 の転送先が受け取る本文と前後のリクエストの `BodyPublisher` を照合した。`--http-redirect-failure` も OpenJDK 25 と一致した。

**✅ HttpURLConnection の転送と認証の試行上限を比較済み。** [上限の比較](../tests/fixtures/UrlRedirectLimitProbe.java) を `bash tests/compare-runtime.sh --url-redirect-limit` で OpenJDK 8・11・17・21・25 と照合した。`http.maxRedirects` の初回読み込み後に値を変更し、転送と Basic 認証の再試行が同じ上限を消費すること、認証コールバックの回数、`ProtocolException` の文言を確認した。Java 25 では 0・負数・16 進表記・不正値も比較した。 上限到達後の転送先 URL、POST から GET への変更、転送時の例外再送出、認証時の 401 と理由句・認証ヘッダーも全 5 バージョンで一致した。

**✅ リダイレクト後の URL と HTTP の送信先を比較済み。** [転送先の比較](../tests/fixtures/UrlRedirectAddressProbe.java)を `bash tests/compare-runtime.sh --url-redirect-address` で OpenJDK 8・11・17・21・25 と照合した。絶対 URL、スキームを省いた URL、相対パス、多段転送で `getURL()` と `CookieHandler` に渡るユーザー情報とフラグメントを確認し、ループバックサーバーでパス、クエリー、`Host` と `Authorization` の有無を比較した。

**✅ HttpClient のリダイレクト後の URI 表記を比較済み**　[送信先の比較](../tests/fixtures/HttpRedirectTargetProbe.java)で OpenJDK 11・17・21・25 の同期・非同期送信を照合した。先頭にゼロを含むポートを使い、相対参照、ネットワークパス参照、絶対 URI、複数回の転送、アプリ側で解決した URI について、実際の送信先、`getRawAuthority()`、`getRawSchemeSpecificPart()`、`toString()` と Origin ヘッダーの保持を確認した。OpenJDK 25 では転送失敗とレスポンス履歴も比較した。

**✅ HTTP のリダイレクト先を比較済み** `bash tests/compare-runtime.sh --http-redirect-target` で同じ JAR を OpenJDK と javawc-cli で動かし、ローカルサーバーが受信したパスとクエリを比較した。`HttpURLConnection` は Java 8・11・17・21・25、`HttpClient.send` と `sendAsync` は Java 11・17・21・25 で一致した。複数の `Location`、連続するスラッシュ、親ディレクトリ、クエリのみの指定、POST 後の空の転送先を確認した。

**✅ URL と URI のパーセント記号の扱いを比較済み** OpenJDK 21・25 と javawc-cli で [HttpURLConnection](../tests/fixtures/UrlRedirectTargetProbe.java) の直接指定とリダイレクトを比較した。パスとクエリに含む単独の `%`、`%Q0`、`%ZZ`、`%25`、`%2F` はそのまま送信し、フラグメントは送信しない。OpenJDK 25 では `--http-redirect-failure` で [HttpClient](../tests/fixtures/HttpRedirectFailureProbe.java) の不正な転送先に対する同期・非同期の結果も 3 種類の転送方針で照合した。

**✅ 比較済み** `HttpClient.send` と `sendAsync` で追跡対象の応答に `Location` がない場合、`Invalid redirection` を原因に持つ例外を返す。OpenJDK 21.0.2 と 25.0.2 で異なる `UncheckedIOException` と `IOException` の連鎖を再現した。`bash tests/compare-runtime.sh --http-redirect-failure` で 300・301・302・303・304・307・308 を 3 種類の追跡設定で送信し、ステータスまたは例外の型・メッセージ・原因を Java 11・17・21・25 で比較した。[比較アプリ](../tests/fixtures/HttpRedirectFailureProbe.java)

**✅ HttpClient の送信先と例外の連鎖を比較済み** 初回と転送後のポート上限を、リクエストのフィルター処理後、本文の送信前に検査する。[範囲外ポート](../tests/fixtures/HttpPortProbe.java) は `--http-port` でリクエスト作成、CookieHandler の呼び出し回数、同期・非同期の例外を比較した。[転送先](../tests/fixtures/HttpRedirectFailureProbe.java) は `--http-redirect-failure` にホスト名の欠落、同一スキームでの authority の欠落、ポートの不正、別スキームを追加した。OpenJDK 11・17・21.0.13.1・25 と比較し、Java 25 の IOException による追加のラップも確認した。

**✅ 比較済み** 転送先の `Location` が不正な場合、Rust 側で `java.net.URI` と共通の構文検査を行い、元の文字列を Wasm に戻す。`URI.create` の `IllegalArgumentException` と原因の `URISyntaxException` を保持し、Java 25 ではさらに `IOException` で包む。`--http-redirect-failure` で不正なエスケープ、パスやクエリの空白、スキーム、フラグメント、角括弧、非 ASCII 文字の後のエラー位置、正常な相対 URI を比較した。

**✅ HTTP リクエスト本文の分割**　[バッファ比較](../tests/compare-http-publisher-buffers.sh) で Java 11・17・21・25 のバイト列、文字列、反復可能な配列、入力ストリーム、ファイルを確認した。`jdk.httpclient.bufsize` の 16 進数、10 進数、不正な値、キャンセル後の再購読、最終バッファの容量と有効長を比較した。0 以下は読み取りを進めるため 16 KiB に戻す。Java 25 では同期・非同期の POST と PATCH も比較した。

**✅ HttpClient の TCP バッファ設定を比較済み**　[Linux ループバック試験](../tests/compare-http-socket-buffers.sh) で OpenJDK 11・17・21・25 と計44接続を比較した。平文、TLS、HTTP プロキシ、CONNECT トンネルのクライアント側ソケットを `ss` で測定し、`jdk.httpclient.receiveBufferSize` と `jdk.httpclient.sendBufferSize` の実行中の変更、無効値、Java 11 で受信だけを設定する挙動が一致した。21・25 では `localAddress` による送信元指定との併用も確認した。

**✅ HTTP/2 の受信設定を実装・比較済み** アーカイブの `HttpClient` は h2c と TLS で `jdk.httpclient.windowsize`、`jdk.httpclient.connectionWindowSize`、`jdk.httpclient.maxframesize` に加え、`jdk.httpclient.hpack.maxheadertablesize`、`jdk.httpclient.enablepush`、`jdk.httpclient.maxstreams` を反映する。[比較テスト](../tests/compare-http2-receive-settings.sh) で OpenJDK 11・17・21・25 の計40ケースが一致。既定値・指定値・範囲外の値と 32 KiB のフレーム受信、HPACK テーブルサイズ変更、プッシュハンドラーの有無、プッシュの明示的な無効化を確認。Java 21 は参照環境の 21.0.2 に合わせ、ハンドラーなしでもプッシュを既定で有効にする。ストリームと接続の両方に 65,535 未満の値を指定した場合は OpenJDK 17・25 の処理に合わせた。11・21 の一部のビルドとは差がある。

**✅ 応答ヘッダーの境界値を実装・比較済み** `HttpClient` の `jdk.http.maxHeaderSize` は既定値 393,216 バイト。組み込みホストは最初の送信で設定を保持し、0 以下で Java 側の上限判定を無効にする。[HTTP/1.1](../tests/fixtures/HttpHeaderSizeProbe.java) は受信中のステータス行・各フィールドを計測し、暫定応答やリダイレクトごとに分ける。[HTTP/2](../tests/fixtures/Http2HeaderSizeProbe.java) は h2c と TLS で SETTINGS に上限を通知し、同一接続上のストリームごとに HPACK 展開時の超過サイズを取得する。既存の [h2 パッチ](../third_party/h2/JAVAWC.md) に Java 用の境界値判定とサイズ取得を追加した。通信ライブラリ側のバッファー・フィールド数などの制限は残る。

`bash tests/compare-runtime.sh --http-header-size` と `--http2-header-size` は OpenJDK 11.0.30・17.0.21.1・21.0.13.1・25.0.2 で同期・非同期の結果を比較した。HTTP/1.1 は上限 144、HTTP/2 は 256 ちょうどの応答を許可し、1 バイト超過した場合の `ProtocolException` とメッセージも一致した。初期の 21.0.2 は HTTP/1.1 でこのプロパティを無視する。Java 25 の `--http2-push` と `--http-target` も再確認した。

**✅ 比較済み** Java 11 の HTTP/1.1 応答では、ヘッダーのバイトを符号付きで Java の文字へ拡張する。`HttpResponse.headers()`、`CookieHandler.put`、転送先の解釈に同じ変換を使う。`CookieHandler.get` の実装が同一の Wasm に存在しクラスの識別子が一致するときは、その実装を直接呼び、返された空の Map と Cookie を含む Map を処理できるようにした。転送前のヘッダー、転送後の URI、サーバーが受信したパスと Cookie を含む `--http-redirect-failure` の 96 ケースが OpenJDK 11.0.30・17.0.21.1・21.0.2・25.0.2 のそれぞれで一致した。

✅ `HttpResponse.PushPromiseHandler.of` の直接呼び出しと、プッシュを伴わない 3 引数の `HttpClient.sendAsync` に対応した。ホスト、スキーム、既定値を補ったポートを比較し、受け入れた Future を指定の ConcurrentMap に格納する。重複時の置換、例外時の保持、HTTP リダイレクトを `bash tests/compare-runtime.sh --http-push` で比較した。OpenJDK 11.0.29・17.0.17・21.0.9・25.0.2 と一致した。21.0.2 はスキームの違いを無視するため、この点は 21.0.9 に合わせた。[実装](../src/wasm/bytecode/http/push.rs) · [比較用フィクスチャ](../tests/fixtures/HttpPushPromiseProbe.java)

✅ 外部 WASI HTTP 0.2 コンポーネントの送信で、直接接続の h2c と HTTPS の ALPN、CONNECT トンネル内の ALPN に対応。直接接続の HTTP/2 はホスト状態ごとに再利用する。平文のプロキシ経由では HTTP/1.1 を使用する。標準のコンポーネント境界ではバージョン指定と Java のプッシュハンドラーは扱わない。[送信処理](../src/runtime_cli/http_host.rs) · [テスト](../src/runtime_cli/http_host/tests.rs)

✅ HTTP/2 の `PUSH_PROMISE` を受信し、元の Wasmtime ストアで Java のハンドラーを呼び出す。受け入れた応答は個別の `CompletableFuture` で取得する。平文 h2c のストリーム 1 に届く 2 件から 1 件だけを受け入れ、本文、URI、疑似ヘッダー、要求と応答のバージョンを OpenJDK 25.0.2 と比較した（`bash tests/compare-runtime.sh --http2-push`）。Rust では親の応答ヘッダーの前後にプッシュを送り、親の完了後も両方の本文を取得できることを確認した。[受信](../src/runtime_cli/archive/http/h2_exchange.rs) · [Java への転送](../src/runtime_cli/archive/http/asynchronous/push.rs) · [比較アプリ](../tests/fixtures/Http2PushProbe.java)

✅ Rust の TLS 通信層で、受け入れたプッシュ応答に親の TLS セッションと接続識別子を引き継ぐ。メモリ上で ALPN による HTTP/2 接続を確立し、親応答を破棄した後のセッションと接続識別子を検証した。[TLS テスト](../src/runtime_cli/http_tls.rs)

✅ 親のストリーミング応答を返した後に届く HTTP/2 プッシュを、親の読み取りや購読を待たずに受信する。受信側が元の Wasmtime ストアの I/O 待機を解除し、Java のハンドラーを実行する。`bash tests/compare-runtime.sh --http2-late-push` では親応答の取得後に別のリクエストで送信を許可し、子の本文を親より先に読み取った。OpenJDK 11.0.29・17.0.17・21.0.9・25.0.2 と両ケースで一致した。[InputStream](../tests/fixtures/Http2LatePushProbe.java) · [Flow.Publisher](../tests/fixtures/Http2PublisherPushProbe.java)

✅ 組み込み HTTP の final クラスに一致する WasmGC 型とメソッドが呼び出し元にある場合、その実装を優先する。これにより `Flow.Subscription.request` が同じモジュール内の購読先に届き、`BodySubscribers.ofString` でプッシュと親の本文を取得できる。[仮想メソッドの選択](../src/wasm/bytecode/link.rs)

**✅ 実行時に定義したクラスの公開メソッドを再利用** [比較テスト](../tests/fixtures/CrossImageCallbackProbe.java) で別の Wasm からのプリミティブ引数、状態共有、共変戻り値、例外と `getMessage` のオーバーライドを OpenJDK 17・21・25 と照合。Java 25 の計測用 JAR で、最初の 3 呼び出しに伴う `CompilationMXBean` の増分は 18,724 ms から 0 ms に減少した。継承した公開メソッドと参照引数にも対応。Java 25 の同一 Wasm で、継承メソッド、File・文字列、null、バイト配列の操作を含む初回呼び出しの追加コンパイル時間は 15,717 ms から 0 ms に減少。対応するエクスポートがない場合は従来の経路を残す。

**✅ インターフェースの既定メソッドを再利用** 動的クラスのコンパイル時に、既にリンクした Wasm が参照する標準インターフェースの呼び出しについて、最も具体的な公開既定メソッドを解決して公開する。[比較テスト](../tests/fixtures/CrossImageDefaultProbe.java) でアプリ側の既定メソッドと標準の `LongPredicate.negate()` を OpenJDK 17・21・25 と照合し、初回呼び出し時の追加コンパイル時間が 0 ms であることを確認した。

**✅ HTTP/2 応答取得の追加コンパイルを削減** 実行中の Wasm に実装があり、登録済みの実クラスが一致するとき、標準 HTTP 応答・リクエストと一部のヘッダー用コレクションのメソッドをその場で呼び出す。Java 25 の同一 JAR、デバッグ版、AOT キャッシュなしのローカル計測で `Http2PushProbe` は 57.82 秒から 2.31 秒。テストサーバーの 8 秒の待機制限でもストリーム 3 の再利用を確認。平文は 11・17・21・25、TLS は 25 で比較。生成 Wasm はこの計測で 2,178 バイト増加。別の Wasm が実装するリクエストと応答も [Java 25 で比較](../tests/fixtures/CrossImageHttpOverridesProbe.java) し、独自のメソッド名・ステータス・本文が一致した。

✅ 同じ h2c 接続のストリーム 1 と 3 に異なるハンドラーを指定し、各プッシュが対応するマップだけに格納されることを確認した。2 回目に新しい接続を開くとテスト用サーバーが拒否する。`bash tests/compare-runtime.sh --http2-push` で OpenJDK 11.0.29・17.0.17・21.0.9・25.0.2 と一致した。別モジュールから返されたクライアントの Cookie、プロキシ選択、リダイレクトと非同期 POST は `--http-cross-image` で OpenJDK 25.0.2 と一致した。

✅ TLS 上の HTTP/2 サーバープッシュを `bash tests/compare-runtime.sh --http2-tls-push` で比較した。OpenJDK 11.0.29・17.0.17・21.0.9・25.0.2 の各バージョンで、同じ接続での受け入れと拒否、ストリーム 3 の別ハンドラー、親を読み取る前の `InputStream` と購読前の `Flow.Publisher` への遅延プッシュが javawc-cli と一致した。プロトコル、接続先、証明書数、親子間の暗号スイートとセッション ID の一致も比較した。テスト用の証明書を信頼しない実行では `SSLHandshakeException` を確認した。[TLS 用テストサーバー](../tests/fixtures/http2_push.py)

✅ 受け入れたプッシュ応答にもクライアントの `Executor` を引き継ぐ。本文ハンドラーの実行中にスレッドローカル値を調べ、指定した Executor 内で呼ばれることを確認した。同じプッシュを二重に受け入れた場合の `IllegalStateException` のメッセージも比較した。[比較アプリ](../tests/fixtures/Http2PushProbe.java)

バイナリ経路の `sendAsync` は、Rust の通信タスクを開始して `CompletableFuture` を返す。複数の通信は並行し、完了結果は呼び出し側の WasmGC ストアで Java オブジェクトになる。`get(timeout, unit)` の待ち時間が切れても通信は続き、`cancel(true)` は進行中の通信を中断する。Java 21 以降の `shutdown()` は新規要求を拒否し、受理済みの通信を完了させる。`shutdownNow()` は未完了の通信を中断する。`awaitTermination(Duration)` の待機中は他の Java スレッドを実行でき、割り込みを処理する。`close()` は割り込み時に未完了の通信をキャンセルし、割り込みフラグを復元する。クライアントは明示的な `ProxySelector` または作成時の既定セレクターを使う。組み込みの既定セレクターはリクエストごとに Java のプロキシプロパティと除外パターンを評価する。HTTP は絶対 URI を送り、HTTPS は通信ごとに CONNECT トンネルを作る。リダイレクトは決定済みのルートを引き継ぐ。HTTP の転送と HTTPS CONNECT は Basic プロキシ認証に対応し、接続先とプロキシの認証情報を別々に管理する。デスクトップ環境のプロキシ検出は実装途上。[非同期送信の Rust 実装](../src/runtime_cli/archive/http/asynchronous.rs) · [Future の実装](../src/wasm/bytecode/concurrent.rs) · [終了処理の比較](../tests/fixtures/HttpClientLifecycleProbe.java) · [プロキシの比較](../tests/fixtures/HttpProxyProbe.java) · [既定のプロキシの比較](../tests/fixtures/HttpDefaultProxyProbe.java) · [プロキシ認証の比較](../tests/fixtures/HttpProxyAuthenticationProbe.java)

**✅ HTTP ヘッダーの二分探索と空マップ**　[ヘッダーの比較](../tests/compare-http-header-views.sh) で OpenJDK 11・17・21・25 と照合した。空ヘッダーは `Map.of()` を共有し、値がある場合は整列済みの名前とリストを二分探索する。65 種類のヘッダー、重複値、範囲内外の欠落キー、Unicode の大小文字を確認した。`--loopback` で [同期・非同期の応答](../tests/fixtures/HttpHeadersProbe.java) を、Java 25 では `--http-cross-image` で [モジュール間の参照](../tests/fixtures/CrossImageHttpProbe.java) を比較した。

**✅ HTTP ヘッダーの参照同一性を比較済み** [比較テスト](../tests/compare-http-header-views.sh) で OpenJDK 11・17・21・25 と一致。名前の大文字小文字を変えても `allValues()` と `firstValue()` は `map()` と同じリストと文字列を返す。フィルターで除外した名前や存在しない名前の空リスト、変更の拒否、ビルダー更新後の既存リクエストも確認した。

リクエストとレスポンスの `HttpHeaders` は名前の大文字小文字を区別せず、同名ヘッダーの値を元の順序で返す。`map()` のマップ、値リスト、エントリーは変更できない。`HttpHeaders.of` は空白を除いた名前と値でフィルターを呼び、採用された値をコピーする。`firstValueAsLong` は Java の数値解析を使い、`stream()` を呼べる `OptionalLong` を返す。[ヘッダーの Rust 実装](../src/runtime_cli/archive/http/headers.rs) · [Java HttpHeaders](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpHeaders.html)

**✅ 完了** JAR リソースから動的に定義したクラスが作った `HttpClient` を、別の Wasm で同期・非同期送信に使用できる。Java 21・25 の OpenJDK と javawc-cli で同じ JAR を使い、ローカル HTTP サーバーへの GET、302 から 200 への追従、`previousResponse()`、非同期 POST の本文、`ProxySelector` の呼び出し、各応答での `CookieHandler` の処理結果を照合した。再検証には `bash tests/compare-runtime.sh --http` を使う。[比較用アプリ](../tests/fixtures/CrossImageHttpProbe.java) · [一時サーバー](../tests/fixtures/cross_image_http.py)

`HttpClient.Builder.cookieHandler()` はアプリケーションで実装した `CookieHandler` を保持する。同期・非同期送信とリダイレクトの各ホップで、送信前に `get()`、応答時に `put()` を呼ぶ。引数のヘッダーは読み取り専用で、コールバックが投げた Java 例外を呼び出し元へ伝える。`CookieManager` はメモリー内の既定 `CookieStore` と `CookiePolicy` を使う。取得した `HttpCookie` はストア内の同じオブジェクトを参照し、Cookie を送るときに接続先のパス、ポート、セキュリティ属性を適用する。`CookieHandler` のグローバル既定値も設定・取得できる。`getCookies()` は追加・置換・削除・期限切れを反映する変更不能なビューを返す。旧式の有効期限表記のうち、2 桁年と数値の GMT オフセットに対応する。`URLConnection` への統合は実装途上。[Cookie の処理](../src/runtime_cli/archive/http/cookies.rs) · [比較用フィクスチャ](../tests/fixtures/HttpCookieHandlerProbe.java) · [CookieManager の比較](../tests/fixtures/HttpCookieManagerProbe.java)

`BodyPublishers.ofString(String, Charset)` と `BodyHandlers.ofString(Charset)` は、指定された文字セットを使う。引数なしの文字列ハンドラーは、応答の `Content-Type` を読んで文字セットを選び、未指定または未対応なら UTF-8 を使う。`BodySubscribers.ofString(Charset)` と `ofByteArray()` は、渡された各 `ByteBuffer` の現在位置から上限までを蓄積し、転送完了後に結果を返す。異常終了時は原因を保持し、完了後は蓄積用バッファの参照を解放する。[購読処理](../src/wasm/bytecode/http/handled/body.rs) · [Java BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)

**✅ [HTTP 応答本文の不正なバイト列](../tests/fixtures/HttpContentTypeProbe.java) を OpenJDK 11・17・21・25 と比較済み。** `file.encoding=ISO-8859-1` で既存 32 ケースと追加 6 ケースが一致した。文字コードの指定なし・未知の名前・UTF-8 指定での不正なサロゲートと末尾の欠損、UTF-16BE の壊れたペア、UTF-8 BOM、CESU-8 を同期・非同期の `ofString()` と `ofLines()` で確認した。Java 25 では `--websocket-opening` も比較済み。

**✅ 比較済み** [HTTP 応答の文字コード判定](../tests/fixtures/HttpContentTypeProbe.java) は Servlet 用の MIME パラメーター解析と分離し、対象 Java バージョンの文字セット別名表を参照する。`bash tests/compare-runtime.sh --http-content-type` で OpenJDK 11・17・21・25 と比較した。空白、引用符、重複指定、別名、未知の文字セットを含む 32 通りの応答に対して、同期・非同期の `ofString()`、`ofLines()`、UTF-8 明示指定の UTF-16 コード単位が一致した。 さらに引用符付きのキーなし項目、タブ、空値など 11 通りで、HTTP/1.1 から受信したヘッダー値と本文、アプリが独自の `ResponseInfo` を渡した場合の本文を同じ 4 バージョンで照合した。

**✅ OpenJDK 8・11・17・21・25 と比較済み。** `HttpCookie` の有効期限と `SimpleDateFormat` で英語の標準時・夏時間の名称を共有した。[Cookie 解析](../tests/fixtures/HttpCookieParseProbe.java) と [日付解析](../tests/fixtures/DateFormatParseProbe.java) に日本標準時、ニューファンドランド標準時、冬の日付に対する夏時間の明示などを追加。再実行は `tools/low-load bash tests/compare-runtime.sh --date-zone-names`。[参照 JDK から作成した英語名の表](../tools/zone-parse-names.py) により、ネパール、チャタム諸島、ロードハウ島などの地域名と Java のバージョンごとに異なる地域 ID に対応した。英語以外の名称と同名の地域がある場合の現在のタイムゾーン優先は残課題。

**✅ WebSocket の CookieHandler と CookieManager を比較済み** [Cookie の比較](../tests/compare-websocket-cookies.sh) で、OpenJDK 11・17・21・25 の ws と wss について送信ヘッダー、101 と 403 の受信ヘッダー、get と put の例外を確認した。同じアプリで標準 CookieManager に切り替え、受信した Cookie を再接続時に送信するところまで全 8 ケースで一致した。

**✅ WebSocket の TLS 接続を比較済み** `bash tests/compare-runtime.sh --websocket-tls` で OpenJDK 11・17・21・25 と比較した。テスト用証明書を信頼した場合は平文と同じフレーム転送、別の証明書だけを信頼した場合は `SSLHandshakeException` を確認した。不正フレームに対して OpenJDK は切断応答が届く前に接続が閉じる場合があり、届いた場合にコードを検査する。javawc は不正な継続フレームで 1002、不完全な UTF-8 で 1007 の受信を必須としてテストした。送信待ちは最大 1 秒とした。Java 25 では平文と HTTP/2 の TLS プッシュ 3 件も再確認した。

**✅ WebSocket 接続後のフレームと切断処理を比較済み** `bash tests/compare-runtime.sh --websocket-frames` で OpenJDK 11・17・21・25 と同じ JAR を実行した。[Java リスナー](../tests/fixtures/WebSocketFramesProbe.java) の通知内容と [ローカルサーバー](../tests/fixtures/websocket_frames.py) が受信したマスク付きフレームを検査した。分割したテキストとバイナリ、UTF-8 の途中に挟んだ Ping、自動 Pong、直接バッファの送信、クライアントからの切断、ステータスなしの切断への応答、`onClose` の例外完了を確認した。予期しない継続フレームと不完全な UTF-8 では接続の終了と `ProtocolException` の原因型・メッセージも照合した。平文のループバック接続を対象とする。

**✅ WebSocket 接続開始時の検証と送信内容を比較済み** `bash tests/compare-runtime.sh --websocket-opening` で OpenJDK 11・17・21・25 と比較した。[引数の検証](../tests/fixtures/WebSocketValidationProbe.java) では URI、ヘッダー、サブプロトコルの例外と検査順を照合した。[送信内容](../tests/fixtures/WebSocketTargetProbe.java) ではローカルサーバーに届くパス、クエリー、Host、非 ASCII ヘッダー値、サブプロトコルと Upgrade を確認した。両テストを既定設定と `jdk.httpclient.allowRestrictedHeaders=host,connection` で実行した。サーバーが接続を拒否する場合の比較で、接続成立後のフレーム転送は対象外。

**✅ 比較済み** `bash tests/compare-runtime.sh --http-api` で、Java 8 は [HTTP クラスの可視性](../tests/fixtures/HttpApiAvailabilityProbe.java)、Java 11・17・21・25 は [java.net.http の公開 22 型](../tests/fixtures/HttpApiProbe.java) を OpenJDK と比較した。型の修飾子・継承関係、公開フィールド 7 件、public・protected コンストラクタ 5 件、各版で 146・148・155・158 件の公開宣言メソッドの修飾子・型消去後のシグネチャ・例外宣言順が一致した。`WebSocket.NORMAL_CLOSURE` の読み取り、`WebSocketHandshakeException` の反射生成と原因の二重設定も確認した。各メソッドの動作の網羅検証は別途必要。

**✅ 比較済み** `java.net.http` の [ジェネリック型情報](../src/runtime_data/http-signatures.tsv) をリフレクションと仮想 `.class` で共有する。OpenJDK 11・17・21・25 と同一の JAR を使い、型変数と境界、親クラス・インターフェイス、コンストラクタとメソッドの引数型、戻り値型の表示を比較した。`virtual_http_classes_preserve_generic_signatures` では仮想クラスを再解析し、各版で 79・80・80・83 件の `Signature` 属性、Rust 実装へのバインディングを示す属性、具象メソッドのスタブを確認した。

**✅ 比較済み** [HTTP の HEAD ビルダー](../tests/fixtures/HttpHeadProbe.java) は Java 18 以降で公開し、標準ビルダーの本文解除と独自ビルダーへのデフォルトメソッドの委譲を Java 21・25 で照合した。Java 11・17 での非公開もリフレクションで確認した。[HTTP/1.1 の HEAD 応答](../tests/fixtures/HttpMethodWireProbe.java) は OpenJDK 11・17・21・25 と比較し、`Content-Length: 123` のヘッダーを保持したまま同期・非同期とも本文が空になることを確認した。

✅ HTTP メソッド名の検証。OpenJDK 11・17・21・25 と [ビルダー](../tests/fixtures/HttpRequestMethodProbe.java) および [独自リクエスト](../tests/fixtures/HttpRequestSubclassProbe.java) の例外、アクセサーの呼び出し順を比較する。`CONNECT` のみを拒否し、`connect` と `Connect` は元の表記で送信する。[HTTP/1.1 の同期・非同期送信](../tests/fixtures/HttpMethodWireProbe.java) では空の小文字・混在表記の CONNECT で長さを省略する。本文がある場合、受信側が終端を判断できるよう javawc は転送情報を保持する。固定長の本文でも長さを省略する OpenJDK とは差が残る。

`BodyHandlers.ofByteArrayConsumer` と `BodySubscribers.ofByteArrayConsumer` は各バッファーを独立したバイト配列として渡し、EOF で空の `Optional` を通知する。`HttpRequest.newBuilder(request, filter)` はヘッダーの値ごとにフィルターを呼び、元のボディーパブリッシャーやタイムアウトを保持する。`Builder.headers(String...)` は名前と値を順番に追加する。`expectContinue(true)` を設定した要求とそのコピーは `Expect` を送る。通信処理は `100 Continue` まで本文を遅延させ、待機中に最終応答を受けた場合は本文を開かない。Java 24 以降では中間応答を5秒待った後に本文を送る。以前の対象バージョンでは中間応答またはリクエストのタイムアウトを待つ。[バイト配列の購読](../src/wasm/bytecode/http/handled/byte_consumer.rs) · [リクエストのコピー](../src/wasm/bytecode/http/request_builder.rs) · [比較用フィクスチャ](../tests/fixtures/HttpRequestCopyAndConsumerProbe.java) · [Expect の比較](../tests/fixtures/HttpExpectContinueProbe.java)

`BodyHandlers.ofInputStream()` は最終応答のヘッダー到着時にレスポンスを返し、本文を WASI HTTP ストリームから必要に応じて読み取る。EOF と `close()` で接続を解放する。`shutdown()` の呼び出し後も既存のストリームは読み続けられ、開いている通信が完了するとクライアントが停止する。`shutdownNow()` は読み取りを中断して接続を閉じる。`InputStream.transferTo(OutputStream)` は一定サイズの配列を再利用し、実際の入出力実装を仮想呼び出しする。[本文の Rust 実装](../src/runtime_cli/archive/http/incoming.rs) · [Java BodyHandlers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofInputStream())

`BodyHandlers.ofPublisher()` もヘッダー到着時にレスポンスを返す。購読者は一つに限り、要求数に応じて読み取り専用の `ByteBuffer` を変更不能な `List` に入れて渡す。ホストは一つの WASI フレームを先読みし、アプリに渡すバッファは最大 16 KiB とする。終端、読み取りエラー、キャンセルをクライアントの終了処理に連携する。独自の `BodyHandler` と `BodySubscriber` は実装途上。[レスポンスの Flow 実装](../src/runtime_cli/archive/http/response.rs) · [Java BodyHandlers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofPublisher())

**✅ HTTP の CompletableFuture を比較済み** [比較テスト](../tests/compare-http-future-views.sh) で Java 11・17・21・25 の非同期 GET、送信待ちの cancel(false)、copy、newIncompleteFuture、後続処理への結果伝播、obtrudeValue と obtrudeException の拒否を確認した。[送信待ちのキャンセル比較](../tests/compare-http-future-cancel.sh) で cancel(true) と cancel(false) を元の Future と派生先に適用し、例外の種類、完了状態、サーバーが受信したリクエストを照合した。独自 Executor の型付きキューで Runnable の instanceof、配列格納、ArrayDeque の操作も確認した。

**✅ HTTP の Cookie・認証コールバック失敗を比較済み** [比較テスト](../tests/compare-http-callback-failure.sh) で OpenJDK 11・17・21・25 の CookieHandler.get、put と HTTP 401 に対する Authenticator の例外を照合した。標準・独自ハンドラーの send と sendAsync で、例外型、メッセージ、原因と元の例外の同一性を各版 24 ケース確認した。

**✅ HttpClient の応答ハンドラー例外と TLS 接続失敗を比較済み** [比較テスト](../tests/compare-http-handler-failure.sh) で OpenJDK 11・17・21・25 の send と sendAsync を照合した。12 種類の例外について型、原因、元の例外との同一性を確認した。信頼されていない TLS 証明書を使った接続では標準・独自ハンドラーの例外型と直接原因を検証した。TLS 診断文言や証明書検証の下層の例外は比較対象外。

**✅ HttpClient.send の割り込みを比較済み** [比較テスト](../tests/compare-http-interrupt.sh) で Java 11・17・21・25 の HTTP/1.1 を検証した。送信前の割り込みと引数検査の順序、標準・独自 BodyHandler での受信中の割り込み、割り込みフラグ、接続を維持する Java 11 と切断する Java 17 以降の差を照合した。

**✅ HTTP/1.1 本文受信中のキャンセルを比較済み** [比較テスト](../tests/compare-http-inflight-cancel.sh) で Java 11・17・21・25 の本文の最後のバイトを保留し、cancel(true) と cancel(false) を呼んだ。既定・直接実行・完了通知を一時保留する Executor、標準・独自 BodyHandler、元の Future とコピーを組み合わせ、各 24 通り、合計 96 件で例外、完了状態とサーバーが観測した切断が一致した。

**✅ HTTP/2 の同期送信中の割り込みを比較済み** `bash tests/compare-http2-cancel.sh --interrupt` で Java 11・17・21・25 の平文と TLS 計 64 件を照合した。初回と再利用時の応答待機、本文受信中、並行通信中の割り込み、例外、フラグ、ストリームのリセット、接続再利用と他のストリームの本文を確認した。

**✅ HTTP/2 の多重化中のキャンセルを比較済み** [比較テスト](../tests/compare-http2-cancel.sh) で Java 11・17・21・25 の平文・TLS 計 64 件を確認した。2 本のうち一方をキャンセルした後、もう一方の本文を最後まで受け取り、同じ接続で次の要求を開始できた。別の単一ストリーム試験で OpenJDK 25 の TLS 例外に一度揺れがあり、再比較では一致した。

**✅ HTTP/2 のキャンセルと接続再利用を比較済み** [比較テスト](../tests/compare-http2-cancel.sh) で Java 11・17・21・25 の平文と TLS の HTTP/2 接続を使用し、応答ヘッダー受信前と本文受信中、標準・独自 BodyHandler、元の Future とコピー、cancel の引数を組み合わせた。計 128 件で完了状態、例外、RST_STREAM の有無とコードが一致し、次の要求で同じ接続を再利用した。独自 BodyHandler で応答ヘッダー受信前に cancel(false) を呼んでも、GC が通信を中断しないようにした。

**✅ HTTP とファイルマッピングの連携を比較済み** [比較テスト](../tests/compare-http-mapped-buffers.sh) で Java 11・17・21・25 の読み取り専用スライス、部分読み取り、UTF-8 の行分割と同期・非同期 POST を確認した。BodyPublishers.fromPublisher はマップした範囲を Rust 側の送信バッファに直接読み込み、Java の中間配列を省く。旧形式の Wasm でも比較済み。

**✅ HTTP 本文のバッファ読み取りを比較済み** [比較テスト](../tests/compare-http-body-ownership.sh) で Java 11・17・21・25 の BodySubscribers.ofByteArray と ofString が onComplete 時にバッファを読み取ることを確認した。分割した UTF-8、同一バッファの再送、失敗時の位置保持、ループバックサーバーへの同期・非同期 POST も比較した。

<a id="scope-tls"></a>

**✅ HttpClient と TLS のパケット設定を Java 11・17・21・25 で比較済み** [比較テスト](../tests/compare-http-client-packet.sh)で `SSLParameters` の最大パケットサイズと再送設定、負の値の拒否、`HttpClient.Builder` と `HttpClient` が保持する設定の独立性を照合した。`SSLContext`・`SSLEngine`・`SSLSocket`・`SSLServerSocket` の初期値と、エンジンおよびソケットに設定した値の再取得も確認した。

[送信レコードの比較](../tests/compare-tls-records.sh)では TLS 1.2 と 1.3 で上限を 1,024 バイトとし、5,000 バイトを分割送信して各レコードが上限内に収まることを Java 11・17・21・25 と照合した。新規接続時に OpenSSL の平文断片長を設定する。暗号方式が未確定の段階で 85 バイトを確保し、平文は 512～16,384 バイトに制限する。小さい上限は超える場合があり、分割位置は OpenJDK と異なり得る。`setEnableRetransmissions` は DTLS のハンドシェイク専用なので TCP 上の TLS では再送を行わない。DTLS は未実装。Rust 側の [TLS エンジンのテスト](../src/runtime_cli/archive/crypto/engine.rs) でも分割後のレコードを復号し、送信したバイト列との一致を確認した。

**✅ HttpClient と Builder の設定取得を比較済み** [比較テスト](../tests/compare-http-client-views.sh) で Java 11・17・21・25 の実装クラス名、修飾子、既定値、5 種の Optional の参照同一性と Builder 再利用後の設定保持を確認した。

**✅ リダイレクト履歴と空の Optional の共有を比較済み** [ループバック比較](../tests/compare-http-response-views.sh) で OpenJDK 11・17・21・25 の 307 → 302 → 200 の応答、独自ハンドラーの ResponseInfo、ヘッダーの参照同一性、previousResponse と sslSession の繰り返し取得を照合した。アプリとランタイムの Wasm 間で Optional.empty() を共有する。平文 HTTP を使い、SSL セッションがない場合を検証した。

**✅ 送信時の HTTP リクエストを比較済み** [ループバック比較](../tests/compare-http-sent-request.sh) で Java 11・17・21・25 の同期 GET、非同期 POST と再送を確認。ビルダーの生成物と送信ごとの HttpRequestImpl を分け、HttpResponse.request() の型・参照同一性、ヘッダー、バージョン、本文とタイムアウトの取得結果を照合した。リダイレクトと HTTP/2 プッシュは今回の比較対象外。

**✅ HTTP リクエストの参照同一性を比較済み** [比較テスト](../tests/compare-http-request-views.sh) で OpenJDK 11・17・21・25 のビルダーとリクエストの具体型、同一リクエストで繰り返し取得するヘッダーと Optional の参照、ビルダーのコピーと変更後も既存のリクエストが値を保持することを確認した。

**✅ HTTP ビルダーの入力検証を比較済み** [比較テスト](../tests/compare-http-builder-validation.sh) で Java 11・17・21・25 の URI のスキーム・ホスト検査、設定失敗時の状態保持、リクエストと接続のタイムアウト検査が一致した。スコープ付き IPv6 や 65535 を超えるポートはリクエスト作成までを確認した。

**✅ HTTP リクエスト本文の生成を比較済み** [比較テスト](../tests/compare-http-publisher-factories.sh) で OpenJDK 11・17・21・25 と一致。`BodyPublishers` がバイト列、文字列、空の本文から作る具体型と継承関係、長さと購読結果、配列範囲、null、`fromPublisher` の不正な長さを確認した。詳細な NullPointerException の引数名は参照 JDK のデバッグ情報に依存する。

**✅ [HTTP 文字列本文の送信](../tests/fixtures/HttpByteUploadProbe.java) を OpenJDK 11・17・21・25 と比較済み。** `BodyPublishers.ofString` と `String.getBytes` は WasmGC の UTF-16 配列を借用して変換する。既定の UTF-8、明示した ISO-8859-1 と UTF-16、空文字列、孤立サロゲート、16 KiB 境界にかかる補助文字を確認した。`--http-byte-upload` で各 5 本文を同期と非同期で再送し、`contentLength()`、HTTP ヘッダーの長さ、受信バイト列が一致した。

**✅ HTTP のバイト配列と文字列の購読・送信を比較済み** `BodyPublishers.ofByteArray` は購読ごとに指定範囲を `onSubscribe` の前にコピーし、`ofString` と同様に最大 16 KiB ずつ要求数に応じて渡す。`bash tests/compare-runtime.sh --http-byte-publisher` で購読間の独立性、再入、無効な要求、キャンセル、空の本文を確認した。`--http-byte-upload` では `fromPublisher` を介した同期・非同期 POST の 32,769 バイトを全件照合した。両テストとも OpenJDK 11・17・21・25 と一致した。

`BodyPublishers.ofInputStream(Supplier)` の本文は、WASI HTTP から要求された分だけ WasmGC ストア上で Java のストリームを読み取り、HTTP/1.1 のチャンクとして送信する。本文の再送が必要なリダイレクトではサプライヤを再度呼び出す。同じストアで別の同期リクエストを待つ間にも非同期アップロードを進める。[送信本文の Rust 実装](../src/runtime_cli/archive/http/upload.rs) · [Java BodyPublishers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofInputStream(java.util.function.Supplier))

`BodyPublishers.concat()` は本文パブリッシャーを順番に購読する。残った要求数を次の購読へ引き継ぎ、キャンセルを現在のパブリッシャーに伝える。直接の Flow 購読と、リダイレクトで本文を再送する経路に対応する。[連結パブリッシャーの実装](../src/wasm/bytecode/http/aggregate.rs) · [比較用フィクスチャ](../tests/fixtures/HttpConcatPublisherProbe.java)

`BodyPublishers.ofFile(Path)` は WASI プリオープン上のファイルを購読ごとに開き、要求数に合わせて最大16 KiBずつ読み込む。307 などによる本文の再送でもファイルを開き直す。直接の Flow 購読にも対応し、完了、キャンセル、失敗でファイルを閉じる。Java 11 は `contentLength()` の呼び出しごとに長さを取得し、Java 17 以降は作成時の長さを用いる。[ファイル本文の Rust 実装](../src/runtime_cli/archive/filesystem/http_input.rs) · [OpenJDK 11 のファイルパブリッシャー](https://github.com/openjdk/jdk11u/blob/master/src/java.net.http/share/classes/jdk/internal/net/http/RequestPublishers.java) · [Java BodyPublishers.ofFile](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofFile(java.nio.file.Path))

`BodyHandlers.ofFile(Path)` と `BodySubscribers.ofFile(Path)` は購読時に WASI プリオープン上の保存先を開き、受信した `ByteBuffer` の現在位置から上限までを書き込む。完了時はファイルを閉じて指定された `Path` を返す。既定の `CREATE` と `WRITE` は既存ファイルの末尾を保つ。切り詰め、追記、排他的作成は明示したオプションに従う。失敗時は元の例外を返し、書き込み済みの範囲はディスクに残る。[ファイル購読処理](../src/wasm/bytecode/http/handled/file.rs) · [OpenJDK の PathSubscriber](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/java.net.http/share/classes/jdk/internal/net/http/ResponseSubscribers.java#L148-L223)

`BodyHandlers.ofFileDownload` は WASI プリオープン上の保存先ディレクトリを確認し、最初の `Content-Disposition` ヘッダーの `attachment` と `filename` からファイル名を決める。パス区切りより前の部分を除去し、不正なファイル名は Java の I/O 例外で返す。オプションに従って既存のファイル購読処理で保存する。独自のファイルシステムプロバイダーは実装途上。[保存名と例外の処理](../src/runtime_cli/archive/http/download.rs)

独自の `BodyPublisher` と `BodyPublishers.fromPublisher` は、Rust の送信処理が必要とするたびに WasmGC ストア上で `Subscription.request(1)` を呼び出す。`ByteBuffer` の残りの範囲を使用し、固定長では本文の不足と超過を検出する。継続処理から後で届く本文や、キャンセル後に到着した `onSubscribe` も処理する。各リダイレクトの再送は新しく subscribe する。[Flow の Rust 実装](../src/runtime_cli/archive/http/upload/flow.rs) · [Java BodyPublisher](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublisher.html)

`BodyPublishers.ofByteArrays` は購読ごとに新しいイテレーターを取得し、要求された分を最大 16 KiB のバッファーに分けて渡す。リダイレクトの再送でも改めて列挙する。Java 11 では固定長を計算して保持し、Java 17 以降では長さ未確定として送る。[Flow の配列本文](../src/wasm/bytecode/http/iterable.rs) · [同期・非同期アップロードの比較](../tests/fixtures/HttpIterablePublisherProbe.java)

`BodySubscribers.mapping` は下流の完了ステージの結果へ Java アプリケーションの WasmGC ストア上で変換を適用する。Java 25 の `BodyHandlers.limiting` と `BodySubscribers.limiting` は各バッファーの残りバイト数を数え、本文が上限を超えると購読をキャンセルして `IOException` を通知する。[本文の変換と制限](../src/wasm/bytecode/http/handled/decorators.rs) · [同期・非同期の比較](../tests/fixtures/HttpBodyDecoratorsProbe.java)

`BodyHandlers.buffering` と `BodySubscribers.buffering` は受信バッファーをスライスし、下流からの要求に応じて指定サイズの単位と最後の端数を渡す。キャンセルは上流に伝える。`ofInputStream` と `ofPublisher` を `buffering` や `limiting` で包んだ場合も、共通の Flow 経路で先頭データを転送終了前に読める。[本文のバッファリング](../src/wasm/bytecode/http/handled/buffering.rs) · [ライブ Publisher の比較](../tests/fixtures/HttpLivePublisherProbe.java) · [ライブ InputStream の比較](../tests/fixtures/HttpLiveInputStreamProbe.java)

`BodyHandlers.ofLines` と `BodySubscribers.ofLines(Charset)` は本文を増分デコードして `Stream<String>` として渡す。バッファーをまたぐ文字と改行を保持し、最終チャンクより前に確定した行を取り出せる。ストリームを閉じると受信中の転送をキャンセルする。[行のデコード](../src/wasm/bytecode/http/handled/lines.rs) · [比較用フィクスチャ](../tests/fixtures/HttpLineBodyProbe.java)

**✅ 実装済み** [増分デコーダー](../src/runtime_cli/archive/decoder.rs) は Wasm の `byte[]` の指定範囲をデコード中だけ借用し、受け渡し用の一時配列を省く。`ofLines()` で同じバッファー内に収まる行はデコード結果から直接 Java の `char[]` に転送する。次の入力を待つ行だけ途中の文字列を退避する。

`BodyHandlers.fromLineSubscriber` と `BodySubscribers.fromLineSubscriber` は要求された行数を上限として下流に渡す。任意の区切り文字を連続する UTF-16 コード単位として照合し、入力バッファーをまたぐ部分一致も保持する。要求が残っていない状態で EOF を受け取った場合も、区切り文字のない最終行を後続の要求まで保持する。このケースでは OpenJDK 21・25 との出力差を確認した。[購読処理](../src/wasm/bytecode/http/handled/line_subscriber.rs) · [比較用フィクスチャ](../tests/fixtures/HttpLineSubscriberProbe.java)

バイナリ経路は `thenApply`、`thenAccept`、`thenRun`、`thenCompose`、`exceptionally`、`exceptionallyCompose`、`handle`、`whenComplete` の完了を反復処理する。コールバックは待機中、コンパイル済みのループ入口、Servlet の定期処理で元の WasmGC ストアに戻り、Java の参照と例外を受け取る。[後続処理の Rust 実装](../src/runtime_cli/archive/stages.rs) · [Java の呼び出し](../src/wasm/bytecode/concurrent/stages.rs) · [CompletionStage](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/concurrent/CompletionStage.html)

**✅ 実装・比較済み** `CompletionStage` と `CompletableFuture` の `thenCombine`、`thenAcceptBoth`、`runAfterBoth` は両入力が完了した時点で引数順に結果を渡す。両方が失敗した場合は左側の例外を優先する。[通常の Future](../tests/fixtures/FutureBothProbe.java) では同一入力、null 値、失敗、キャンセル、コールバックの例外を OpenJDK 8・11・17・21・25 と比較した。[並行 HTTP 送信](../tests/fixtures/HttpBothProbe.java) は `bash tests/compare-runtime.sh --http-both` で再現できる。ループバックサーバーは右の応答を送ってから左を返す。

**✅ 実装・比較済み** [2件の先着処理](../tests/fixtures/FutureEitherProbe.java) に `applyToEither`、`acceptEither`、`runAfterEither` を追加した。登録時に両方が完了済みならレシーバーを選び、先に失敗すればコールバックを実行せず例外を伝える。[任意件数の先着処理](../tests/fixtures/FutureAnyProbe.java) の `CompletableFuture.anyOf` は、空の入力では未完了のまま待つ。登録時に完了済みの入力より後ろに null 要素がある場合、Java 8 では例外を投げ、11 以降では完了済みの結果を採用する。5版とも OpenJDK と一致した。HTTP は Java 11・17・21・25 で同じ2件の通信を `applyToEither` と `anyOf` から待ち、先着した応答オブジェクトの同一性と残りの通信の継続を確認した。

**✅ 実装・比較済み** [非同期コールバックの登録](../src/wasm/bytecode/concurrent/async_task.rs) と [Rust 側の再開処理](../src/runtime_cli/archive/stages.rs) を接続した。単一入力、両入力、先着処理の計14種類の `Async` メソッドに Executor 指定と省略の両形式を用意した。タスクは `AsynchronousCompletionTask` を実装し、実行直前にコールバックを取り出して二重実行を防ぐ。[投入・保留・拒否・キャンセルの比較](../tests/fixtures/FutureStageExecutorProbe.java) は OpenJDK 8・11・17・21・25、[例外回復の比較](../tests/fixtures/FutureRecoveryExecutorProbe.java) は 17・21・25 で一致した。登録時の完了状態によって例外の伝播を Executor に委ねるかどうかが変わるケースを含む。`--http-both` では 11・17・21・25 で HTTP 応答に対する `thenApplyAsync`、`applyToEitherAsync`、`thenCombineAsync` の戻り値と投入回数を比較した。[残課題「ゲスト Java の並列実行」](#todo-workers)。

<a id="scope-servlet-auth"></a>

**✅ Servlet の TLS 属性を比較済み** `bash tests/compare-servlet.sh --tls-attributes` で Tomcat 11、core Wasm、Component を照合した。平文、TLS 1.2 の HTTP/1.1、TLS 1.3 の HTTP/2 について通常・転送・非同期の計 9 ケースを確認した。HTTPS ではプロトコル、暗号スイート、鍵長、セッション ID を要求属性として取得できる。Servlet リスナーの OpenSSL キャッシュは最大 1,024 セッションで、両 TLS 版で再開を確認した。`--legacy-tls-attributes` では Tomcat 9 と旧 `javax.servlet.request` の暗号スイート・鍵長・セッション ID の取得と列挙を照合した。属性を利用するには WAR の再コンパイルと javawc の TLS リスナーが必要。[残課題「Servlet の認証と実行主体」](#todo-servlet-auth)。

WAR は `compile` と `serve` で配備できる。入口 Servlet を指定する場合は `compile --servlet` を使う。`WEB-INF/classes` と対象の `WEB-INF/lib` のクラスファイルから `@WebServlet`、`@WebFilter`、`@WebListener` を読み取り、URL・Servlet 名のマッピング、初期化パラメーター、起動順を配備記述子と統合する。`web.xml` とフラグメントの設定を優先し、順序指定と `metadata-complete` に従って走査対象を選ぶ。`@ServletSecurity` と配備記述子の許可・拒否、ロール、HTTP メソッド別の制約を適用する。同じ URL パターンでは記述子の制約が優先する。BASIC を宣言した WAR は `serve --realm` でロールを照合できる。プログラムからの認証は、ログイン時の既存セッション ID の更新とログアウト時の認証解除を扱う。`deny-uncovered-http-methods` は最もよく一致するセキュリティパターンで制約がないメソッドを 403 にする。`security-role-ref` は現在の配備先 Servlet の `isUserInRole` に適用する。`CONFIDENTIAL` と `INTEGRAL` が要求される平文の HTTP は既定で 403 とし、明示された HTTPS 転送先がある場合は認証前にリダイレクトする。組み込みの Servlet リスナーは `--tls-cert` と `--tls-key` で TLS を終端し、ALPN で HTTP/1.1 または HTTP/2 を選択する。実際の接続状態をリクエスト、ServletConnection、およびセッション Cookie に反映する。[バイナリのアノテーション走査](../src/wasm/http/servlet/binary_annotations.rs) · [Jakarta Servlet の配備メタデータ仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#assembling-the-descriptor-from-web-xml-web-fragment-xml-and-annotations)

`ServletContext` は `web.xml` のリクエスト既定文字コードを返し、起動中の setter で変更できる。フォーム本文のデコードでは、リクエストの上書き、`Content-Type` の charset、アプリケーションの既定値の順に選ぶ。[Servlet の文字コード](../src/runtime_cli/binary_servlet/parameters.rs) · [Tomcat との比較](../tests/fixtures/ServletContextEncodingProbe.java)

`ServletContext` はレスポンスの既定文字コードも起動中に設定できる。`getWriter()` 取得時に本文の文字コードを固定し、`resetBuffer()` では選択を維持する。`reset()` は選択を解除し、次の writer でヘッダーと本文に同じ文字コードを適用する。[レスポンスの文字コード](../src/runtime_cli/binary_servlet/response_encoding.rs) · [比較用フィクスチャ](../tests/fixtures/ServletResponseEncodingProbe.java)

`ServletContext.setInitParameter()` と `setSessionTimeout()` は起動中の設定を反映する。既存の初期化パラメーターの値を保ち、後続の起動コールバックから追加された値を参照できる。既定タイムアウトは新規セッションに適用する。[起動中の設定](../src/wasm/bytecode/servlet/context_settings.rs) · [Tomcat との比較](../tests/fixtures/ServletContextSettingsProbe.java)

**✅ 実装・比較済み** [`UnavailableException`](../src/wasm/bytecode/servlet/deployment/availability.rs) による Servlet 登録ごとの利用停止。直接リクエストで一時停止を起こした場合の 503 と `Retry-After`、恒久停止時の 404 と `destroy()`、停止中の後続リクエストの 404 を確認した。起動時と遅延初期化時の失敗、期限後の再初期化と処理再開を含む 14 件を `bash tests/compare-servlet.sh --unavailable` で OpenJDK 25 と Tomcat 11.0.27、コア Wasm、WASI HTTP コンポーネント間で比較した。 動的登録は `--dynamic-unavailable`（Jakarta、Tomcat 11）と `--legacy-unavailable`（javax、Tomcat 9）で各 17 件を比較した。同一クラスを別名で登録したときの停止状態の分離と、コンテナ生成・アプリ提供それぞれのインスタンスでの `destroy()` と `@PreDestroy` の呼び出しも確認した。

**✅ Servlet のロール宣言と登録情報を実装・比較済み** 起動時の `ServletContext.declareRoles` と登録済みコンポーネントの `@DeclareRoles` を `*` 制約に反映する。無効な要素より前の宣言を保持し、起動後の変更を拒否する。`**` の URL 制約と `isUserInRole` の違い、`@RunAs` から取得する登録情報も [比較用 WAR](../tests/fixtures/ServletDeclareRolesProbe.java) で確認した。`bash tests/compare-servlet.sh --declare-roles` と `--legacy-roles` で Tomcat 11.0.27、通常の Wasm、WASI HTTP コンポーネントを比較した。Jakarta 版と旧 `javax.annotation.security` 版の読み替え有効・無効の各条件で、認証済み 28 件と未認証 1 件の応答を確認した。拒否時はステータスを比較し、許可時は本文も照合した。[残課題「Servlet の認証と実行主体」](#todo-servlet-auth)。

**✅ Servlet のコンテキストパス指定を比較済み** `javawc-cli serve --context-path '/team/東京 shop' app.wasm` で配備先を指定できる。既定はルート配備。以前の Wasm は再コンパイルが必要。[比較テスト](../tests/compare-servlet.sh) の `--context-path` と `--context-utf8` で同じ WAR を Tomcat 11 と通常の Wasm および WASI HTTP コンポーネントで実行し、各 20 リクエストが一致した。初期化時のパス、受信時のエスケープとパスパラメーター、転送、インクルード、非同期再開、エラー時の元 URI、セッション Cookie、URL 書き換え、リダイレクト、静的ファイル、配備範囲外の応答を確認した。

**✅ javax.servlet の配備パス変換を比較済み** `--legacy-context-path` では同じ WAR を Tomcat 9 と比較し、`--legacy-context-utf8` では既定の変換を適用した WAR を Tomcat 11 の同等の Jakarta 版と比較した。両形式で各 20 件が一致した。日本語と空白を含む配備先では Tomcat 9 と 2 件の差がある。インクルード属性のパスはエンコード済みで、同じ配備先への URL にセッション ID を追加する点は Tomcat 11 に合わせている。

<a id="scope-push"></a>

[Servlet 6.1](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/http/HttpServletRequest.html#newPushBuilder()) は送信非対応時に `newPushBuilder()` が null を返すことを認めている。[Chrome の調査](https://developer.chrome.com/blog/removing-push) では性能改善が一貫せず、対応が終了した。現行の Servlet ホストは Hyper 経由で接続を処理し、プッシュを送る h2 の応答ハンドルを Servlet に渡していない。専用クライアントへの送信が必要かを確認してから接続処理の変更を判断する。

**✅ ServletContext の参照とリクエスト API を実装・比較済み** [コンテキストの比較](../tests/fixtures/ServletContextLookupProbe.java) は `bash tests/compare-servlet.sh --context-lookup` で実行する。ルート配備での絶対パスと相対パス、同じコンテキストを通じた属性共有、仮想サーバー名の一貫性、HTTP/1.1 の `newPushBuilder()` がラッパー経由でも null になること、`HttpServlet.isSensitiveHeader` の接頭辞判定を確認した。仮想サーバー名は `JavaWC/localhost` とする。[残課題「サーバープッシュ」](#todo-push)。

**✅ JSP 設定の参照を実装・比較済み** [設定の比較](../tests/fixtures/ServletJspDescriptorProbe.java) は `bash tests/compare-servlet.sh --jsp-descriptor` で実行する。`web.xml` と内包 JAR の `web-fragment.xml` を統合し、`JspConfigDescriptor`、`TaglibDescriptor`、`JspPropertyGroupDescriptor` の各取得メソッドで設定を返す。設定なしの null、重複パターン、未指定の属性、返却した一覧の変更が次の取得に影響しないことを Tomcat 11.0.27 と通常の Wasm・WASI HTTP コンポーネントで比較した。WAR の変換時に事前コンパイルできる範囲と試作結果は第48節に記す。

**✅ Servlet 例外の新旧 API を比較済み** [比較テスト](../tests/compare-servlet-exceptions.sh) で ServletException の getRootCause がコンストラクターの原因を保持することを確認。後からの initCause と getCause の上書き、UnavailableException の旧コンストラクターと getServlet、再試行までの秒数を Jakarta Servlet 5.0・javax.servlet 2.5 と全 5 バージョンで比較した。Java 17・21・25 では Jakarta Servlet 6.1 の共通 API も比較し、全 13 組が一致した。

**✅ 実装・比較済み** [`GenericFilter` と `HttpFilter`](../src/wasm/bytecode/servlet/emit.rs) の継承、設定の保存後に呼ぶ `init()`、`getFilterConfig()` のオーバーライド、HTTP 用 `doFilter` への振り分け、既定のチェーン継続を実装した。`HttpServlet.service` は HTTP 用でないラッパーを受け取ると `ServletException` を送出し、null は HTTP 用のオーバーロードに渡す。[3段のフィルターを使う WAR](../tests/fixtures/ServletFilterBaseProbe.java) を OpenJDK 25 と Tomcat 11.0.27 で実行し、通常 Wasm と WASI HTTP コンポーネントの各4件が一致した。既存のエラー処理も各66件が一致した。`bash tests/compare-servlet.sh --filter-bases` でフィルターの比較を再実行できる。

`ServletContext` から Servlet とフィルターの登録を照会できる。配備記述子とアノテーションの登録名、クラス名、初期化パラメーター、マッピング、記述子の `run-as` を参照できる。取得したコレクションは配備中の登録情報から独立する。[登録照会の実装](../src/wasm/bytecode/servlet/registration.rs) · [Tomcat との比較](../tests/fixtures/ServletRegistrationProbe.java)

起動中は `Registration.setInitParameter()` と `setInitParameters()` でパラメーターを設定できる。バッチに既存の名前が含まれる場合は競合した名前を返してバッチ全体を適用しない。設定は `ServletConfig` と `FilterConfig` の初期化に反映される。起動後は Servlet とフィルターの両方で `IllegalStateException` を返す。[Servlet 6.1 の仕様](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/registration) · [比較用フィクスチャ](../tests/fixtures/ServletRegistrationInitProbe.java)

`ServletRegistration.addMapping()` は起動時に登録済み Servlet のルートを追加する。別の Servlet が使っているパターンが一つでも含まれる場合はバッチ全体を適用しない。直接のリクエスト、フォワード、`getMappings()` は更新後のルート表を使う。[Servlet 6.1 の仕様](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletRegistration.html) · [比較用フィクスチャ](../tests/fixtures/ServletDynamicMappingProbe.java)

`HttpServletRequest.getCookies` と `HttpServletResponse.addCookie` は、同名のリクエスト Cookie、`Set-Cookie` の有効期限、`SameSite`・`Partitioned` などの属性を扱う。`Cookie` は複製、等価比較、ハッシュ計算に対応する。`getAttributes()` は読み取り専用のライブビューを返し、キーの大文字と小文字を区別しない。未設定の `getSecure()`・`isHttpOnly()` が false を返すことを [単体 JAR](../tests/compare-servlet-cookie-standalone.sh) でも Java 17・25 設定で比較した。[Cookie の変換](../src/runtime_cli/binary_servlet/cookies.rs) · [Tomcat との比較](../tests/fixtures/ServletCookieProbe.java)

`HttpServletRequest` はヘッダー名と同名の値を列挙する。`getIntHeader()` は Java の整数解析を使い、`getDateHeader()` は HTTP の3種類の日付形式と Unix エポック以前の日付を扱う。Wasmtime サーバーではヘッダー名を小文字に正規化する。[ヘッダーの処理](../src/runtime_cli/binary_servlet/request_headers.rs) · [Tomcat との比較](../tests/fixtures/ServletRequestHeaderProbe.java)

**✅ Servlet の日付ヘッダーを比較済み** [比較用 WAR](../tests/fixtures/ServletDateHeaderProbe.java) で `getDateHeader` の数値オフセット、タイムゾーン名、日付補正、末尾文字、歴史的な日付、例外を比較した。Tomcat 11 と 9 の各 22 件が Core Wasm・WASI HTTP の両方で一致。共通の日付パーサーも OpenJDK 25 と 31 件を照合。

**✅ OpenJDK 25 と比較済み** `Locale.LanguageRange` の生成、重み、文字列表現、等価性、
ハッシュ、`parse(String)` を追加した。`tests/compare-runtime.sh --locale-ranges`
で重み順、重複、別名、不正な入力、返却リストの変更を比較した。Java 8 は
257 件、21 は 773 件の別名表を使用する。11.0.29 と 17.0.17 のレジストリから
生成した表は 25.0.2 の 783 件と順序を含めて一致したため共有する。Java 8 で
複数の別名に前回の接尾辞が残る場合も比較対象に含めた。

**✅ OpenJDK 25 と比較済み** `Locale.LanguageRange.mapEquivalents` と `parse(String, Map)`
を追加した。`tests/compare-runtime.sh --locale-ranges` の `LocaleEquivalentProbe` で
最長一致、キーの大文字小文字、置換順、重みと接尾辞の維持、未置換の参照同一性、
独自 Map の参照順、空・null・不正な置換を比較した。

**✅ OpenJDK 25 と比較済み** `Locale.filter`、`filterTags`、`lookup`、`lookupTag` と
`FilteringMode` の 5 モードを追加した。`tests/compare-runtime.sh --locale-ranges`
の `LocaleMatchingProbe` で重みゼロ、ワイルドカード、拡張タグ、重複、候補の順序、
空のリストと変更可能な戻り値を比較した。

**✅ OpenJDK 8・25 と比較済み** `Locale` の ISO 言語・国コード一覧と 3 文字変換、
Java 9 以降の `Locale.IsoCountryCode` による集合取得を追加した。
`tests/compare-runtime.sh --locale-iso` で Java 8 固有の AN、未定義コードの例外、
配列の独立性と集合の変更禁止を比較した。

**✅ OpenJDK 25 と比較済み** Java 8 以降の `Locale.Builder` の公開コンストラクターと 13 メソッドを追加。Rust で保持する状態から `build()` ごとに独立した Locale を生成する。[比較用 JAR](../tests/fixtures/LocaleBuilderProbe.java) は `tests/compare-runtime.sh --locale-builder` で、構築後の変更、私用領域、Unicode 拡張、旧形式のロケール、入力エラー後の状態を照合した。

**✅ OpenJDK 21・25 と比較済み** Java 21・25 の `Locale.caseFoldLanguageTag` と Java 8 以降の `IllformedLocaleException` を追加。旧形式のタグ、バリアント、拡張の順序を維持し、Java 21 と 25 で例外のメッセージとエラー位置を切り替える。`tests/compare-runtime.sh --locale-case-fold` に [タグの変換](../tests/fixtures/LocaleCaseFoldProbe.java) と [例外・公開バージョン](../tests/fixtures/LocaleErrorProbe.java) の比較を追加した。

**✅ OpenJDK 25 と比較済み** `Locale.getExtensionKeys()`、`getUnicodeLocaleAttributes()`、`getUnicodeLocaleKeys()` は変更不可の集合を返す。拡張キーは `Character.valueOf` でボックス化し、私用領域内のサブタグを除外する。単体 JAR と Servlet の比較に列挙、キーの順序、重複属性、変更操作の確認を追加した。

**✅ OpenJDK 25 と比較済み** `Locale.getExtension(char)` と `getUnicodeLocaleType(String)` を追加した。[拡張値の比較](../tests/fixtures/LocaleExtensionProbe.java) は `tests/compare-runtime.sh --locale-extensions` で複数サブタグの型、値なしのキー、私用領域、無効なキー、旧来の日本語カレンダーを確認する。

**✅ Tomcat 11.0.27 と比較済み** Tomcat の `org.apache.tomcat.util.http.parser.StandardAcceptLanguageParser` を起動時に指定できる。既定の解析方法を維持し、true の場合は `Locale.forLanguageTag` と同じ処理でスクリプト、Unicode 拡張、私用サブタグを保持する。`tests/compare-servlet.sh --standard-locales` で同じ WAR を OpenJDK 25 上の Tomcat、コア Wasm、WASI HTTP コンポーネントで比較し、各 20 件の応答が一致した。

**✅ Servlet のリクエストロケールを実装・比較済み** [Rust のヘッダー解析](../src/runtime_cli/binary_servlet/request_locales.rs) は既定で複数の `Accept-Language` にまたがって重みが正の候補を 11 件まで読み、重みが等しい場合は出現順を保つ。[WasmGC 側の取得処理](../src/wasm/bytecode/servlet/request_headers.rs) は Tomcat 11.0.27 の既定上限 10 件を超えると上位 10 件を保存し、最初の `getLocale()` または `getLocales()` で `IllegalArgumentException` を投げる。例外捕捉後の再取得、重複、空白区切り、不正な重み、ラッパー、既定ロケールを含む [同じ WAR](../tests/fixtures/ServletRequestLocaleProbe.java) を `bash tests/compare-servlet.sh --locales` で比較した。OpenJDK 25 の Tomcat と通常の Wasm、WASI HTTP コンポーネントで各 17 件の応答が一致した。

**✅ Servlet のロケール上限を設定可能に変更**　`serve --max-locales COUNT` で Tomcat の `maxLocaleCount` に相当する上限を指定できる。既定値は 10、0 は有効な候補があれば例外、-1 は件数制限なし。`bash tests/compare-servlet.sh --locale-limits` で 2・0・-1 の各 6 件を OpenJDK 25 上の Tomcat 11.0.27 と比較した。コア Wasm と WASI HTTP コンポーネントで各 18 件の応答が一致した。旧形式の Wasm は従来の 10 件を維持し、上限を変更する場合は WAR の再コンパイルを案内する。

Servlet 2.2 と 2.3 の DTD 形式の配備記述子を読み込み、実効バージョンに反映する。リクエストから HTTP バージョン、ホスト、ポート、接続元・接続先のソケットアドレス、ディスパッチ先に応じた URL を取得できる。組み込みサーバーは平文 HTTP を扱う。[Tomcat との比較](../tests/fixtures/ServletOriginProbe.java)

リクエストの `getContentLengthLong()` は宣言された長さを返し、本文を消費しない。長さが不明な場合は `-1` を返す。`getContentLength()` は Tomcat と同様に `Integer.MAX_VALUE` 以上でも `-1` を返す。未認証リクエストの認証種別・ユーザー・プリンシパルは `null`、ロール照会は `false` を返す。[Tomcat との比較](../tests/fixtures/ServletRequestMetadataProbe.java)

`ServletContext.createServlet()`・`createFilter()`・`createListener()` は公開の引数なしコンストラクターを呼ぶ。コンポーネントの登録と初期化はそれぞれのライフサイクル操作で行う。リスナーは対応する Servlet インターフェイスを検査する。[Tomcat との比較](../tests/fixtures/ServletComponentFactoryProbe.java)

`HttpServlet.service` は `GET` と `HEAD` で `getLastModified()` の上書きを呼ぶ。条件付き GET は秒単位で `If-Modified-Since` と比較し、変更がなければ 304 を返す。HEAD は `doHead()` を通常どおり呼ぶ。既存の `Last-Modified` を保ち、`setDateHeader()` と `addDateHeader()` は日時を GMT で書き込む。[条件判定の実装](../src/wasm/bytecode/servlet/conditional.rs) · [Tomcat との比較](../tests/fixtures/ServletConditionalRequestProbe.java)

**✅ セッション Cookie の応答順と ID 更新を修正・比較済み** [比較テスト](../tests/fixtures/ServletSessionCookieOrderProbe.java) でアプリが追加した Cookie との前後関係、同名の値の置き換え、コミット後の ID 変更を確認した。同名のセッション Cookie が複数ある要求では最初の有効な ID を選び、すべて無効なら最後の ID を返す。Tomcat 9・11 の各 8 ケースをコア Wasm・WASI HTTP Component の両方で比較し、全 32 件が一致した。

**✅ Servlet の固定長応答で明示した Content-Length を保持** [比較テスト](../tests/fixtures/ServletFixedLengthProbe.java) で `Connection: close` を指定した Tomcat 9・11 とコア Wasm・WASI HTTP の全 40 件が一致した。持続接続で本文が宣言より短い場合、JavaWC は直ちに切断する。Tomcat 11 は 1.5 秒の観測後も接続を維持しており、切断時期に差が残る。

**✅ Servlet 応答の分割サロゲートペアを修正・比較済み** [比較テスト](../tests/fixtures/ServletWriterSurrogateProbe.java) で複数回の書き込みや flush をまたぐ文字、未完の文字、reset、文字コード別の置換を確認した。Tomcat 9・11 とコア Wasm・WASI HTTP の組み合わせで全 44 件のバイト列が一致した。

**✅ Servlet 応答リセットを修正・比較済み** [比較テスト](../tests/fixtures/ServletResponseResetProbe.java) でセッションを維持したまま `reset()` が送信前のセッション Cookie を取り消すことを確認した。Tomcat 9・11 とコア Wasm・WASI HTTP の組み合わせで全 24 件が一致した。

**✅ Servlet 応答ヘッダーのバイト列を比較済み** [比較テスト](../tests/fixtures/ServletHeaderOctetsProbe.java) で通常の HTTP/1.1 応答ヘッダーを Tomcat 11（Jakarta）と 9（javax）に照合し、Core Wasm と WASI HTTP で確認。Latin-1 の各文字は 1 バイトで送信する。表現できない値は応答確定まで Java の取得メソッドで参照でき、確定時に該当する値だけを除く。

`HttpServletResponse` は `getHeader()`、`getHeaders()`、`getHeaderNames()` を公開する。名前の列挙には設定時の表記を使い、通常の値は重複を取り除いて追加順のスナップショットとして返す。`setIntHeader()` と `addIntHeader()` は符号付き整数を書き込む。[応答ヘッダーの実装](../src/runtime_cli/binary_servlet/response_headers.rs) · [Tomcat との比較](../tests/fixtures/ServletResponseHeaderProbe.java)

**✅ Servlet の非同期 I/O の再ディスパッチを比較済み** `bash tests/compare-servlet.sh --async-io-handoff` で Tomcat 11.0.27 と OpenJDK 25 の同一 WAR を core Wasm と WASI HTTP Component で各 5 ケース比較した。受理済みの出力と ByteBuffer の位置更新を終えてから旧リスナーを解除する。転送先でのブロッキング読み取り、次の非同期処理でのリスナー再登録、64 KiB の出力、明示完了、onAllDataRead の重複防止を確認した。

**✅ 非同期ディスパッチ後の参照を比較済み** `bash tests/compare-servlet.sh --async-access` で Tomcat 11.0.27、core Wasm、WASI HTTP Component を比較した。dispatch が受理された後は AsyncContext.getRequest と getResponse が IllegalStateException を送出する。無効な dispatch、再度の startAsync、リスナーに渡した参照も確認した。`--legacy-async-access` では javax.servlet で作った同じ WAR を、既定の名前空間変換を有効にして Tomcat 9.0.118 と照合した。明示的な complete 直後の参照取得は Tomcat に合わせて許可し、Servlet 6.1 API 文書との差が残る。

非同期対応の Servlet・フィルターは `startAsync`、`AsyncContext.start`、再ディスパッチ、完了、タイムアウトを使える。再ディスパッチでは `ASYNC` フィルターを選び、新しい非同期サイクルを開始できる。本文とタイムアウトを待つ間は Wasmtime のストアを解放する。`ServletInputStream` の `ReadListener` は読み取り可能時、入力終了時、読み取りエラー時に呼ばれる。[Servlet の非同期処理](../src/runtime_cli/binary_servlet/asynchronous.rs) · [Jakarta Servlet の非同期処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#asynchronous-processing)

`HttpServletRequest.getAttributeNames()` は、有効な forward・include・async の属性名とアプリケーション属性名を返す。入れ子の名前付き include の間は外側の include 属性が隠れ、復帰時に再び見える。属性名と値を同じ WAR で Tomcat と比較する。[Servlet のディスパッチ属性](../src/runtime_cli/binary_servlet/dispatch.rs) · [比較用フィクスチャ](../tests/fixtures/ServletDispatchAttributeProbe.java)

`RequestDispatcher.forward` の転送先が非同期サイクルを開始すると、そのサイクルのタスクや再ディスパッチもレスポンスへ書き込める。同期転送では、転送が成功した時点でレスポンスが確定する。[転送終了時の処理](../src/runtime_cli/binary_servlet/dispatch.rs) · [Tomcat との比較](../tests/fixtures/ServletForwardAsyncProbe.java)

`ServletOutputStream` の `WriteListener` は、出力可能になった初回と、`isReady()` が `false` を返した後に空きができたときに呼び出す。送信処理は Wasmtime のストアを解放した状態でキューの空きを待つ。保留中の `ByteBuffer` は、キューへの引き渡しが済んだ時点で位置を更新する。`close()` と `AsyncContext.complete()` が連続して呼ばれた場合も、受理済みの本文を送ってからレスポンスを終了する。送信待ち中のクライアント切断は `WriteListener.onError` に通知する。[出力バッファーと送信待ち](../src/runtime_cli/binary_servlet/response_output.rs) · [ServletOutputStream](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletOutputStream.html)

組み込みホストでは、バイナリ WAR の `HttpServletRequest.upgrade()` が HTTP/1.1 の接続をアプリケーションのハンドラーに引き渡す。Servlet とフィルターの終了後に `init(WebConnection)` を呼び、ヘッダーと一緒に読み込んだバイトを後続の読み取りに渡す。`WebConnection` はブロッキング I/O と `ReadListener`・`WriteListener` を使える。コールバックの準備待ちは Wasmtime のストアの外で行う。ブロッキング I/O は戻るまで共有ストアを占有する。接続終了時に `destroy()` を呼ぶ。[HTTP アップグレードの実装](../src/runtime_cli/binary_servlet/upgrade.rs) · [Jakarta Servlet のアップグレード処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#upgrade-processing)

`AsyncListener` は登録順に呼び出す。`AsyncEvent` はリクエスト・レスポンスへの参照と、エラー時には元の例外を保持する。再ディスパッチ先でサイクルを開始すると同じ `AsyncContext` を更新し、`onStartAsync` で再登録されたリスナーに次の通知を送る。タイムアウトおよび非同期ディスパッチ中のエラーでは、リスナーによる完了・再ディスパッチをエラーページより優先する。`createListener` は公開された引数なしコンストラクターを呼び出す。Jakarta EE のリソース注入は実装途上。[Java 側のイベントと通知](../src/wasm/bytecode/servlet/asynchronous.rs) · [同じ WAR で比較する試験](../tests/fixtures/ServletAsyncListenerProbe.java) · [Servlet の AsyncEvent](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/AsyncEvent.html)

組み込み Wasmtime ホストは登録された Servlet とフィルターごとにインスタンスを保持する。リクエストのパス・ヘッダー・クエリ、本文のブロッキング読み取り、テキスト応答と終了処理を扱う。直接のリクエストでは URL と Servlet 名に従って WasmGC 上の `FilterChain` を実行する。チェーンはフィルターから受け取ったリクエストとレスポンスを次の呼び出しに渡す。コンテナ初期化子、その他のディスパッチ、セッションの活性化通知、独立した WASI HTTP コンポーネントは実装途上。[バイナリ Servlet の配備処理](../src/wasm/bytecode/servlet/deployment.rs) · [組み込みホスト](../src/runtime_cli/binary_servlet.rs)

**✅ 比較済み** [Servlet のパラメーターマップ](../tests/fixtures/ServletParameterProbe.java) はディスパッチ単位で保持する。転送元のキー順を維持し、同名の値は転送先のクエリを先頭に置く。通常リクエストと転送先での配列の共有範囲、入れ子の include からの復帰、文字コードの指定、forward 後の `startAsync()` と `startAsync(request, response)` の違いを確認した。`bash tests/compare-servlet.sh --parameters` で、同一 WAR の12件の POST について OpenJDK 25・Tomcat 11.0.27 と通常の Wasm、WASI HTTP コンポーネントの応答が一致した。

**✅ 比較済み** [転送先でのパラメーター配列の共有](../src/runtime_cli/binary_servlet/parameters.rs) では、各ディスパッチのクエリを一度だけ解析する。追加値のないキーは親と配列を共有し、追加値がある場合は親の配列の現時点の内容を新しい値の後ろにコピーする。入れ子の include、値の変更と null、forward 後の非同期処理に加え、UTF-8・ISO-8859-1・Shift_JIS の転送先で文字を直接指定した場合とパーセント表記の両方を上記12件で確認した。文字コード未指定で直接記述した é の解析に失敗する場合は、Servlet が IllegalStateException を捕捉した結果を比較した。

クエリと URL エンコードされた POST フォームを `getParameter`、`getParameterValues`、`getParameterNames`、`getParameterMap` で取得できる。重複値はクエリ、フォームの順に保持する。本文はパラメーターを初めて要求されたときに読み、先に `getInputStream()` を選んだ場合はアプリケーションが読める状態に保つ。リクエストや `web.xml` の文字コード設定を反映し、フォームのサイズを 2 MiB、パラメーター数を 1,000 件まで扱う。Java 8・11・17・21・25 の成果物を Tomcat 11 のフォーム処理と比較した。[Rust のフォーム処理](../src/runtime_cli/binary_servlet/parameters.rs) · [Jakarta Servlet のパラメーター仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#when-parameters-are-available)

**✅ [マルチパートの文字列パラメータ](../tests/fixtures/ServletUploadDirectoryProbe.java) を Tomcat 11 と比較済み。** メモリと一時ファイルの両方で不正な UTF-8 列 `ED A0 80` を置換文字1個として扱う。通常の Wasm とコンポーネントで各14リクエストを照合した。

**✅ マルチパートの保存先とストリームの寿命を比較済み** [比較アプリ](../tests/fixtures/ServletUploadDirectoryProbe.java) を `bash tests/compare-servlet.sh --uploads`（Tomcat 11）と `--legacy-uploads`（Tomcat 9）で実行した。保存先省略時は `ServletContext.TEMPDIR`、相対指定はその配下、絶対指定は WASI のマウントを使用する。ディスク上のパートは書き出し成功後または削除後も開いているストリームから読める。メモリ上のパートは再取得もできる。保存失敗後の再試行、二重 close、次のリクエストでの読み戻しも含め、通常の Wasm と WASI HTTP コンポーネントで各 14 リクエストの応答が一致した。

`@MultipartConfig` と配備記述子の設定に従い、`getParts()` と `getPart()` はアップロードされたパートとヘッダーを返す。ファイル名のない欄は同じパラメーター API から取得できる。`Part.getInputStream()` は独立して読み進められ、`Part.write()` は設定された場所を基準に WASI で事前オープンされたディレクトリに出力する。`getParts()` を先に呼んでも、クエリをフォームより先に返す Servlet 仕様の順序を適用する。[Rust のマルチパート処理](../src/runtime_cli/binary_servlet/multipart.rs) · [Jakarta Servlet のファイルアップロード仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#file-upload)

バイナリ WAR の `RequestDispatcher` は、絶対パス、リクエストからの相対パス、Servlet 名による同期 `forward` と `include` を実行する。渡されたリクエストとレスポンスを対象のフィルターチェーンに渡し、転送先のクエリを優先する。`DispatcherType`、`HttpServletMapping`、元の転送元やインクルード先を示す属性を取得できる。転送は未確定の本文を消去して、成功時に応答を確定する。インクルードは外側のステータスとヘッダーを保って本文を追記する。呼び出しが終了した時点で親リクエストのルート情報を復元する。非同期ディスパッチと転送・インクルード属性の列挙は実装途上。[ホスト側のディスパッチ](../src/runtime_cli/binary_servlet/dispatch.rs) · [Jakarta Servlet の仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#dispatching-requests)

バイナリ WAR の `sendError()`、未マッピング URL の 404、フィルターチェーンから伝播した Java 例外は、`web.xml` のエラーページに接続する。例外は継承階層で最も近い型を選び、必要に応じて `ServletException` の原因を照合する。HTTP ステータス別と既定のページも扱う。応答の確定前はエラー Servlet を GET として起動し、元のメソッド・URI・クエリや例外をリクエスト属性で取得できる。`ERROR` にマップされたフィルターが実行される。[エラー処理の実装](../src/runtime_cli/binary_servlet/error.rs) · [Jakarta Servlet のエラー処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#error-handling)

**✅ 比較済み** 同期 Servlet の応答確定後の例外は、元のメソッドと出力先を維持してエラーページを `INCLUDE` する。確定前に例外用のページ自身が失敗しても、設定したステータスと書き込み済みの本文を維持する。HTTP/1 で接続を閉じるステータスを Tomcat に合わせ、`HEAD` の明示的な長さとフラッシュ時のヘッダーを保持する。[比較スクリプト](../tests/compare-servlet.sh) は [同じ WAR](../tests/fixtures/ServletCommittedErrorProbe.java) を OpenJDK 25 上の Tomcat 11.0.27、javawc-cli のコア Wasm、WASI HTTP 0.2 コンポーネントで実行した。HTTP/1.1 の 33 経路を POST と HEAD で照合し、両形式とも 66 件でステータス、対象ヘッダー、本文、応答の完了状態、接続再利用の結果が一致した。Tomcat は比較用の別プロセスでのみ使用する。

**✅ WAR 内の URLClassLoader を比較済み** `bash tests/compare-servlet.sh --library-loader` で ServletContext.getResource が返す WEB-INF/classes/ と WEB-INF/lib 直下の 2 個の JAR をそれぞれ独立したローダーで検索した。空白を含む JAR 名、クラス定義、リソースの分離、CodeSource、封印属性を確認した。各クラスの静的メソッドをリフレクションで 2 回呼び、初期化後のカウンターが 41、42 と進むこと、次のリクエストで同じクラスを新しいローダーから読み込むと再び 41、42 となることを確認した。元の WAR と展開ディレクトリを移動した後も、通常の Wasm と WASI HTTP 0.2 コンポーネントの応答が Tomcat 11 と一致した。

**✅ 実装・比較済み** 依存 JAR の `META-INF/resources/` 配下のクラスも `ServletContext.getResourcePaths` に列挙する。URL、ストリーム、クラスローダーから取得した内容の一致を OpenJDK 25・Tomcat 11.0.27 と通常の Wasm、WASI HTTP 0.2 コンポーネントで各 11 リクエストの比較に含めた。`war_class_resources_are_generated_from_declarations` で仮想クラスのバイト列と静的配信対象外の設定を確認した。

**✅ 実装・比較済み** [Servlet のクラスリソース](../tests/fixtures/ServletLibraryProbe.java) で、`WEB-INF/classes` 内のクラスを `ServletContext` と `ClassLoader` から取得すると、実装を識別するダイジェストを含め同じ仮想クラスを返す。クラスローダーの同一性、URL とストリームの内容、依存 JAR 内の相対 URL も比較した。javawc の起動前に元の WAR と展開ディレクトリを退避した。`bash tests/compare-servlet.sh --libraries` で OpenJDK 25・Tomcat 11.0.27 と通常の Wasm、WASI HTTP コンポーネントの各 11 リクエストを照合した。うち `WEB-INF` のクラスと JAR への直接リクエスト 2 件は HTTP ステータス 404 を検証した。

**✅ 比較済み** 通常の WAR のクラスパスと Web フラグメント探索では `WEB-INF/lib/` 直下の小文字の `.jar` だけを選ぶ。サブディレクトリの JAR、大文字の `.JAR`、`.zip`、`WEB-INF/lib-provided/` の JAR も `ServletContext` でファイルとして取得できる。`bash tests/compare-servlet.sh --libraries` で[同じ WAR](../tests/fixtures/ServletLibraryProbe.java) を OpenJDK 25 と Tomcat 11.0.27、javawc の core Wasm と WASI HTTP 0.2 コンポーネントで実行し、クラスロード、クラスパス上のリソース取得、ディレクトリ列挙、静的ファイル配信を照合した。

**✅ Tomcat 11.0.27 と比較済み。** デフォルト Servlet の PrintWriter 出力と Content-Length の判定を最大 8 KiB の範囲読み取りに変更した。UTF-8 の途中で分割しないようにし、先頭の BOM だけを除く。旧 Wasm の一括取得用インポートも維持する。`tools/low-load bash tests/compare-servlet.sh --default-missing` で、ラッパー経由の 8 KiB 境界にまたがる絵文字と日本語を含む 8 リクエストのステータス、X-Static ヘッダー、本文を通常の Wasm とコンポーネントの両方で比較した。

**✅ Servlet の MIME 判定を実装・比較済み。** [比較用 WAR](../tests/fixtures/ServletMimeProbe.java) で Tomcat 11.0.27 の 1,021 拡張子を照会し、CSV は `web.xml` による上書きも確認した。通常 Wasm と WASI HTTP コンポーネントの両方で `--mime-types` の各 15 リクエストが一致した。静的ファイルの GET・HEAD、内包 JAR、未知の拡張子を含む。既定表は生成済みの Rust データを使い、Tomcat はリンクしない。

**✅ 実装・比較済み** `ServletContext.getResourcePaths` はパス順の索引で孫以下をまとめて飛ばす。索引とエントリで名前を共有し、Java 文字列の作成には一覧ごとに UTF-16 バッファを再利用する。`--libraries` に WAR と依存 JAR にまたがる階層、tree.txt・tree/・tree0 の並び、日本語のファイル名を追加した。通常 Wasm と WASI HTTP コンポーネントの両方で各 11 リクエストが Tomcat 11.0.27 と一致した。

**✅ 比較済み** WAR 直下と依存 JAR の `META-INF/resources` で同じパスにファイルとディレクトリがある場合、`ServletContext.getResourcePaths` は両方の名前を列挙する。WAR 側のファイルを優先しつつ、依存 JAR の同名ディレクトリ配下のファイルも取得できる。Servlet API は空白、`+`、`%`、`;`、`#`、`?` をファイル名として扱い、HTTP のリクエストパスは URL デコードする。`bash tests/compare-servlet.sh --libraries` で OpenJDK 25・Tomcat 11.0.27 の応答と core Wasm・WASI HTTP 0.2 コンポーネントの各 9 リクエストが一致した。

**✅ 比較済み** `ServletContext.getResource` は依存 JAR から選択したファイルとディレクトリの配信元を保持する。`JarURLConnection` で配信元の仮想 JAR と `META-INF/resources/` 内のエントリを取得できる。配信元のアーカイブ名は Wasm の Web リソース表にライブラリごとにまとめて保存する。[比較アプリ](../tests/fixtures/ServletLibraryProbe.java) で 2 本の JAR、空白と `%` を含む名前、WAR と重複するパスを使い、クラスローダーの URL との一致、JAR 名、エントリ名と読み出し結果を確認した。`bash tests/compare-servlet.sh --libraries` で OpenJDK 25・Tomcat 11.0.27 と両形式の Wasm を比較した。

**✅ コンテキストリスナーの起動・終了例外を比較済み** [比較用 WAR](../tests/fixtures/ServletContextListenerFailureProbe.java) で Tomcat 9・11 とコア Wasm・WASI HTTP を比較した。コンストラクターと初期化の失敗時は同じ段階の残りの通知とログ出力を続け、起動を拒否する。終了通知の例外は記録し、後続の通知と終了処理を続ける。

**✅ コンテキストとセッションの属性リスナーの例外を比較済み** `bash tests/compare-servlet.sh --scope-attribute-failure` と `--legacy-scope-attribute-failure` で Tomcat 11・9、コア Wasm・WASI HTTP を比較した。属性の追加・置換・削除、セッション無効化の通知中に例外が続いても変更を保持し、後続リスナーに通知する。リクエストの例外属性には書き込まない。

**✅ ServletRequestAttributeListener の例外処理を比較済み** [比較用 WAR](../tests/fixtures/ServletRequestAttributeFailureProbe.java) で初回ディスパッチ時の属性追加・置換・削除を比較した。リスナーの例外を `RequestDispatcher.ERROR_EXCEPTION` に保存して後続の通知を継続する。Tomcat 11 の 12 件と Tomcat 9 の 10 件をコア Wasm・WASI HTTP の両方で確認し、既定の 500 ページは HTML 書式を正規化した。Tomcat 9.0.118 で非同期のエラーを処理せず待機すると接続が切れるケースは比較対象に含めていない。

**✅ ServletRequestListener の例外処理を比較済み** [比較用 WAR](../tests/fixtures/ServletRequestListenerFailureProbe.java) で Tomcat 9・11 とコア Wasm・WASI HTTP Component の通知順、例外の同一性、応答を比較した。初期化失敗と未送信の同期終了時には既定の 500 を返し、送信済みまたは非同期完了時の応答は保持する。既定のエラーページは HTML 書式を正規化して比較した。

**✅ ServletContext のディスパッチャー検索時期を比較済み** 起動中と終了中はパス検索で null を返す。起動時に取得した名前付きディスパッチャーで後から include できる。Tomcat 9・10.0・11 とコア Wasm・WASI HTTP Component で比較した。空パスを拒否するには WAR の再コンパイルが必要。

**✅ 動的登録した ServletContextListener の制限を実装・比較済み** [リスナー比較](../tests/fixtures/ServletListenerContextProbe.java) で宣言登録と動的登録のコンテキストを区別し、属性の共有、登録操作の拒否、終了時の同一性と順序を比較する。実効 Servlet バージョンが 6 未満ではバージョン、クラスローダー、セッションタイムアウトの取得も制限する。`--servlet5-on6-listener-context` で同じ 5.0 記述子を使うと、Tomcat 11 では `getEffectiveMajorVersion()`・`getClassLoader()`・`getSessionTimeout()` が成功し、javawc の両出力では拒否された。Jakarta Servlet API 5.0.0 の `ServletContext.java` では3メソッドとも、この条件で `UnsupportedOperationException` を規定する。Tomcat 11.0.27 との再比較で、5.0 記述子ではこの3項目の差を明示した上で残りの検査と終了イベントが一致した。`--dynamic-listener-context` の 6.1 記述子では調整なしで一致した。いずれも core Wasm と WASI HTTP Component で確認した。[残課題「Servlet のライフサイクル」](#todo-lifecycle)。

**✅ Servlet イベントの基底クラスを統一・比較済み** [リスナー比較](../tests/fixtures/ServletEventSourceProbe.java) で JavaBeans、SSL と同じ `java.util.EventObject` を継承し、サブクラスから参照する `source`、通知元の同一性、属性、文字列表現、null の例外を Tomcat 9・11 と照合した。通常の Wasm と WASI HTTP コンポーネントで確認した。

**✅ リクエストの既定マッピングを修正・比較済み** [比較テスト](../tests/fixtures/ServletDefaultMappingProbe.java) で独自リクエストの既定メソッド、マッピングの独立性、通常のリクエストとラッパーへの経路を Tomcat 9・11 と照合した。コア Wasm と WASI HTTP コンポーネントの両方で確認した。

**✅ 既定 Servlet への非同期・エラー再ディスパッチを比較済み** `bash tests/compare-servlet.sh --default-redispatch` で Tomcat と core Wasm・WASI HTTP Component を各 8 件照合した。静的ファイルの有無、ASYNC・ERROR フィルター、ラッパー、転送時の元リクエスト情報、指定したエラーページも存在しない場合のステータスと本文を確認した。この動作を使うには WAR を再コンパイルする。

**✅ 存在しない静的ファイルのフィルター処理を比較済み** `bash tests/compare-servlet.sh --default-missing` で Tomcat 11.0.27 と core Wasm・WASI HTTP Component を各 7 件照合した。フィルターによる応答、404 エラーページ、転送先での応答ラッパー、インクルード時の `FileNotFoundException`、既存ディレクトリと通常ファイルを確認した。修正を有効にするには WAR を再コンパイルする。旧成果物の挙動は維持する。

WAR のルートと `WEB-INF/lib` 内の JAR の `META-INF/resources` から静的ファイルを Wasm 成果物に埋め込む。通常リクエスト、`forward`、`include`、エラーページには同じデータを使い、対象のフィルターを実行する。ウェルカムファイルと MIME 設定を適用する。公開 URL からの `WEB-INF` と `META-INF` へのアクセスは 404 を返す。Servlet を含まない WAR も配信できる。[静的ファイル配信](../src/runtime_cli/binary_servlet/static_files.rs) · [Jakarta Servlet の配備ディレクトリ仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#directory-structure)

静的ファイルのバイト列から強い ETag を作り、ZIP エントリーに更新時刻があれば UTC として `Last-Modified` を返す。条件付きリクエストを先に評価し、GET では単一・複数のバイト範囲を処理する。満たせない範囲には 416 と `Content-Range` を返す。日付だけの `If-Range` では全体を配信する。レスポンスラッパーのステータス・ヘッダー・出力メソッドを経由し、直接配信では既存の応答バッファーと転送待機を使って分割送信する。`include` とエラーページはファイル全体を使う。条件判定にはホストが受信したヘッダーを使う。[静的配信の条件と範囲](../src/runtime_cli/binary_servlet/static_files/semantics.rs) · [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html#section-13)

リクエスト属性は WasmGC 上に Java オブジェクトへの参照を保持する。フィルター、ラッパー、Servlet が同じオブジェクトを参照する。属性名の列挙はスナップショットを使い、列挙中の属性削除を扱える。Servlet とフィルターの初期化パラメーター名も列挙できる。[リクエスト属性](../src/wasm/bytecode/servlet/attributes.rs) · [列挙の実装](../src/wasm/bytecode/collections.rs)

配備記述子で登録された `ServletRequestListener` と `ServletRequestAttributeListener` は、元のリクエストと配備物で共有する `ServletContext` を受け取る。開始と属性の通知は宣言順、終了は逆順に実行する。Servlet またはフィルターが例外を投げた場合は例外をリクエスト属性に保存してから終了通知を行う。[リクエストリスナー](../src/wasm/bytecode/servlet/listeners.rs)

配備記述子で登録されたコンテキストリスナーはフィルターと Servlet の初期化前・破棄後に呼び出される。開始は宣言順、終了は逆順で実行する。コンテキスト属性は配備物内の複数のリクエストで同じ Java オブジェクトへの参照を保持し、属性の追加・置換・削除を宣言順に通知する。起動・終了通知が Java 例外を投げた場合は、残りの通知と後片付けを終えてから最初の例外を報告する。

バイナリ WAR の `HttpSession` は配備記述子の Cookie 設定と無操作タイムアウトを使う。組み込みホストは WasmGC 上のセッションを保持し、属性を同じ Java 参照として次のリクエストに渡す。ID の変更、明示的な無効化、タイムアウトに対応し、失効した ID で元のセッションにアクセスできないことを Tomcat と比較した。[セッション管理](../src/runtime_cli/binary_servlet/sessions.rs) · [HttpSession の実装](../src/wasm/bytecode/servlet/sessions.rs)

バイナリ WAR は `COOKIE` と `URL` の両方を既定で使い、配備記述子で追跡モードを指定できる。Cookie がないリクエストでは、パスパラメーターからセッションを再開する。`encodeURL` と `encodeRedirectURL` は現在のサーバー宛てのリンクにセッション ID を付け、クエリとフラグメントを保持する。`sendRedirect` は相対 URL をそのまま `Location` に書き込み、応答を確定する。[URL の実装](../src/runtime_cli/binary_servlet/session_urls.rs) · [Jakarta Servlet 6.1 §7.1](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#session-tracking-mechanisms)

配備記述子の `HttpSessionListener`、`HttpSessionAttributeListener`、`HttpSessionIdListener` は、セッションと属性の Java 参照を受け取る。明示的な無効化、無操作タイムアウト、サーバー終了は同じ WasmGC の破棄経路を通る。セッションを参照できる間に破棄通知を逆順で実行し、無効化後に属性の削除を通知して WasmGC ルートを解放する。[セッション破棄](../src/wasm/bytecode/servlet/sessions.rs) · [ホストの失効処理](../src/runtime_cli/binary_servlet/sessions.rs)

`HttpSessionBindingListener` を実装した属性値には、保存前と置換・削除後に値自身のメソッドを呼び出す。配備記述子への登録は不要で、無効化・タイムアウト・サーバー終了で削除される属性も同じ通知を受け取る。[セッション属性](../src/wasm/bytecode/servlet/attributes.rs)

**✅ セッション属性のバインド例外を比較済み** [比較用 WAR](../tests/fixtures/ServletSessionBindingFailureProbe.java) で Tomcat 9・11 とコア Wasm・WASI HTTP の追加、置換、明示的な削除、無効化を比較した。追加・置換では処理を続ける。削除時は値を外してから例外を伝え、失敗した属性の削除通知を省く。置換時の解除イベントには null、削除・無効化時には旧値を渡す。バインド通知と属性変更通知で同じイベントを使うケースは参照の一致も確認した。

**✅ 分散可能な WAR のセッション属性検査を実装・比較済み** `web.xml` と読み込み対象の各 `web-fragment.xml` が `<distributable/>` を宣言した場合、`HttpSession.setAttribute` は属性値の `Serializable` 実装を確認する。拒否した場合は既存の値を保持し、バインド通知も発生しない。配列、内部に非直列化オブジェクトを含む値、Tomcat のクローラー用除外属性、null での削除、リクエスト・コンテキスト属性も[比較アプリ](../tests/fixtures/ServletDistributableProbe.java)で検証した。`bash tests/compare-servlet.sh` の `--distributable`、`--local-session`、`--shared-fragment`、`--local-fragment`、`--excluded-fragment`、`--complete-fragment` で Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントを比較する。`HttpSessionActivationListener` は型と両デフォルトメソッドを登録した。[残課題「HTTP セッションの永続化と複製」](#todo-sessions)。

バイナリ WAR の `HttpSession.Accessor` は、元のリクエストの外でも同じ WasmGC セッションをコールバックに渡す。リクエストとアクセサーの両方が無操作タイムアウトの計算に参加し、ネストしたコールバックや例外がある場合もアクセスを終了する。アクセサーは取得時の ID を保持し、ID の変更・無効化・期限切れ後の呼び出しは `IllegalStateException` になる。[Rust ホストのアクセス処理](../src/runtime_cli/binary_servlet/sessions.rs) · [Jakarta Servlet 6.1 の Accessor](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/http/HttpSession.Accessor.html)

## ソースコンパイラでの検討と計測

以下はソースコンパイラで行った実装と調査の記録。計測結果と、Java の動作を保つための最適化条件はアーカイブコンパイラでも参照する。

Java ソースをビルドするときに、**どのクラスが生成され、どの操作が観測されるか**を解析し、用途に合ったデータ表現と処理を選ぶ。Java のソースと公開 API はそのまま使えるようにする。配布物には必要な標準ライブラリを含め、アプリの配備先に Rust ツールチェーンを要求しない。

旧ソースコンパイラでは、Rust でビルドした javawc と同梱ソースだけでアプリのビルドから起動まで行う構成を検討した。現行の構成では、Java のビルドツールがアプリの JAR・WAR を作成し、javawc がそのクラスファイルを Wasm に変換する。変換と配備先での実行には同梱されたランタイムとクラスファイルを使う。

**現行の着手順は、Wasm のネイティブ AOT を前提に、基本 API の対応、文字列比較、配列コピー、寿命が明確な割り当ての除去を優先する。** 第22〜25節に JDK との比較、AOT の実測、実装順をまとめた。第26節では、呼び出し元と配布物が決まることで、実行時の型判定や処理手順の解釈をどこまで省けるかを検証する。

第27節では、Java ビルド時の Annotation Processing と、`Proxy.newProxyInstance` のインターフェースプロキシおよび Spring AOP の具象クラスプロキシの事前生成を扱う。

当初の試作候補は三つある。文字列の繰り返し連結でコピーを減らす。数値の十進表記で Rust 製 Wasm 関数の同梱を通す。整数を数えるローカルな `HashMap` で、Java のクラス利用を Rust コレクションに置き換える。この三つで、命令生成、ライブラリのリンク、プログラム解析という異なる投資の効果を個別に判断できる。計測済みの試作には条件と結果を併記する。API の差分試験には、リポジトリの調査実績がある OpenJDK 25.0.2 を最初の比較対象とし、既存の Java リリース指定も維持する。

| 主に改善したい指標 | 最初に測る候補 | 次に検討する候補 |
|---|---|---|
| 定常処理の CPU 時間 | 文字列連結、数値変換、整数の集計 | 仮想呼び出しの直接化、ストリームの融合、SIMD |
| ヒープと一時メモリ | boolean 配列、builder の中間配列、Rust 表と GC 表の使用量 | Compact Strings、局所オブジェクトの分解、例外フレームの圧縮 |
| リクエストの応答時間 | UTF-8 変換、ヘッダー検索、本文転送時のコピー | ルート索引、チャンク転送、割り当て削減後の GC の影響 |
| コールド起動と配布サイズ | 空 CLI に入る関数・型・テーブルと初期化処理 | 共通ランタイムの重複排除、メタデータの遅延生成 |
| ビルド時間 | 標準ライブラリの再解析、Rust 関数の事前ビルド | 依存関係に応じたキャッシュの再利用、リンク時間の短縮 |

## 1. 現在地と設計上の選択

| 現在の javawc | 計画に生かす点 |
|---|---|
| JAR・WAR・Spring Boot fat JAR 内のクラスファイルを読み、バイトコードを WasmGC 命令へ変換する。 | クラス階層と配備物全体を解析し、到達する実装とリソースをリンクする。[コンパイラ](../src/wasm/bytecode.rs) |
| Rust ランタイムが標準クラスと `java.compiler` の API を提供する。`JavaCompiler.run` と `getTask` は Wasmtime ホスト内で、OpenJDK のコンパイラクラスを参照して Rust で再実装したコンパイラを使う。 | CLI と Servlet の双方から使える標準 API の実装を拡張し、OpenJDK を使った差分試験で API ごとの動作を確認する。OpenJDK と Tomcat の参照用ファイルは Cargo のパッケージ対象から外す。[Rust のコンパイラ呼び出し](../src/runtime_cli/archive/compiler.rs) |
| オブジェクトは GC 構造体。プリミティブ配列と文字列はデータ配列を包む構造体を持つ。ホスト引数と canonical ABI のための一時リニアメモリもある。 | GC が追跡すべき参照、Rust が所有する数値・バイト列、WASI に渡す一時領域にそれぞれ寿命を与える。型と配列 · [一時メモリ](../src/wasm/memory.rs) |
| 別々にコンパイルした JAR は明示的な native binding でリンクできる。共有ヒープ上では互換な core 関数シグネチャを通して Java 参照を渡す。 | 単一 JAR 内の専用表現と JAR 間の公開表現を区別する。既存の明示 binding の優先順位を保つ。native binding · [共有リンク](../src/wasm/shared.rs) |
| 仮想呼び出しはクラス階層から型テストを生成する。例外、クラス初期化、モニター、リフレクションに実装と試験がある。 | 高速経路にも Java の副作用、失敗時の状態、オブジェクト同一性を引き継ぐ。既存の試験を一般経路と最適化経路の両方で再利用する。dispatch · リンク試験 · コンパイラ試験 |

JEP 534 が圧縮形式をデフォルトにする対象は HotSpot の物理ヘッダーである。WasmGC オブジェクトの物理サイズやアラインメントはエンジンが決める。javawc が直接制御できるのは、生成するオブジェクトの数、追加フィールド、データ幅、参照の寿命、同梱するコードである。ヘッダー最適化ではこの五つと実メモリを測る。[JDK 27 での変更](https://inside.java/2026/09/12/jdk-27-runtime-updates/) · [WasmGC の型と参照](https://github.com/WebAssembly/gc/blob/main/proposals/gc/Overview.md)

アーカイブ内のクラス名を検索順ごとに索引化し、`ResourceBundle` の探索では解析済みのクラスを再利用する。定数プールの ASCII 文字列はバイト列で保持し、Java 固有の文字列は UTF-16 コード単位を保持する。仮想呼び出しでは、割り当て済みの型を親クラスと実装インターフェイスごとに索引化する。配列の候補は、共変性と動的レイアウトを含む型情報に基づいて更新する。[クラス解決](../src/wasm/bytecode/classes.rs) · [仮想呼び出しの展開](../src/wasm/bytecode/link.rs)

`Object.getClass()` のレシーバーについてクラス型が検証で確定する場合、そのサブクラスと公開メンバーの継承元にリフレクションの候補を絞る。リンク中にサブクラスへ新たに到達したときも候補を追加する。[比較用フィクスチャ](../tests/fixtures/BoundedReflectionProbe.java)

引数型の列が同じメンバーは、反射検索で引数型をまとめて照合する。呼び出し側では引数の変換、レシーバーと個数の検査、呼び出し先の例外のラップを共有する。レコードの構成要素の型が欠落している場合は、`getRecordComponents()` が呼ばれた時点で原因付きの `NoClassDefFoundError` を送出する。[呼び出しの比較](../tests/fixtures/ReflectionInvocationProbe.java) · [欠落した構成要素の比較](../tests/fixtures/MissingRecordComponentProbe.java)

## 2. ビルド時に決める三つのこと

| ビルド時に分かること | 出力例 | 実行時に残る処理 |
|---|---|---|
| 入力・結果が定数で、計算を移しても観測結果が等しい | 文字列のエンコーディング、固定キーの検索表、Servlet のルート索引、定数パターンの解析表 | 生成済みデータの参照。コンパイル時エラーに変えてはいけない例外や、クラスの初期化は元の位置で発生させる。 |
| 入力は実行時に来るが、型・操作・寿命は決まる | `HashMap<i32, i32>`、`Vec<i32>`、文字列連結の一括割り当て、整数ストリームのループ | Java の入力を受けて毎回処理する。インスタンス生成や可変状態は呼び出し単位で独立させる。 |
| 公開境界や任意の Java コードから操作される | Java 互換の GC オブジェクト。内部の数値計算、配列コピー、検索などを個別に置換 | Java の動的ディスパッチ、型検査、例外、同一性、ビューの更新を実装する。 |

**実装手段も選ぶ。** GC 配列やオブジェクトを読む短い処理は、Rust 製コンパイラが WasmGC 命令を直接生成する。ハッシュ表・桁変換・圧縮などのまとまった処理は、通常の Rust をゲスト用の core Wasm に事前コンパイルして組み込む。ファイル、時計、乱数、HTTP は既存の WASI 境界を使う。たとえば `HashMap.put` はゲスト内の関数呼び出しで完結できる。

### コンパイラに追加する解析

1. **対象を厳密に同定する。** 標準ライブラリの供給元、完全修飾クラス名、解決済みの宣言・シグネチャ、Java リリース、実装の版を照合する。[ランタイム優先のクラス解決](#runtime-class-priority) で供給元を確定し、選択されたクラスに対するユーザー指定の native binding とサブクラスの override を尊重する。最初は同梱クラスを対象とし、指定版の OpenJDK ソースへの適用は動作を照合したものから登録する。
2. **型消去前の情報と実際の操作を結ぶ。** 現在の本体変換は型解決と命令生成を併せて行う。解決済み呼び先、式の型、割り当て元、制御フロー、評価順、例外を投げ得る操作を記録できる小さな中間表現を候補メソッドから導入する。既存のオーバーロード解決と型推論を共用し、最適化の有無で解決結果が変わらないようにする。
3. **生成箇所ごとに利用を追う。** ローカル変数・引数・戻り値・分岐で合流する別名を追跡する。値がフィールドや配列に保存される、ラムダに捕捉される、公開境界へ渡る、比較・同期・反射に使われるかを記録する。コンテナ本体、要素、iterator・ビューは別の寿命を持ち得る。まず単一メソッド内で完結させ、次に既知の private/final メソッドへ解析を広げる。
4. **呼び出しグラフと副作用を求める。** 仮想・インターフェース呼び出し、コンストラクタ、クラス初期化、例外ハンドラ、ラムダ、登録済みコールバックを辺に加える。再帰は要約が安定するまで計算する。未解析の呼び先やリンク先からの再入を含む場合は「参照を保持・変更し得る」と扱う。全プログラムがリンクできるときに限り、リンク時にこの判定を細かくする。
5. **割り当て単位で表現を一つ選ぶ。** 専用表現の条件をすべて満たせば、生成・操作・解放をまとめて変換する。一か所でも公開ビューが必要なら、初期版はそのインスタンスの生成時から一般表現を使う。別名が生じた後に内容だけをコピーして切り替えると、変更や参照同一性が分裂する。特殊化の数と増加する Wasm バイト数にも上限を設ける。
6. **理由を開発者が調べられるようにする。** ビルド用の任意レポートにソース位置、生成元、選択した表現、見送った理由、追加される関数・データを出す。規則ごとに無効化できる比較ビルドを用意する。代替となる Java 基本実装もない API は、従来どおりソース位置付きで対応状況を知らせる。

**✅ 実装・比較済み** ランタイム組み込みクラスの例外宣言は仮想クラスファイルとリフレクションで共有する。`Object.wait` の3種類のオーバーロードと `notify`、`notifyAll` の修飾子、`wait(long)`、`Thread.sleep(long)`、`FileReader(String)`、アプリ定義メソッドの例外型を Java 8・11・17・21・25 で比較した。`getExceptionTypes`、`getGenericExceptionTypes`、`getAnnotatedExceptionTypes` を確認する。[比較用アプリ](../tests/fixtures/DeclaredExceptionProbe.java)

**✅ 実装・比較済み** Java 25 の `ScopedValue` と Java 21 のプレビュー API を実装した。束縛は Java スレッドごとに保持し、`Carrier.run` と `call` の正常終了時と例外送出時に復元する。再入、上書き、`null`、未束縛の例外、通常スレッドと仮想スレッドの分離、実行中断と GC 後の参照を `--scoped-value` で比較した。[実装](../src/wasm/bytecode/language/scoped.rs) · [比較用アプリ](../tests/fixtures/ScopedValueProbe.java) · [Java 21 固有のメソッド](../tests/fixtures/ScopedValuePreviewProbe.java)

<a id="scope-scope"></a>

**✅ Java 21 プレビューの StructuredTaskScope を実装・比較済み**　継承可能なクラスと `ShutdownOnFailure`・`ShutdownOnSuccess`、`Subtask.task()` を Java 21 用に実装した。[実行比較](../tests/fixtures/StructuredScope21Probe.java) で `handleComplete` のオーバーライド、複数回の fork と join、期限切れ後の再待機、失敗時の割り込み、成功時の null、例外変換、入れ子・外部スレッドからの操作、ScopedValue 継承を OpenJDK 21 と照合した。[宣言比較](../tests/fixtures/StructuredScope21MetadataProbe.java) は公開メソッドの総称型・例外宣言とクラス修飾子を対象とする。JDK 21 の java と javac を使い、`bash tests/compare-runtime.sh --structured-scope` と `--structured-scope-metadata` で再現できる。実行は既存の協調スケジューラーを使用する。

**✅ 実装・比較済み** Java 25 プレビューの `StructuredTaskScope` で、開始時の `ScopedValue` の継承、仮想スレッドと指定ファクトリーによる実行、所有者チェック、`fork`・`join`・`close`、キャンセル時の割り込みと終了待ちを比較した。標準の5種類の `Joiner` とアプリ独自の集計、タイムアウト、タスク拒否を `--structured-scope` で確認した。公開メソッドの総称型宣言とクラス修飾子は [`--structured-scope-metadata`](../tests/fixtures/StructuredScopeMetadataProbe.java) で比較した。[実装](../src/wasm/bytecode/concurrent/structured.rs) · [比較用アプリ](../tests/fixtures/StructuredScopeProbe.java)

**✅ 実装・比較済み** Java 25 の [`--scope-nesting`](../tests/fixtures/ScopeNestingProbe.java) で、外側を先に閉じた場合の終了待ちと例外の優先順位、解放後の `fork`・`join`、スレッドファクトリーの呼び出し順、`ScopedValue.run`・`call` から戻る際の自動解放と抑制例外、仮想・プラットフォームスレッド終了時の子タスク待機を OpenJDK と比較した。メイン・仮想・プラットフォームの各スレッドで初回の束縛解除前後の `fork` と `close` を確認した。メインスレッドに未解放のスコープがある場合は子タスクの終了後にシャットダウンフックが実行されることも確認した。

**✅ LongAccumulator と DoubleAccumulator の公開 API を比較済み** [比較テスト](../tests/compare-accumulator.sh) と既存の AdderProbe で Java 8・11・17・21・25 と一致。初期値の復元、演算子の例外、2 スレッド更新、符号付きゼロ、NaN、get の上書きを確認した。協調実行で単一値を更新し、演算中に値が変わると再試行する。[直列化テスト](../tests/compare-serialized-collections.sh) では同じ5バージョンと双方向に読み書きし、出力バイト列、共有参照、復元後の演算とリセット、負のゼロのビット列を確認した。

**✅ AtomicReferenceFieldUpdater を比較済み** [比較テスト](../tests/compare-reference-field-updater.sh) で Java 8・11・17・21・25 の参照同一性による CAS、null、交換、更新関数の再試行、累積、値の型検査とフィールド宣言の検査を確認した。

**✅ CountedCompleter と独自 ForkJoinTask の完了処理を比較済み** [比較テスト](../tests/compare-counted-completer.sh) で Java 8・11・17・21・25 の未完了件数の操作、親子の完了通知、例外伝播の継続と停止、exec が false を返した後の待機、明示完了と再利用を照合した。

**✅ CountedCompleter.helpComplete と ForkJoinTask のキュー操作を比較済み** [比較テスト](../tests/compare-counted-help.sh) で Java 8・11・17・21・25 の実行件数制限、親子判定、tryUnfork、getQueuedTaskCount、二重実行防止を確認した。Java 8 では先頭に無関係なタスクがある場合に古い側も調べる。helpComplete の対象は同じスレッドが投入したタスク。

**✅ ForkJoinTask の時間制限付き待機と余剰タスク数を比較済み** [比較テスト](../tests/compare-fork-timed-join.sh) で Java 21・25 の quietlyJoin と quietlyJoinUninterruptibly の時間切れ、割り込み、異常終了とキャンセルを照合した。getSurplusQueuedTaskCount は Java 8・11・17・21・25 で比較した。競合中の瞬間的な値には差が生じる可能性がある。

<a id="scope-pool"></a>

**✅ ForkJoinPool の待機とタスク実行を比較済み** [比較テスト](../tests/compare-fork-quiescence.sh) で Java 8・11・17・21・25 の isQuiescent、awaitQuiescence、ForkJoinTask.helpQuiesce を照合した。ワーカーからの再帰的な投入と外部スレッドによる実行、失敗したタスク、時間切れ、割り込み状態の維持、共通プールと停止後を確認した。[残課題「ForkJoinPool と同期処理」](#todo-pool)。

**✅ ForkJoinPool の投入数とタスクの一括取得を比較済み** [比較テスト](../tests/compare-fork-drain.sh) で Java 8・11・17・21・25 のキュー件数、pollSubmission、drainTasksTo、execute と submit の例外処理を確認した。Java 11 以降では ForkJoinTask.pollSubmission も照合した。複数キューが競合するときはプール全体の古い順で取得する。

**✅ ForkJoinTask のローカル取得と別ワーカーからの取得を比較済み** [比較テスト](../tests/compare-fork-queue.sh) で Java 8・11・17・21・25 の peekNextLocalTask、pollNextLocalTask、pollTask を検証した。通常の後入れ先出し、非同期モードの先入れ先出し、別ワーカーからの取得順、外部投入と二重実行防止を照合した。[残課題「ForkJoinPool と同期処理」](#todo-pool)。

**✅ ForkJoinTask の再帰処理を比較済み** [比較テスト](../tests/compare-fork-task.sh) で Java 8・11・17・21・25 の RecursiveTask、RecursiveAction、adapt の 3 形式、fork、join、invoke、quietlyInvoke、プールへの直接投入が一致した。独自の exec が false を返す場合と CountedCompleter は上記の専用テストで確認した。

**✅ ForkJoinTask の完了と再利用を比較済み** [比較テスト](../tests/compare-fork-lifecycle.sh) で Java 8・11・17・21・25 の complete、quietlyComplete、completeExceptionally、reinitialize を検証した。adaptInterruptible は Java 21・25 の Callable と Java 25 の Runnable の 2 形式を比較し、割り込み状態、例外の伝播、cancel(true) を確認した。

**✅ ForkJoinTask.invokeAll の 3 形式を比較済み** [比較テスト](../tests/compare-fork-invoke-all.sh) で Java 8・11・17・21・25 の 2 タスク、配列、コレクション、失敗時の例外伝播、兄弟タスクのキャンセル、null 要素と反復キャンセル、外部から投入したタスクの割り込み動作を確認した。

**✅ ForkJoinTask と Phaser の待機を比較済み** [比較テスト](../tests/compare-fork-join-wait.sh) で Java 8・11・17・21・25 の並列度 1 での進行、入れ子の join と get、時間切れ、quietlyJoin、例外・完了状態の取得、タグの比較交換が一致した。待機中はプールのサイズを一時的に調整する。[残課題「ForkJoinPool と同期処理」](#todo-pool)。

**✅ Phaser を比較済み** [比較テスト](../tests/compare-phaser.sh) で Java 8・11・17・21・25 の 3 階層の親子関係、再登録、強制終了、onAdvance のオーバーライド、時間切れ、割り込み、2 スレッドでの反復同期を確認した。[残課題「ForkJoinPool と同期処理」](#todo-pool)。

**✅ CyclicBarrier と BrokenBarrierException を比較済み** [比較テスト](../tests/compare-cyclic-barrier.sh) で Java 8・11・17・21・25 の反復同期、割り込み、タイムアウト、リセット、バリア処理失敗時の例外伝播と再利用を確認した。比較には協調実行を使った。[残課題「ForkJoinPool と同期処理」](#todo-pool)。

**✅ ForkJoinPool.managedBlock を比較済み** [比較テスト](../tests/compare-managed-block.sh) で Java 8・11・17・21・25 の ManagedBlocker の反復呼び出し、割り込み、所属プールの判定、並列度 1 のプールで待機を解除する別タスクの実行と終了を確認した。

<a id="scope-exchange"></a>

**✅ Exchanger を実装・比較済み** [比較テスト](../tests/compare-exchanger.sh) で Java 8・11・17・21・25 の参照交換、null、時間切れと割り込み後の再利用、待機処理を共有する SynchronousQueue の動作が一致。12 スレッドを同じ開始条件で解放し、4 回の各試行で全員の交換相手が互いに一致し、自己交換と前回の参照の混入がないことも確認した。現在の交換スロットは 1 つ。`exchange` の相手探索と待機者の登録は同じモニター内で行い、相手がいればその場でペアが成立する。この構造では相手を待つスレッドは最大 1 つなので、スロット数だけを増やしても並列度は上がらない。複数 CPU での効果は未検証。[残課題「Exchanger」](#todo-exchange)。

**✅ AtomicMarkableReference と AtomicStampedReference の公開 API を比較済み** [比較テスト](../tests/compare-atomic-pair.sh) で Java 8・11・17・21・25 の参照同一性、null、スタンプの上下限、結果を格納する配列の例外、weakCompareAndSet からの仮想呼び出しが一致した。現在の協調実行では比較と更新の間に中断点を置かない。[残課題「ゲスト Java の並列実行」](#todo-workers)。

`ThreadLocal` と `InheritableThreadLocal` は Java スレッドごとに独立したテーブルを遅延確保する。キーは弱参照で保持し、継承テーブルだけを子スレッドの生成時に `childValue()` 経由でコピーする。終了時には両テーブルへの参照を解放する。`AtomicBoolean` は単一の WasmGC ストア内で、中断点を設けずに比較・更新・交換を行う。Java 9 で追加された操作は対象バージョンに応じて公開する。[ThreadLocal の比較](../tests/fixtures/ThreadLocalProbe.java) · [AtomicBoolean の比較](../tests/fixtures/AtomicBooleanProbe.java)

`Runtime` の終了フックはコマンドの通常終了時と `exit()` 時に登録済みの Java スレッドとして実行する。`halt()` は直ちに終了する。`TimeUnit` は全7単位の変換でゼロ方向に丸め、範囲外の値を `long` の上下限に収める。Java 11 以降は `Duration` からの変換も扱う。[終了処理の比較](../tests/fixtures/RuntimeShutdownProbe.java) · [単位変換の比較](../tests/fixtures/TimeUnitProbe.java)

`Externalizable`、`ObjectInput`、`ObjectOutput`、`DataInput`、`DataOutput` のインターフェイスに対応する。継承関係、検査例外、アプリケーション実装への仮想呼び出しを扱う。オブジェクトストリーム形式の実装は途上。[インターフェイスの比較](../tests/fixtures/ObjectIoInterfacesProbe.java)

**✅** [書き込みロックと int・long 両方の同期器の Condition](../tests/fixtures/LockConditionsProbe.java) で、待機列の参照、通知、状態の復元を Java 25 と比較した。

`ReentrantLock` は WasmGC に所有スレッド、再入回数、待機列を持つ。公平モードの取得、割り込み、期限付き待機、待機列の照会に対応する。`Condition` は再入回数を保存してロックを解放し、通知時に待機者を取得列へ移し、ロック回復時に回数を戻す。[ロックと Condition の比較](../tests/fixtures/ReentrantLockProbe.java)

## 3. コレクションを Rust に変換する具体例

**✅ ローカルな整数の頻度表を共有 Rust ランタイムで集計。** [コンパイラ](../src/wasm/bytecode/lower/frequency.rs) が次の静的メソッドの命令列全体と分岐先を検査する。組み込みの型に解決でき、例外ハンドラーがなく、単一スレッドで非 null の入力を走査するとき、[max-int-frequency](../src/runtime_cli/archive/array_order.rs) を1回呼ぶ。WasmGC の配列から最大256個ずつ取り出し、Rust の `HashMap<i32, i32>::entry` で更新する。出現数は配列長以下で、表は関数を抜けるときに解放される。参照の保存、既定値の変更、サブクラス、null 入力は元の処理を通す。

**✅ ローカルな整数集合の種類数と重複判定も比較済み。** `Set<Integer> seen = new HashSet<>();` に拡張 for で `int[]` の各値を追加し、最後に `seen.size()` を返す場合と、`!seen.add(value)` で直ちに true を返し最後に false を返す場合は `int-set-scan` で処理する。後者は重複後に次のチャンクを要求しない。これらの集合と頻度表は、空配列ならコレクションクラスの初期化後に0を返し、Rust を呼ばない。表の拡張時に `try_reserve` が失敗した場合は一時表を破棄し、元の Java ループで再実行する。再読込が安全な単一スレッド・副作用のない処理に限定している。

[比較試験](../tests/fixtures/IntFrequencyProbe.java) の `--int-frequency` で OpenJDK 8・11・17・21・25 と照合し、両方の import を確認した。Java 25 では別途、検証用 Wasm の3か所で復帰分岐を強制して出力の一致を確認した。実際のメモリ枯渇は発生させていない。

[計測](../tests/measure-lowering.sh) は Java 25、同一 dev ランタイム、CPU 固定。第9節の手順で計測した1回の集計時間を示す。頻度表は最大197種類、集合は全要素が異なる入力、早期終了だけは先頭2要素が等しい入力を使った。Wasm の増加分には元の Java 処理への復帰に必要なコードも含む。

| 処理 | 配列長 | 変更前 (µs) | 変更後 (µs) | Wasm 増分 |
| --- | ---: | ---: | ---: | ---: |
| 最大出現回数 | 0 | 0.253 | 0.022 | 120 B |
| 最大出現回数 | 1 | 11.607 | 4.981 | 120 B |
| 最大出現回数 | 8 | 70.164 | 7.235 | 120 B |
| 最大出現回数 | 128 | 1,248.473 | 42.135 | 120 B |
| 最大出現回数 | 1,024 | 8,463.559 | 201.098 | 120 B |
| 種類数 | 0 | 5.615 | 0.024 | 116 B |
| 種類数 | 1 | 10.476 | 3.438 | 116 B |
| 種類数 | 8 | 66.153 | 8.065 | 116 B |
| 種類数 | 128 | 940.851 | 55.777 | 116 B |
| 種類数 | 1,024 | 8,032.684 | 502.766 | 116 B |
| 重複判定 | 1,024 | 7,070.781 | 431.346 | 117 B |
| 重複判定・早期終了 | 1,024 | 14.076 | 5.898 | 117 B |

```java
static int mostFrequentCount(int[] input) {
    Map<Integer, Integer> counts = new HashMap<>();
    int best = 0;
    for (int value : input) {
        int count = counts.getOrDefault(value, 0) + 1;
        counts.put(value, count);
        if (count > best) best = count;
    }
    return best;
}
```

ここでは正確な具象型が既知で、キーと値は常に非 null の整数であり、箱詰めされた参照は外に出ず、`put` の戻り値も使われない。

同じ宣言でも `Object old = counts.put(k, v)` を外に返す場合は、以前に格納した値の参照が観測され得る。`keySet()` を保持して後から `put` する場合は、取得済みビューにも変更が反映される。raw 型の別名から異なる型が入る場合もある。これらは同じ Java API のまま GC 管理の基本実装を使う。型引数だけで整数表に決めるといずれも壊れる。[Java Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html) · [JLS の型変換・boxing](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html)

| Java の利用形態 | 候補表現 | 適用条件・検証点 |
|---|---|---|
| ローカルな `HashMap<Integer,Long>`、`HashSet<Integer>` | Rust `HashMap<i32,i64>`、`HashSet<i32>`。密で範囲が小さいキーは配列と在席ビット表も比較 | null キー・値、欠損と既定値、以前の値、削除、box の同一性を調べる。通常表、密な表、少数要素の線形表の切替点を測る。[Rust collections](https://doc.rust-lang.org/std/collections/index.html) |
| 文字列キーの表、任意の Java オブジェクトの表 | 固定・既知の文字列はビルド時に ID 化。一般の表は GC 配列にキー・値を格納し、ハッシュと位置はスカラーで持つ | 動的な同内容の文字列も一致させ、未知の文字列も検索できるようにする。可変オブジェクトでは対象実装の Java `hashCode/equals`、例外、null を扱う。参照を返す操作は実際に格納されたオブジェクトを返す。[Java HashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/HashMap.html) |
| `ArrayList`、`ArrayDeque`、`PriorityQueue` | 非公開の数値列なら `Vec`、`VecDeque`、ヒープ。Java 参照列なら GC 配列を利用 | `List.remove(int)` と `remove(Object)`、`subList` の共有、両端操作、null の可否、比較器の呼び出し、キューの先頭が最小となる順序を型別に試験する。 |
| `Map.of`、`List.of`、`Set.of`、`EnumMap/EnumSet`、`BitSet` | 空・単要素の専用表現、小配列、enum ordinal 索引、ビット列。固定キー集合の索引だけを事前生成 | 現行の `FixedMap` はキーを別配列にも持つ。小サイズから比較し、null、重複、変更操作の例外、enum 型、要素の可変性を保つ。引数の副作用は呼び出し位置で評価する。FixedMap |
| `Map.of`、`Map.ofEntries`、`Map.copyOf`、`Collections.singletonMap` | 空と単要素は専用表現。複数要素は WasmGC 配列にキーと値を交互に保持し、Java のハッシュと等価判定で線形探索する | ファクトリの null と重複キー検査、変更不能なエントリー、コピー後の独立性、Java 8 の singletonMap の null を比較済み。[直列化の相互運用も確認済み](#scope-serialization)。 |
| `LinkedHashMap`、`TreeMap`、`IdentityHashMap` | 順序リスト付きの表、既知の自然順序なら Rust `BTreeMap`、GC 参照同一性で判定する表 | 挿入順とアクセス順、範囲ビュー、比較器の例外、`==` と内容同値を区別する。浮動小数キーは NaN と ±0 の Java 規則を実装する。[LinkedHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedHashMap.html) · [IdentityHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/IdentityHashMap.html) |
| `Iterator`、`Map.Entry`、`Collections` のビュー | 外へ出ない走査は添字ループ。公開ビューは元のコンテナを参照する GC オブジェクト | `Iterator.remove`、`Entry.setValue`、読み取り専用ビューとスナップショット、構造変更の検出を区別する。`HashMap` の未規定の列挙順や fail-fast のベストエフォート性も比較試験で考慮する。 |
| `LinkedList` | WasmGC の双方向リスト | 両端操作、添字指定の操作、双方向イテレーター、型付き配列へのコピー、クローン、逆順ビュー、サブリスト、spliterator を実装済み。[直列化の相互運用も確認済み](#scope-serialization)。 |
| `ArrayDeque` | WasmGC 参照配列の循環バッファ | Java 8・11・17・21・25 で両端操作、一括削除、イテレーター、型付き配列、クローン、spliterator を比較済み。✅ Java 21・25 で[逆順ビューの分割とストリーム](../tests/compare-reversed-deque-spliterator.sh)も比較済み。変更検出、走査順、1,024 件単位の初回分割を確認 |
| `WeakHashMap` | WasmGC のハッシュ表と参照キュー | 回収されたキーのマッピング除去、ライブビュー、イテレーターの削除、配列変換、コールバックを実装済み。GC による除去の後もイテレーターを使える。各ビューの spliterator は走査開始時に対象を確定し、クリア済みのキーを飛ばす |
| `ConcurrentHashMap` | WasmGC のハッシュ表を共有し、拡張後もイテレーターが元の表を走査する | 単一 Java スレッドでのキー操作、値の再計算、コレクションビュー、一括操作を実装済み。[並行処理と直列化の残課題](#todo-map) |

<a id="scope-map"></a>

**保存形式の検討**　空の `ConcurrentHashMap` を単独で保存すると OpenJDK 8・11・17・21・25 はいずれも 1,002 バイトを出力した。互換用の `segments` 配列を null に置き換えた試験データは163バイトで、同じ5バージョンで読み込めた。要素と自己参照を加えた試験データも復元できた。配列を省くと直列化フックやフィルターから見えるオブジェクトが変わるため、形式は[未決定](#todo-map)。

**✅ ConcurrentHashMap の一括操作を単一タスクで比較済み** [比較テスト](../tests/compare-concurrent-map-bulk.sh) で forEach・search・reduce 系 31 オーバーロードを Java 8・11・17・21・25 と照合した。一括操作に渡すエントリーは更新を拒否し、entrySet の通常のエントリーは更新できる。[残課題「ConcurrentHashMap」](#todo-map)。

Rust のハッシュアルゴリズムと走査順は Java の公開 `Map.hashCode()` や順序付き API の意味を決めない。Rust 表の内部ハッシュと Java が返す値を区別し、利用ターゲットでのハッシュ初期化、衝突時の性能、生成バイナリの再現性を確認する。Java コールバックを許す一般表では、Rust 側の排他的な借用を保持したまま任意の Java コードを呼び出さない構造にする。[Rust HashMap](https://doc.rust-lang.org/std/collections/struct.HashMap.html) · [Java Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html)

## 4. 標準ランタイムの組み込みとメモリ所有権

配布ランタイムには、Java SE の `java.*`／`javax.*` の公開 API と Jakarta Servlet API を含める。Java SE の内部処理は Rust の実装で供給し、AWT は OpenJDK のヘッドレス動作と比較する。Servlet は Wasmtime の実行ホストと WASI HTTP 0.2 を利用し、アプリから見える `jakarta.servlet.*` の型と呼び出し規約を維持する。アプリ単位の Wasm を一つの実行環境へリンクするときは、クラスローダーとデプロイメントの状態を保てる境界でランタイムコードを共有する。

SDK と一緒に配布する実装は、アプリごとに必要な部分をリンクできるようにする。Servlet の本文処理、ヘッドレス描画などの配置と、任意の Wasm を読み込む時期は第36節で扱う。

`javawc-cli compile` は、Servlet API を参照する JAR・WAR を読み、同梱ランタイムをアプリの Java クラスと同じ WasmGC ヒープにリンクする。`--servlet` を指定すると Java 側のデプロイメント入口を生成する。`javawc-cli serve` は起動時に同梱ランタイムの WASI HTTP ハンドラーとリクエスト・レスポンス変換をリンクし、セッションの時計と乱数、HTTP バージョン、TCP 接続の両端のアドレスとポートを供給する。接続情報は要求ごとに失効する識別子で参照し、IP アドレスの文字列化は Servlet が読み取る時点まで遅延する。外部の WASI HTTP ホスト用には `--standalone-servlet` でハンドラーと通信、時計、乱数のアダプターをコンポーネントへ同梱する。

受信 URI の Servlet・フィルターマッピング用の正規化は `javawc-cli serve` の Rust ランタイムが行う。正規化済みのパスは、リクエストから取り出した Java 文字列を再利用する。変換が必要な場合は正規化後のパスを UTF-8 で渡す。`getRequestURI()` と `getQueryString()` は元の URI の各部分を返す。外部 WASI ホスト向けの成果物はゲスト側で同じ処理を行う。[Rust のパス処理](../src/runtime_cli/servlet_path.rs) · [Jakarta Servlet 6.1 §3.5](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1#request-uri-path-processing)

Servlet の URL マッピングは、コンテキスト初期化後に Rust ランタイムがデプロイメント単位で索引化する。索引は実際に登録されたマッピングを Java の UTF-16 コード単位で照合する。Java 側は選ばれた登録番号から `HttpServletMapping` と `pathInfo` を構築する。コンテキスト初期化中に取得するディスパッチャーと、外部ホスト向けの配備は Java のマッピング処理を使う。[Rust の索引](../src/runtime_cli/servlet_routing.rs) · [Jakarta Servlet 6.1 §12](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1#mapping-requests-to-servlets)

名前付きアプリは `--source-module` でコンパイルするとき、`requires jakarta.servlet;` で同梱 Servlet API を参照できる。Java 25 の `import module jakarta.servlet;` と、リフレクションでのモジュール名も同じモジュール定義を使う。`ServletContext` はコンテナとアプリの Servlet バージョンをそれぞれ公開し、起動処理で宣言されたロールをデプロイメントのロール一覧に加える。`HttpSession.Accessor` のコールバックはデプロイメントの WasmGC ヒープにあるセッションを操作し、ホストの単調時計を使う既存の有効期限管理に参加する。無効化、期限切れ、セッション ID の変更後には、以前取得したアクセサーでコールバックを実行できない。

名前付きアプリの HTTP 配備は `--source-module` と `--servlet` を併用する。生成した配備入口をアプリのモジュールに置き、Servlet のパッケージをカプセル化したまま配備できるようにする。`--with-source-dependencies` を付けるとアーカイブ内の依存モジュールも同じヒープに組み込む。選択したモジュールのリソースはモジュール直下を基準とし、依存モジュールのリソースはモジュール名付きで ClassLoader から取得できる。

Servlet の配備時は、同梱ランタイムが Servlet API の四つのパッケージを提供する。WAR や `WEB-INF/lib` などに同じパッケージのコピーがあっても、クラスは同梱版を使う。名前付き配備の `requires jakarta.servlet` も同梱モジュールに解決する。既定の `javax.` 読み替えを使う場合は、旧パッケージのコピーも同じように扱う。[Jakarta Servlet 6.1 §10.7.2](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1#web-application-class-loader)

`UnavailableException` の状態はデプロイメント内で Servlet 登録ごとに保存する。一時的な停止にはランタイムの単調時計を使い、503 と `Retry-After` を返す。恒久的に停止した Servlet は 404 を返し、初期化に成功していたインスタンスを破棄する。外部 WASI HTTP 0.2 ホスト向けの Servlet コンポーネントでは、接続の引き渡しは実装途上で、`upgrade()` は `IOException` を返す。[Jakarta Servlet 6.1](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1#servlet-life-cycle)

| 境界 | 配置と寿命 | 最初に通す試験 |
|---|---|---|
| Java オブジェクト、相互参照、一般コレクション | WasmGC の構造体・配列が強参照を持つ。混成表では Rust が保持できるのはスカラーの索引で、対応する参照スロットを GC 側に置く。削除・失敗時にスロットを解放する。 | GC を挟んだ検索と更新、削除後の保持量、循環参照、複数 JAR から同じオブジェクトを変更する操作。 |
| Rust のローカルな表、数値演算、圧縮状態 | ゲスト内の Rust が割り当て・解放を担当する。Wasm 側には所有元インスタンスに属する不透明なハンドルか、明示的なバッファ範囲を渡す。GC 参照を整数アドレスにして格納しない。 | 正常終了、早期 return、Java 例外、ループの途中終了の各経路で一度だけ解放。ハンドルを使う場合は失効後の再利用と二重解放も検査。 |
| ホスト / Component 境界 | canonical ABI の一時領域と、長寿命の Rust アロケータの領域を分ける。ポインタと長さにはメモリの所有元がある。別 memory のモジュール間は値か明示コピーで渡し、共有する構成では同じ memory・領域・解放責任をリンク時に確認する。 | ABI の一時領域をリセットした後も Rust 表が使えること、複数インスタンス、再入時の一時領域、メモリ拡張後の参照を検査。[既存アリーナ](../src/wasm/memory.rs) |

初版の Rust コアは、事前に生成した小さな Wasm と対応する関数宣言をコンパイラに同梱する。例えば桁変換はビット列を受けて結果の長さとバイト範囲を返し、呼び出し側が Java 文字列を構築する。ローカル表は作成・検索・更新・解放のスカラー関数から始める。必要な関数群だけをリンクし、Rust の標準ライブラリ・アロケータ・定数表を含む増分サイズを計上する。リソース確保失敗や長さの積のオーバーフローは fallible な割り当てとエラー返却を使い、Java 側で対応する例外を発生させる。Rust panic や Wasm trap を通常の Java 例外処理に使わない。

**出力形式ごとの統合**を先に設計する。単体 core はスタンドアロンで動くよう、必要な関数・データ・memory を静的に組み込む。初回は桁変換だけで、Rust 出力の再配置、関数・データ・型・memory index の整合を検証する。Component では Rust core を内部でインスタンス化する方式も比較する。SharedComponent ではリンク済みアプリごとに共通ランタイムを一つ配置し、公開する GC 型の順序・再帰型グループ、例外タグ、クラスミラー、文字列プール、必要な機能と ABI 版を照合する。モジュールローカルの型番号やハンドルをそのまま別 JAR に渡さない。新旧の別々の成果物は、確認済みの組み合わせをリンクし、非互換なら再ビルドが必要な JAR を特定する。既存の出力・共有 ABI

ライブラリをソースから取り込む場合は、対象の OpenJDK タグ・元ファイル・変更箇所・著作権表示・ファイルごとのライセンスと例外指定を記録する。Rust 依存や同梱する Unicode 等のデータも配布元と版を記録し、同じ入力からランタイム Wasm を再生成できるようにする。既存プロジェクトのライセンス表記は `GPL-2.0-only WITH Classpath-exception-2.0`。[Cargo.toml](../Cargo.toml) · [LICENSE](../LICENSE)

## 5. 文字列、数値、データ処理

| 候補 | ビルド時の変換・ランタイムの変更 | 効果の測り方と互換条件 |
|---|---|---|
| `StringBuilder`、`StringBuffer` | 長さ・容量を持つ可変 GC 配列を用い、容量不足時に拡張する。局所的な builder はオブジェクトを省き、最終出力に直接書く。`StringBuffer` の公開操作は同期を保つ。 | 現行 `StringBuffer` に空から1文字ずつ4,096回追加すると連結先へ計8,390,656コード単位を書く。コピー量が入力長に比例すること、途中で取り出した文字列が後の更新で変わらないことを確かめる。StringBuffer |
| 文字列連結、リテラル、検索 | `prefix + id + suffix` を連結式として記録し、各項を一度だけ評価・変換して、最終長に合わせた配列に書く。定数は既存のインターン処理を使い、長いリテラルは passive data からの初期化も比較する。 | 副作用のある `toString()`、例外の順序、途中まで数値加算になる式、`s.concat("")` の同一性。バイト数、割り当て数、モジュールの初期化時間を測る。連結 · [リテラルの出力](../src/wasm/mod.rs) |
| Compact Strings | Latin-1 の全域に収まる文字列は1バイト、その他は UTF-16 の2バイト単位で格納する。リテラルの形式を事前決定し、builder は最初の広い文字で一度昇格する。`equals`、検索、ハッシュに同一形式用と混在用を用意する。 | ASCII、Latin-1、日本語、補助文字、単独サロゲートで照合。内容ハッシュと identity hash を区別する。短い文字列で形式タグやアラインメントが占める費用も含めて測る。文字列表現 · [Java String](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) |
| UTF-8、`Charset`、`Reader/Writer` | 第49節の共通変換処理を使い、文字セットが既知の呼び出しは名前の再解決を省く。長さを先に数える方式とチャンクへ直接書く方式を比較する。 | 不正入力の置換・報告、チャンク間で分割された文字、flush/EOF、エンコーダーごとの置換バイトを照合する。 |
| 整数・浮動小数点の入出力 | `Integer/Long.toString` を逆順の固定長領域に書く。`Float/Double.toString` は OpenJDK の Schubfach を参照する Rust 関数を試し、ビルド時定数とゲストの変換で共有する。パースは基数と入力型が既知なら専用ループにする。 | 現行の有限非ゼロの浮動小数変換では `int[37]` を持つ作業オブジェクトを5個使う。±0、NaN、無限大、最小非正規数、丸め境界、指数表記、桁あふれと例外を JDK と照合。現行の変換 · [OpenJDK の DoubleToDecimal](https://github.com/openjdk/jdk25u/blob/master/src/java.base/share/classes/jdk/internal/math/DoubleToDecimal.java) |
| `Math/StrictMath`、`Arrays`、`System.arraycopy` | ビット数え、回転、整数 min/max、原始配列の fill・copy・mismatch は意味が一致する Wasm 命令へ。参照の型が証明できるコピーだけ一括化する。ソートは数値専用と参照用を用意する。 | ±0、NaN、整数最小値、丸め、`StrictMath` の精度、オブジェクトソートの安定性、重複領域、異型要素で失敗するまでのコピー済み範囲を比較。既存 arraycopy |
| `BigInteger/BigDecimal`、UUID、Base64、CRC、ZIP | 多倍長整数の limb 演算はゲスト Rust 関数にし、固定基数・Base64 モード・多項式は事前に選ぶ。圧縮器と展開器は共通の Rust ランタイムに置き、まとめてデータを渡す。同梱ファイルの格納方式は第54節を参照。 | BigDecimal の scale と丸め、符号、ストリームの部分入出力、異常時の位置、ZIP の展開サイズとメモリ上限を確認。小入力でのコピー費用も測る。 |
| 正規表現、`String.split/replaceAll`、`Formatter`、`DateTimeFormatter` | 第51節の方式で定数の正規表現と日時書式を事前コンパイルする。`Formatter` の定数書式も事前解析する。文字リテラル検索は直接ループにする。動的パターン、後方参照、lookaround 等は対応する Java 互換経路を選ぶ。 | `Matcher` の領域・グループ・UTF-16 の位置、末尾空要素、置換文字列の規則、locale を確認。不正な定数パターンが未実行の分岐にあるときも、例外は元の実行位置で発生する。[Java Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) |
| Unicode、照合、日時、ロケール | `Character` の分類表や大文字小文字変換表を圧縮・共有する。`Duration` や既知の日時パターンは数値演算・事前解析にする。locale・タイムゾーンが明示されるアプリでは使用データを絞る。 | Unicode・tzdb・ロケールデータの版を固定して比較。夏時間の重複と欠落、ロケール依存の大文字変換、動的に指定できる地域、既定ゾーン・現在時刻の実行時取得を扱う。 |
| `Optional`、Stream、ラムダ、拡張 for | 外に出ない optional は存在フラグと値、既知の逐次 `map/filter/sum` は一つのループにする。プリミティブ列は boxing、局所 iterator・ラムダは割り当てを省く。 | `orElse` と `orElseGet` の評価タイミング、遭遇順、短絡、例外、close ハンドラを照合。比較器・ラムダが外に出る場合や parallel stream は個別に扱う。[Java Stream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/Stream.html) · 既存ラムダ変換 |

たとえば `return "id=" + n + ":" + name;` では、実行時に届く `name` の長さはビルド時に決まらない。それでも、数値の変換回数、連結の個数、定数部分の幅は決められる。最終長の配列に桁と文字列を順に書くところまでを実装単位にすれば、UTF-16 の現行表現で連結の改善を先に測れ、その後で Latin-1 による追加の省メモリを独立に評価できる。

## 6. オブジェクト配置、GC、コンパイラ

第52節の生存期間の解析を各最適化で共有する。生成を省ける値、途中で参照を手放せる値、領域を再利用できる値を区別し、割り当て量と回収後の使用量を別々に減らす。

| 候補 | 適用方法 | 観測される動作・判定材料 |
|---|---|---|
| boolean 配列と小さいフィールド | 現在 packed storage を使う `byte[]`、`short[]`、`char[]` に続き、`boolean[]` を `i8` にする。クラスの boolean/byte/short/char フィールドにも packed field と符号付き・符号なし読み出しを検討する。 | boolean 配列の要素領域は4分の1が目安。実ヒープ、アクセス速度、継承時のフィールド位置、clone、`byte[]` との実行時型区別を確認。ビット単位への圧縮は別に比較する。[型の生成](../src/wasm/mod.rs) |
| 配列ラッパー、identity hash、モニター | ローカルな配列が添字と長さにしか使われなければ GC 配列を直接使う。公開型は共通レイアウトを保つ。identity hash を観測しない内部表現から欄を除き、モニターは既存の必要時管理を活用する。 | `==`、`getClass`、identity hash、配列共変、`clone`、`synchronized`、別 JAR 渡しを追う。強参照のグローバル表で全オブジェクトを生かし続ける案は回収コストが高い。identity · monitors |
| boxing、record、一時オブジェクト | 数値 wrapper の一時生成を省く。外に出ない record・補助オブジェクトはフィールドを Wasm local に分解する。内部配列の値の平坦化は、null と共有・変更を表せる用途から試す。 | `valueOf` の同一性、明示的な `new`、null unboxing、コンストラクタやアクセサの副作用、例外、公開境界を検査。boxing · record |
| 仮想呼び出し、null・境界検査 | 具象型または唯一の実装が確定した呼び出しを直接化し、小さい処理をインライン化する。配列長、非 null、整数範囲が支配的な先行チェックで保証されるループは検査をまとめる。 | サブクラス・インターフェース・別 JAR の実装を含む候補集合、引数の副作用と例外順を照合する。既存コードの Wasm trap を Java の例外互換性の基準にしない。仮想呼び出し |
| 例外、スタックトレース | ビルド時にメソッド・ソース位置を小さい ID に割り振る。例外構築または `fillInStackTrace` で当時の ID 列を保存し、`StackTraceElement` は要求された時に生成する。 | 送出と取得の時点が違っても行番号・順序が正しいこと、再取得や返却配列の変更、cause・suppressed を検査。例外を投げない通常経路と、多発時を別々に測る。現行スタックトレース |
| リフレクションとクラス初期化 | 到達する型・照会 API に応じてメタデータ表を生成し、クラスミラーの生成を遅延する。副作用のない不変データや索引をビルド時に作る。 | `Class` の同一性、宣言メンバー、列挙した配列をユーザーが変更できること、初期化の順序・再帰・失敗後の動作を保持。時刻・環境・I/O を読む static 初期化は実行時に置く。reflection · [JLS 初期化](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html) |
| バルク処理、SIMD、サイズ制御 | バイト比較、ASCII 検査、チェックサムに、対応ターゲット用の SIMD 版とスカラー版を生成する。メソッド単位の重複排除、共通低速経路の分離、定数伝播を試す。 | 短い入力での分岐・呼び出し費用、端数と境界外読み、Wasm バイト数とエンジンのコンパイル時間を同時に測る。SIMD 機能は成果物に明示する。 |

独自ヒープも研究候補になる。全オブジェクトをリニアメモリに置いて 32 ビット参照を使えばヘッダーを設計できる一方、GC、スタック上の参照の列挙、循環参照、共有 JAR の ABI を自ら実装する費用がある。まずポインタを含まない短命の Rust データで効果を測り、一般の Java オブジェクトを移す価値があるかは、同じワークロードで WasmGC のラッパー除去後の結果と比較して判断する。

## 7. I/O、アプリの起動、配布とその他の SDK

| 領域 | ビルド時に決めること・実行時の処理 | 評価時に保つ性質 |
|---|---|---|
| NIO、バッファ、ファイル、標準入出力 | `ByteBuffer` の連続する get/put を一括化。`byte[]` を最後にストリームへ渡すだけなら、WASI 用チャンクへ直接書く。小さい write はまとめ、受け取り側が配列を保持する経路ではその寿命を保つ。 | position、limit、byte order、slice/duplicate の共有、read-only、部分 read/write、flush、close と例外。preopen 制約も維持する。ByteBuffer 実装 · [Java ByteBuffer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/ByteBuffer.html) |
| HTTP クライアント、Servlet | ヘッダーには少数要素の順序付き配列を使い、多数なら大文字小文字を区別しない索引を追加する。フォーム、UTF-8、リクエスト・レスポンス本文は、保持不要な経路から逐次処理する。 | 複数値と順序、response commit/reset、既知・未知の長さ、Flow の demand・キャンセル、異常終了時のリソース解放、セッションの寿命を維持。p95、1リクエスト当たりのコピーとピークメモリを測る。HttpFields · HTTP transport |
| ルーティング、リソース、サービス登録 | 第53節の方式で、`web.xml` とアノテーションからビルド時に確定する URL の索引を事前生成する。JAR リソース名の索引と、バイナリ経路の `ServiceLoader` のクラスパスプロバイダー一覧をビルド時に生成する。 | マッピングの優先順位、filter 順、複数登録、リソースの検索範囲、一回ごとの独立したストリーム、provider の遅延生成を検査。初期化の副作用は実行時に保つ。[Servlet 変換](../src/wasm/http/servlet.rs) · リソース |
| 起動、リンク、配布サイズ | 公開エントリ、Servlet コールバック、native binding、動的照会可能な対象を起点に、必要なメソッド・型・テーブル・WASI import のみ同梱する。共通 JAR 群の重複を除去し、コードと読み取り専用データを共有する。 | public static の既存 export、明示的なリソース参照、複数デプロイ間の可変状態の分離。同じ入力での再現性、空アプリの Wasm サイズ、コールド起動時間を測る。[出力処理](../src/wasm/mod.rs) · [Servlet ホスト](../src/runtime_cli/servlet_host.rs) |
| ビルド速度・反復開発 | 標準ライブラリの解析結果や事前ビルド済み Rust 関数を再利用する。キャッシュキーにソース・依存・コンパイラ版・Java リリース・ABI・ターゲット機能・binding を含める。最終リンクで到達性と型の整合を確認する。 | クリーンビルド、無変更、アプリ1メソッド変更、公開シグネチャ・binding・リソース変更の各時間を測る。キャッシュ有無で同じ成果物となることを検査。 |
| 日時・乱数・ネットワーク、暗号 API | 時計取得・乱数・ソケット等はホスト機能に結び、日時演算、UUID の表現、URI の解析はゲストに置く。将来の暗号 API は既知のアルゴリズム名・provider が固定された範囲で、既存実装を選択して同梱する。 | 壁時計と単調時計、タイムアウト、乱数源、provider の選択順と例外、利用可能な WASI 機能を保持。演算の事前評価が許せる値と実行ごとに取得する値を区別する。[現在の時計](../src/wasm/time.rs) |
| 同期、Future、並列実行 | 局所オブジェクトのロックは `holdsLock`・wait/notify・再入・外部観測がないと証明できた範囲で省略。同期的な完了が決まる Future の中間割り当てを検討する。スレッド・atomic・parallel stream は独立した機能として設計する。 | 現行の Java スレッドは単一の WasmGC ストアで協調実行する。同期 HTTP 送信は応答待ちの間に同じストアを占有する。実行順、ハンドラ例外、割り込み、モニター解放を検査。将来の並行プロファイルでは Java メモリモデルと共有 GC の要件を改めて満たす。実行モデル |
| シリアライズ、XML、サービス拡張 | 閉じた型集合ではシリアライズのフィールド記述や XML の固定名表を事前生成する。resource bundle の索引や JDBC 等の provider メタデータも、配布範囲が決まる場合に同梱する。 | 公開ワイヤ形式、参照共有・循環、カスタムフック、名前空間、動的 provider を扱う。これらは SDK 機能追加を伴うため、利用アプリと互換試験を用意できるものから着手する。 |

起動改善の測定には、何もしない CLI とルート数の異なる Servlet を使う。後者は「Wasm をコンパイルする時間」「インスタンス生成」「初回のルート検索」「定常リクエスト」を分けて測れる。ホスト側のエンジンやコンパイル済みコードを再利用する案では、セッションや static フィールドのインスタンス分離も試験に含める。

## 8. 実装順序と完了条件

| 段階 | 最初の変更箇所・依存関係 | 完了を判断できる成果 |
|---|---|---|
| 0　比較環境と標準 API の棚卸し | prelude・HTTP ライブラリ・OpenJDK ソースから、クラス、オーバーロード、利用可能な出力形式の一覧を作る。既存のリンク試験に最適化あり・なしを通す実行経路と、割り当て・コピーの計測を用意する。 | 同一 Java 入力の JVM と javawc の結果、現行 core/Component のサイズ・実行時間、差異が出る既知の未対応機能を記録できる。 |
| 1　専用 IR を待たずにできる改善 | `StringBuffer` と新しい共通 `StringBuilder` のバッファ、`boolean[]` の `i8`、UTF-8 の不要コピーを個別に変更する。桁変換で Rust 関数を組み込む最小の core/Component を作る。 | append の総コピー量が線形、生成 Wasm で boolean の packed storage を確認。桁変換の差分試験が通り、Rust 関数のサイズと境界コストが単独で分かる。 |
| 2　ビルド時のクラス置換を一例貫通 | 標準の `Map`・`HashMap` で頻度計算に必要な宣言と GC 基本実装を追加し、単一メソッドの利用解析、ゲスト Rust 表、例外時の解放を実装する。同じ解析を局所 builder または配列のラッパー除去にも適用する。 | 頻度計算の命令またはレポートで Rust 表の選択と boxing 除去が分かる。外部への別名あり・null 値あり・override ありの比較入力は互換経路を通る。比較対象は同じ API の GC 実装。 |
| 3　文字列・配列・呼び出しの統合 | 連結式の一括化、Compact Strings、局所 record の分解、単一ターゲット呼び出しを順に追加する。ABI が変わる公開型は共有リンクの版照合と一緒に導入する。 | CLI と HTTP で同じ文字列結果を得られ、共有リンクした2 JAR の間で文字列の同一性と配列更新の可視性が保たれる。短い日本語だけの入力についても実メモリと速度を記録する。 |
| 4　アプリ全体の起動・定常負荷を削減 | 到達性によるコードとメタデータの削減、事前生成したルート・リソース索引、バッファの一括転送、例外フレーム ID 化、ビルドキャッシュを実負荷の大きい順に追加する。 | 空 CLI の配布サイズ・コールド起動と Servlet の p95・保持量を別々に比較できる。実行中のセッション、別 JAR、I/O 失敗経路を含む統合試験が通る。 |
| 5　標準 API の拡張 | 使うアプリと比較試験がある順に List/Set/Stream、正規表現・日時、ZIP・多倍長演算等を拡張する。弱参照、追加スレッド、動的 provider は依存するエンジン・ランタイム機能を一件ずつ検証する。 | API ごとに対応する Java リリース、出力形式、一般実装、最適化条件、未対応操作を示せる。利用しないアプリへのコード・データの増加を確認する。 |

段階1の三つの改善は別々に採否を決められる。Rust 関数の静的リンクに時間がかかっても、GC 命令生成による文字列・配列の改善は進められる。逆に Rust 表が小さいマップで遅ければ、専用の小配列と使い分けるか、当面はスカラー演算・バルク処理に Rust を使う。いずれも同じ Java API で比較できる設計にする。

## 9. 測定、互換性試験、デフォルト化

[変換前後の比較スクリプト](../tests/measure-lowering.sh) は同じ JAR を指定した各コンパイラで変換し、実行には同じ `JAVAWC_CLI` を使う。例として `JAVAWC_CLI=target/debug/javawc-cli bash tests/measure-lowering.sh /tmp/previous-cli target/debug/javawc-cli` で全ケースを測定できる。環境変数 `JAVAWC_MEASURE_CASES` には空白区切りで対象を指定できる。整数表の4ケースには `@0`、`@1`、`@8`、`@128`、`@1024` で配列長も指定できる。例えば `JAVAWC_MEASURE_CASES="int-frequency@0 int-frequency@8 int-frequency int-distinct int-duplicate int-early"` で小入力と通常入力を比較する。`JAVAWC_REFERENCE_JAVA` で選んだ Java と計算結果が一致することを確認し、Wasm 全体のバイト数と1反復の中央値を出力する。各版の実行順を反転して2巡し、各8回の冒頭2回を除く。基準版の作成時は比較したい変更以外を揃える。異なるコミット間の結果には他の変更も含まれ得る。

**✅ バイトコード変換と実行時の連携試験** `cargo test --lib --bin javawc-cli -- bytecode` で[変換単体](../src/wasm/bytecode.rs)と[ランタイムを使う試験](../src/runtime_cli/archive/bytecode_tests.rs)を実行する。不正な入力では Java の呼び出し元がクラスのリンク時に受け取る `VerifyError` とメッセージを検査する。ランタイム側は CLI のアーカイブ用 import とクラス解決状態を使う。Servlet の試験は同期 HTTP リクエストを模擬し、属性の通知を経由して同じレスポンスを更新できることを検査する。未提供の import が実行された場合は失敗させる。

**比較は三者で行う。** 対象リリースの OpenJDK は Java の観測結果の比較対象、同じ javawc で変換を無効にした成果物は速度・メモリの基準、変換を有効にした成果物は採否の対象とする。一般実装を新設する API はまず JVM との一致を確認する。JDK が定めない順序やオブジェクトの物理サイズを完全一致の対象にしない。既存テストの `cargo test --test java_linking` と `cargo test --test wasm_compiler` を出発点に、変換別の反例を加える。

| ワークロード | 変化させる入力と計測するもの |
|---|---|
| 文字列・数値 | append を16・256・4,096回、短長混在の ASCII/Latin-1/日本語/補助文字、有限値の境界と無作為ビット列。割り当て数、コピー量、結果1件当たりの時間、変換表のサイズを測る。定数の畳み込み用と、外部入力を使う定常処理用を分ける。 |
| 表・配列・一般オブジェクト | 0・1・8・128・多数要素、密/疎キー、衝突・削除・再挿入、検索中心と走査中心。Rust 表、GC 表、小配列の切替点を測る。短命な DTO・boolean 配列を大量生成し、GC 構造体・配列の個数と保持量を比較する。 |
| CLI・Servlet | 空 CLI、ログ整形、フォーム処理、ルートとヘッダーの少数/多数、大きいボディ、セッションに値を保持する連続リクエスト。コールド起動、スループット、p50/p95、ピーク RSS、リクエスト終了後の使用量を測る。 |
| ビルドと配布 | 単一 JAR と共有する複数 JAR、最適化対象を使う/使わないアプリで、ビルド時間、core と最終 Component のバイト数、追加 import、コンパイル・インスタンス化の時間を比較する。 |

WasmGC の割り当て数・論理ペイロードは生成コードの計測用カウンタで取る。物理 GC ヒープや回収回数はエンジンが取得可能な範囲で併記する。Rust アロケータの生存バイト・ピーク、リニアメモリのページ数、ホスト RSS を別々に記録する。解放済みの Rust バッファも Wasm のページ数には残り得る。両者を分けると、リークと再利用可能な領域を識別しやすい。計時はカウンタを外した release ビルドで行い、エンジン・GC 設定、入力とシード、反復数、ウォームアップ、ばらつきを記録する。

**変換を止めるべき反例も試験にする。**

- 呼び出し・型では、同名のユーザークラス、明示 binding、override、raw 型、複数の具象型が合流する変数、ラムダによる捕捉を試す。生成コードの到達先も確認し、偶然同じ結果になったケースを拾う。
- 参照では、boxing のキャッシュ範囲内外、同じ値を持つ異なる参照、重複するビュー、null と未登録、`==`、identity hash、clone、モニターを試す。同じオブジェクトを2 JAR から更新する試験を含める。
- 制御フローでは、引数や `equals/hashCode/toString` の副作用・例外・再入、`finally`、部分更新、途中キャンセルを試す。Rust リソースの生存数が開始時に戻るかを繰り返し確認する。
- テキスト・数値・I/O では、単独サロゲート、不正 UTF-8、チャンク境界、NaN と ±0、浮動小数の丸め、バッファの別名、部分読み書き、例外取得時のスタックを試す。
- リンクでは、単体 core、通常 Component、SharedComponent の互換な組み合わせを実行する。旧成果物、ABI 不一致、ランタイムの二重同梱、JAR 越しの GC 参照、複数インスタンス間の可変状態の分離も確認する。現行 shared linker は core の関数 import のみ受け付けるため、memory や例外タグの共有を導入する際には対応を追加し、従来形式の試験も残す。[shared linker](../src/wasm/shared.rs)

**採用基準。** 最適化単位で、① 対応範囲の互換試験が通る、② 狙った費用（コピー、割り当て、境界呼び出しなど）が設計どおり減る、③ 代表アプリの時間・メモリ・配布サイズの差が計測のばらつき込みで説明できる、の三点を確認する。小入力と大入力で結果が逆転する場合は、根拠のある切替条件を残す。改善が特定用途に限られる規則は選択可能にし、汎用の規則は比較ビルドで個別に戻せる状態でデフォルト化する。

## 10. 現行コードから見つかった追加候補

追加の試作では、**Component の標準入出力、密な整数 `switch`、埋め込みリソースの部分読み出し**を優先する。いずれも既存の Java API を通して試せて、関数呼び出し回数、生成コードの大きさ、コピーしたバイト数という独立した指標がある。

### Component の標準入出力をまとめて渡す

現行の Component 出力では、Java の GC 配列と標準入出力アダプターの間で `ReadByte` または `WriteByte` を各バイトについて呼ぶ。4,096 バイトのチャンクを1回書くと、アダプター内の一時領域を埋めるだけで4,096回の core 関数呼び出しが発生する。WASI のストリームへの書き込みはその後にチャンク単位で行われる。単体 core 側には既にリニアメモリへ直接書く経路がある。[標準入出力の命令生成](../src/wasm/console.rs) · [Component アダプター](../src/wasm/console/adapter.rs)

まず標準入出力に限定し、Java 側 core とアダプターが受け渡し用の同じ memory を参照する構成を試す。GC 配列とその領域とのコピーを一つのループで行い、アダプターへはチャンクの位置と長さを渡す。第4節のアロケータ所有権に従い、読み書き完了まで領域を有効に保つ。共有 memory のリンク変更が大きければ、既存の関数 import を使って複数バイトを `i64` に詰めて渡す方式も比較できる。1・8・4,095・4,096・4,097 バイトと連続1 MiBで、アダプター呼び出し回数、WASI 呼び出し回数、時間を別々に測る。短い read、EOF、flush、`System.setOut` によるユーザーストリームへの交換も通す。既存のストリーム統合試験

### 整数 switch の分岐表と enum の走査

**✅ 型パターンの switch のリンクエラーを実装・比較済み**　[比較テスト](../tests/compare-type-switch-linkage.sh) で OpenJDK 21・25 の各 4 条件を確認した。通常クラスと二次元配列のパターンについて、型の欠落、親クラスの欠落、アクセス権の変更を switch 実行時の Java 例外として扱う。命令ごとに初回と再実行時の例外原因を区別する。

**✅ 型名付き列挙定数の switch を実装・比較済み** [依存先の差し替え比較](../tests/compare-enum-switch-evolution.sh) で OpenJDK 21・25 の各 6 条件を確認した。`case Color.RED` の列挙型が配備時に存在しない、アクセスできない、通常クラスに変わった、定数が削除された場合はそのラベルを不一致とする。ラベル位置を保ち、直前のガードを重複評価しない。列挙型が実装するインターフェイスが欠けた場合は、列挙値がそのラベルに到達した時点で NoClassDefFoundError を送出し、再試行時も ClassNotFoundException を原因として保持する。

**✅ 実装・比較済み** パターン switch で同じ型のラベルが連続する場合、`br_table` の再開位置を保ちながら型検査を共有する。失敗したガードは次のラベルから再開し、型が一致しなければまとめて飛ばす。アプリケーションの `Number.intValue` を呼び得る定数比較はまとめない。`bash tests/compare-runtime.sh --pattern-switch` で[ガードの順序と回数](../tests/fixtures/GuardRestartProbe.java)、128 個の分岐ブロックをまたぐ再開、レコード、enum を OpenJDK 21・25 と比較した。Java 25 のプレビュー版プリミティブパターンでも一致した。ガードを 140 個連続させた単独の検証用 JAR では Wasm が 143,985 バイトから 141,927 バイトに減少した。

現在の整数 `switch` は各ラベルを比較して開始位置を決め、文形式では各 arm の入口でも開始位置と照合する。次は実際に生成した基準値。公開メソッド `SwitchProbe.pick(int x)` の中に、連続する `case i: return v;` を並べ、`v` はソース生成時に `(73 * i + 19) % 131` を計算した整数リテラル、`default` は `return -1` とした。手元の `target/debug/javawc-cli compile` のデフォルト設定で単体 core を生成し、export に対応する Code セクションの関数本体長（ローカル宣言を含む）を読んだ。現行の switch 変換

| 連続ラベル数 | 関数本体 | core 全体 |
|---:|---:|---:|
| 4 | 302 B | 12,727 B |
| 32 | 1,437 B | 13,862 B |
| 128 | 5,520 B | 17,945 B |

密な整数・enum の定数ラベルは、値を正規化して Wasm の `br_table` から各 arm の本体に直接分岐する。疎な整数列では比較木、小さい集合では現行の比較列も残し、ラベル密度と成果物サイズから選ぶ。最初の対象は定数ラベルだけの `switch` とし、評価が観測されるパターンや guard をまたいで並べ替えない。最小・最大整数の共存、負値、抜け番、`default` の位置、fall-through、`yield` と `finally` を確認する。上表と同じ入力でサイズを再測定し、実行性能には先頭・末尾・不一致を混ぜた動的入力を使う。[JLS の switch](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.11)

enum には別の削減余地がある。現行の `E.values()` は毎回配列を生成し、`E.valueOf(name)` は宣言した名前を順に比較する。組み込みの `for (E e : E.values())` で配列が外に出ない場合は、初期化済み定数を宣言順にたどる。大きい enum の `valueOf` はビルド時に名前の索引を作り、未知の入力は内容比較して判定する。返却配列を保持・変更する呼び出しには毎回独立した配列を返す。定数固有のサブクラス、null、不明名、初期化中の呼び出しを比較試験に含める。enum の命令生成

### JAR リソースの読み出し量を、利用した範囲に合わせる

現行の標準ローダーは `open` 時に passive data segment からリソース全体の GC 配列を作り、`ByteArrayInputStream` で包む。このため1 MiB のリソースを100回開いて先頭1バイトだけ読む場合も、現行の命令どおりなら、オープン時に配列化する本文の合計は100 MiBになる。リソースのオープンと命令生成

ビルド時に各資源のセグメント、開始位置、長さを確定させる。内部ストリームには資源番号、現在位置、mark を持たせ、`read(byte[], off, len)` のたびに必要な範囲だけ転送する。GC の `array.init_data` はセグメント番号を命令に埋め込むため、資源ごとの分岐と、複数資源を一つのセグメントにまとめてオフセットを引く方式を比較する。`read()` のたびに1バイト配列を作る費用は小さな読みだめで抑える。Java に返す可変配列は呼び出しごとに独立させ、同じ資源を同時に開いても位置と mark は独立させる。

現行のストリームは `ByteArrayInputStream` のサブクラスなので、キャスト、`getClass()`、利用者提供の基底クラスのコンストラクタや実装も観測され得る。初版は組み込みストリームの対象操作だけが使われるとビルド時に証明できる箇所から始める。先頭1バイト、途中まで読んで close、mark/reset、全件 `readAllBytes()`、二重オープンを比較し、少量読みの割り当てと全件読みのスループットの両方を記録する。同梱ストリーム · 既存の JAR リソース試験

### 型情報とメモリの使い方

| 追加候補 | 適用範囲と実装 | 採否を決める試験 |
|---|---|---|
| 定数で指定されたリフレクション | 現行の `Class.forName` の内部検索はコンパイル済みのクラス名ごとに比較コードを出す。名前・定義元・検索ローダーが確定した呼び出しではミラーを直接取得し、その呼び出しに必要なローダーキャッシュ更新と初期化を行う。`Array.newInstance(int.class, n)` のように要素型と次元数が判明する場合も通常の配列割り当てに変換できる。 | 定数名と実行時名、カスタムローダーの副作用、モジュール検索の不一致、`initialize=false`、配列名で要素クラスが未初期化のままになるケース、負の長さを照合。クラス数を増やして検索時間・生成コード量を測る。クラス検索 · Java 側のローダー処理 · [Java Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html) |
| 完了済みのクラス初期化チェックの省略 | 現行コードでは static メソッドの入口や static フィールドアクセスから初期化関数を呼ぶ。同じクラスの初期化完了がすべての流入経路で保証された区間では後続チェックを省く。ループの初回がゼロ件のときにも最初の active use の時点を守る。 | 初期化中の再帰ではチェックから正常に戻っても初期化が完了していない場合がある。初版はその経路と例外ハンドラを除外し、初回の初期化例外・後続利用時のエラーを比較する。ホットループ内の呼び出し数と時間を測る。初期化状態の管理 · [JLS の初期化手順](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2) |
| 局所的な長方形の多次元配列 | `new int[rows][cols]` は現在、外側と各行を再帰的に確保する。行の長さが一定で、行の参照が漏れず、交換・null 代入・同一性観測もない数値処理では、単一のデータ配列と寸法に変換する。 | 各次元式の評価順、負の長さ、0行、0列、各添字の独立した境界検査を保つ。要素数の積が単一配列に収まらない場合は元の表現を選ぶ。正方形と縦長の行列で GC 配列数・ピークメモリ・走査時間を比較する。多次元配列の割り当て |
| Wasm の一時ローカルの再利用 | [ローカルの割り当て](../src/wasm/bytecode/lower/local_slots.rs)で未読の保存を省き、同じ Wasm 型で寿命が重ならない直線区間に適用。第52節に測定結果を記載した。 | 分岐をまたぐ再利用や早期クリアには、例外・finally・ループの戻り辺・ラムダ捕捉・モニター解放・`Reference.reachabilityFence` まで含めた解析が必要。 |

### 設定ファイル、Servlet、コンパイラ自体への適用

| 追加候補 | 最初の実験 | 互換性と測定 |
|---|---|---|
| 同梱 `.properties` の事前解析 | 第53節の方式で、既存の `Properties.load` と同じパーサーをビルド時に使う。利用方法に応じて定数、読み取り専用の表、順序付きのキー・値の列を選ぶ。 | `load(InputStream)` と `load(Reader)` の文字解釈、エスケープ、継続行、重複キー、既存の値、不正入力までの部分更新を照合する。独自のストリーム・サブクラスには一般経路を使う。元のバイト列も公開される場合は索引との二重保持をサイズに計上する。[Java Properties](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html) |
| Servlet 動的登録後のルート・フィルター索引 | 同梱ランタイムは、context 初期化で確定した Servlet の URL マッピングを索引化する。次は `addFilter` を含むフィルターマッピングを対象にする。初期化中に設定を照会する API は、その時点までの登録を参照する。 | 複数マッピングの追加で一つでも競合した場合に部分更新が起きないこと、filter の順と一度だけの実行、`ASYNC/ERROR` 再ディスパッチ、起動に失敗した場合を確認。静的ルートのみ・動的登録混在の2条件で起動時間と各リクエストの探索回数を測る。ServletDeployment |
| セッション ID の検索と失効処理 | 現行の `open` は失効検査でリストを走査し、ID 検索でも走査する。ID 索引と期限順のヒープを分け、期限の来たセッションだけを調べる。アクセス・タイムアウト変更・ID 回転・無効化では対応する索引も更新する。 | 単調時計を使い、期限なしの設定、listener が別のセッションを無効化する再入、通知順・例外処理と二重通知を検証する。期限更新で古い索引項目が増え続けないよう、生存項目数も測る。1万セッションのうち失効が0件、少数、一斉の各場合で走査数と p95 を比較する。ServletSessions |
| ソース解析の反復走査とトークン複製 | prelude の `needs`・`defines` が同じ単位のトークン・宣言を繰り返し走査している。コンパイル単位ごとに使用記号・構文種別・宣言の索引を一度作る。字句解析では各トークンに保持する文字列の総量を測り、共有ソース上の範囲や識別子のインターンと比較する。 | 通常単位と compact unit の検索範囲、型の同名定義、Unicode エスケープ変換後の文字列と元ソース上の診断位置、公開パーサーの所有権を維持する。小さい CLI、複数ソースの Servlet、OpenJDK ソース入力で、キャッシュが空のときの走査回数・時間・ピーク RSS を測る。prelude · 字句解析 |
| プロファイルに基づくビルド時最適化（PGO） | 計測用ビルドで呼び出し箇所別の受信型・分岐頻度・バッファ長を集計する。次のビルドで頻出する具象型の高速経路、インライン化する箇所、小入力用ループの切替を選ぶ。観測されなかった型や入力にも一般経路を残す。 | プロファイルにはソース・ランタイム ABI の識別子を含め、不一致なら静的な方針に戻す。訓練用入力、別の入力、分布が逆転する入力で速度・本体サイズを比較する。計測コードを除いた配布物での改善を採用条件にする。既存の動的ディスパッチ |

**既存工程への組み込み。** 段階0で上記の switch 本体サイズ、標準入出力のアダプター呼び出し数、リソースのオープン時割り当てを基準値に加える。段階1では密な switch と標準入出力のバルク転送を独立に比較する。別名・生存区間の解析が必要な多次元配列とローカル再利用は段階2以降、動的登録後の索引とセッション失効は段階4の Servlet 負荷試験で判断する。PGO は静的な判断の結果に改善余地が残った箇所から試す。

## 11. 大きな本文と繰り返し計算のコストを減らす

配布サイズを重視する CLI では同じ文字列のハッシュの再計算、大きなファイルを受け取る Servlet では multipart の全件バッファリングを先に試す。前者は小さな Java プログラムで生成物の差を再現できる。後者はアップロードを一時ファイルに切り替えても残るヒープ使用量を直接減らせる。

### 同じ文字列のハッシュ計算を一度にする

現行の組み込み `String.hashCode()` は、呼び出し箇所ごとに UTF-16 コード単位を走査するループを出力する。同じ引数を繰り返し使うと、長い文字列を何度も読むうえ、同じ計算のコードが各所に入る。そこで `public static int run(String s)` から N 個のハッシュ値の和を返す2通りのソースを、手元の `target/debug/javawc-cli compile` のデフォルト設定で単体 core にコンパイルした。表は Code セクションの当該関数本体のバイト数で、ローカル宣言を含む。String メソッドの命令生成 · ハッシュのループ

| ソースの書き方 | N = 1 | N = 4 | N = 16 |
|---|---:|---:|---:|
| 加算する各項を `s.hashCode()` と書く | 205 B | 503 B | 1,691 B |
| 冒頭で `int h = s.hashCode();` とし、各項を `h` と書く | 221 B | 231 B | 267 B |

段階2の解析では、組み込み `String` の同じ参照値について、最初に計算が成功した位置から後続の呼び出しまでが同じ経路上にある場合に値を再利用する。例えばループが0回なら、ループ内にあった最初の計算や null チェックを入口へ移さない。副作用のある `nextString()` を同じ文字列と仮定しない。離れたメソッド間では、ループ自体を共有する小さなランタイム関数も比較する。反復が1回、短いキーの大量検索、長いキーの反復検索を分け、コード量と定常時間を評価する。この方式なら全 `String` にキャッシュ用フィールドを加える費用も発生しない。[Java String.hashCode](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#hashCode())

### multipart を受信しながら一時ファイルへ送る

バイナリ WAR の Wasmtime ホストは、本文のフレームを受信しながらパート境界を探す。境界を照合する末尾だけを次のフレームに持ち越す。閾値を超えると保存済みのデータをホストの一時ファイルに移し、以降のデータを順に書き込む。正常終了や解析エラーでパートの一時ファイルを解放する。総量とパートごとのサイズを検査し、同じリクエストで取得し直した `Part` は同一オブジェクトを返す。[ストリーム解析と退避](../src/runtime_cli/binary_servlet/multipart/form.rs)

**✅ 混在するマルチパートのピーク RSS を測定済み。** [測定スクリプト](../tests/measure-multipart.sh) は同一の Java 25 向け WAR で 64 B、指定サイズ、8 KiB、指定サイズ、64 B の順に5個のファイルを受信する。各回ともパート数、合計サイズ、再取得時の同一性を確認した。Linux の開発版で AOT キャッシュを予熱し、毎回サーバーを起動して小さいリクエストを1件処理した後、本計測を行った。サーバーだけの `VmHWM` の3回の中央値は次のとおり。

| 指定サイズ（各2個） | 8 KiB 超で一時ファイルへ退避 | 64 MiB までメモリに保持 |
| --- | ---: | ---: |
| 1 MiB | 117,020 KiB | 118,288 KiB |
| 16 MiB | 117,556 KiB | 150,524 KiB |

16 MiB の条件では退避によりピーク RSS が 32,968 KiB 減った。数値にはサーバーの起動と予熱を含む。ファイルを読み直す処理や並行アップロードは含めていない。

### 用途を限定して試せる候補

| 対象 | ビルド時または同梱ランタイムで行う変更 | 判断材料 |
|---|---|---|
| HTTP クライアントの破棄・バイト列受信 | 応答の各チャンクは現行の `ResponseBody.drain` で 8 KiB 配列、`wrap → slice → asReadOnlyBuffer` の3個のビュー、1要素のリストを経由する。正確な具象型が組み込み `discarding()` と分かる経路は、再利用可能な領域へ読み捨てられる。`ofByteArray()` は受信済みチャンクを内部でまとめ、返却時に一度だけ連結する方式を比較する。 | 任意の subscriber や consumer は渡されたバッファを保持できる。専用経路は受信者とラッパーの挙動を特定できた組み合わせに限る。破棄時も本文を最後まで消費し、途中 EOF・タイムアウト・キャンセル・エラー通知を保つ。空、短いチャンクの連続、大容量で割り当て数とピークを比較する。応答の配信 · 組み込み subscriber · ByteBuffer のビュー |
| HTTP URI の部分文字列 | 現行 `URI` は構築時に scheme・authority・path などを `substring` で切り出し、元の文字列も保持する。検証は構築時に完了させ、各部分の開始・終了位置を記録する。ゲスト内部の比較やポート番号の読み取りは範囲のまま行い、Java の getter で必要になった部分だけ文字列にする。 | 例外発生のタイミング、空と欠落、IPv6、percent escape、raw 値とデコード値、同じ getter の再取得を比較する。小さな返却文字列だけが長く生存する場合は、その文字列のために長い URI 全体を保持しない。短い URI、長い query、リダイレクト列でコピーしたコード単位と保持量を測る。URI の実装 · [Java URI](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/net/URI.html) |
| 可変長引数の固定個数呼び出し | 現行の varargs 展開は余分な引数を `array.new_fixed` で配列化し、Java 配列として包む。例えば内部の `sum(int... xs)` が添字と長さしか使わず、常に3値を渡す呼び出し箇所なら、3個のスカラーを取る関数に変換できる。元の公開シグネチャは通常の呼び出しから利用できる。 | オーバーロード解決後に選択し、引数評価順と例外を保持する。明示的に渡した配列・null 配列、配列の外部保存、未知の override は一般経路にする。0・1・3・多数の引数で、節約した割り当てと特殊化で増えたコードを比較する。引数の配列化 · [JLS の引数評価](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.4.2) |
| コンパイラの型階層照会 | `subtype(child, parent)` はクラスの祖先と実装インターフェースを再帰的にたどる。菱形の継承では別経路から同じ祖先を調べ得る。階層確定後にクラス ID の組ごとの結果を保存し、既定メソッド探索で使う owner の順序も再利用する。 | 型引数の代入や可視性に依存する「呼び出す実装」の決定は、単なる親子関係のキャッシュと分ける。ローカル・匿名クラスの関係が確定する前の結果を残さない。浅い階層と複数の interface を共有する階層で、照会回数・キャッシュメモリ・ビルド時間を比較する。階層と既定メソッドの探索 |
| コンストラクタ委譲の検証 | 現行は各コンストラクタを起点に `this(...)` の委譲先をたどり直す。各頂点の委譲先は高々一つなので、訪問中・検査済みを区別し、検査の終わった経路を何度もたどる作業を省ける。 | 長さ N の単一鎖でたどる辺の回数を二次から線形にできる。自己委譲、複数コンストラクタの循環、循環へ流入するだけの頂点、正常な鎖を試し、循環に属する宣言をエラー位置として返す。短い一般的なクラスで管理領域の費用も測る。[現在の循環検査](../src/wasm/mod.rs) |

## 12. 標準クラスの初回割り当てと Wasm の重複を減らす

短命な CLI のメモリには数値ラッパーのキャッシュ、固定テーブルを含む SDK の配布サイズにはプリミティブ配列の初期化を優先する。どちらも全プログラムの別名解析を待たず、同梱クラスやコンパイラで閉じた変更として比較できる。

### 小さい数値の boxing キャッシュを必要になった値から作る

現行のバイナリコンパイラの `boxing::factory` は、最初の範囲内の `valueOf` で参照配列を作り、使ったスロットだけを埋める。`Byte`、`Short`、`Integer`、`Long` は各256枠、`Character` は128枠、`Boolean` は2枠を持つ。範囲外の整数・文字と `Float`、`Double` にはインスタンスの生成命令を出す。第41節では、値しか使わない箇所でキャッシュの参照やオブジェクトの生成自体を省く。[現行の boxing 実装](../src/wasm/bytecode/boxing.rs)

ビルド時に利用する値が数個の定数に限られる場合は、ランタイム側の値ごとの共有グローバルも候補になる。明示的な `new` は独立した参照を保ち、boxing と `valueOf` は同じキャッシュを参照する。共有 JAR では定義元クラスごとにキャッシュを一つにする。並行した初回利用でも同じ参照を返せることを検証する。[JLS の boxing 規則](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html#jls-5.1.7) · [Integer.valueOf](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Integer.html#valueOf(int))

比較入力を「比較だけ」「同じ1値を繰り返し boxing」「範囲内の全値を反復」の三つにする。初回の生成数、初回呼び出し時間、初期化済み状態のスループットを測れば、遅延生成で増えるスロット検査の費用も分かる。

### 定数のプリミティブ配列に初期値データを使う

現在 `new byte[]{…}` は全要素の値を順番に Wasm スタックに積み、`array.new_fixed` で配列を生成する。固定の変換表を返すメソッドを作り、手元の `target/debug/javawc-cli compile` のデフォルト設定で単体 core を生成した。表は `public static byte[] make()` の関数本体長で、ローカル宣言を含む。入力には 0～127、−128～−1 を繰り返す整数リテラルを並べた。配列初期化の命令生成

| 要素数 | 現行の関数本体 | 初期値そのもののバイト数 |
|---:|---:|---:|
| 16 | 52 B | 16 B |
| 256 | 661 B | 256 B |
| 1,024 | 2,581 B | 1,024 B |

全要素が安全に定数評価できる大きな配列では、初期値を passive data segment に同梱し、呼び出しごとに `array.new_data` で新しい可変配列を作る。これにより、同内容の初期値データを複数箇所で共有しつつ、一方の配列への書き込みを他方から隔離できる。リソース読み出しには既に同命令の生成例がある。全要素が同じなら、長さと初期値だけを持つ `array.new`、全ゼロなら `array.new_default` も比較する。浮動小数の −0.0 は全ビットゼロと区別する。既存の array.new_data · [Java の配列初期化](https://docs.oracle.com/javase/specs/jls/se25/html/jls-10.html#jls-10.6)

小さい整数は命令の即値として短く符号化できるため、ビルド時に命令列とデータ方式の符号化サイズを見積もる。上表の右列は生データ長なので、採否は命令・データセクションの増分を含む**モジュール全体**と、反復生成時の時間で決める。副作用のある要素式は元の順で評価し、空配列・負数・同内容の配列を2回生成して片方だけ書き換えるケースを試験する。

### 型判定、関数型、ファイルアクセスの追加候補

| 対象 | 現行の挙動と試す変更 | 完了条件 |
|---|---|---|
| `instanceof` の重複した型テスト | interface への型判定は、それを実装する各クラスに `ref.test` を生成して結果の OR を取る。`Base implements Mark` のテストが物理的な WasmGC サブタイプを覆う場合、`Child extends Base` を一つずつ再検査する必要はない。生成時に祖先のテストで覆われる候補を除く。 | `hit(Object x) { return x instanceof Mark; }` を単体 core にすると、空の子クラス数が0・8・32で本体は **120・168・313 B**。同じ入力で関数本体と型テスト数を再計測する。別系統の実装、null、ラムダ、配列のマーカー interface、共有 JAR 境界でも結果が一致することを確認する。interface 型判定 |
| 同一の Wasm 関数型を共有する | 現行は Java メソッドごとに Wasm の関数型を1件出力する。`public static int fN(int x) { return x; }` を64個持つクラスは、同じ `(i32) → i32` に**64個の異なる型インデックス**を使用した。Type セクションのペイロードは1メソッド時の29 Bに対して344 B。生成器で引数列・結果列が等しい関数型に一つのインデックスを割り当てる。 | 関数 index と型 index の対応を明示し、import、dispatcher、例外タグからの参照も検証する。参照型は heap 型と null 許容性まで含めて照合する。Java の overload、各関数の本体・export、GC の再帰型グループはそれぞれの意味を保つ。既存の core・Component・SharedComponent を検証し、型セクションと最終サイズを比較する。[型と関数の出力](../src/wasm/mod.rs) · [共有リンク](../src/wasm/shared.rs) |
| ファイル操作での WASI マウント名の再利用 | `WasiFilePaths.findMount` は各候補の名前をバイト単位で取り出し、UTF-8 デコードと正規化を繰り返す。preopen の集合と順序がインスタンス内で固定される構成では、ゲスト側のマウント名と照合用の情報を初回に作る。実行時のマウント設定を同じ Wasm で使い分けられる。 | カレントディレクトリに依存する相対名、最長一致、同順位の優先順を保持する。寿命の短い列挙結果のハンドルは、解放後に整数値だけを再利用しない。ファイルの存在・権限は各操作で WASI に確認する。1・8・64マウントで多数の小ファイルを開き、名前取得回数・一時配列数・時間を測る。別インスタンスに異なるマウントを渡す試験も通す。マウント検索 · ファイル操作の利用箇所 · preopen の統合試験 |

## 13. 寿命を証明できる Java オブジェクトの GC 割り当てをなくす

第6節の局所オブジェクトの分解を、コレクションや特定の標準クラスに限定せず、Java の `new` ごとに適用する。優先するのは**フィールドを Wasm のスカラー値で表し、オブジェクト自体の領域を確保せずに済むケース**。実行時の長さに応じた格納領域が要る場合は、寿命が確定した一時領域を第二の選択肢にする。HotSpot のエスケープ解析とスカラー置換にも同じ考え方がある。javawc では変換をビルド時に決定し、生成した Wasm で確認できる。[OpenJDK のエスケープ解析とスカラー置換](https://cr.openjdk.org/~cslucas/escape-analysis/EscapeAnalysis.html)

### 最初の実験で何が消えるか

```java
static final class Pair {
    final int x, y;
    Pair(int x, int y) { this.x = x; this.y = y; }
}

public static int objects(int n) {
    int sum = 0;
    for (int i = 0; i < n; i++) {
        Pair p = new Pair(i, i + 1);
        sum += p.x + p.y;
    }
    return sum;
}
```

この例の利用者は `p.x` と `p.y` の読み出しだけで、コンストラクタの効果も2フィールドへの代入だけである。`int x = i, y = i + 1;` を生成すれば、各反復の結果を保持するのに `Pair` のヘッダー・フィールド領域・GC 参照が要らなくなる。

同じクラスに上記のメソッドと手書きスカラー版を置き、現行の `javawc-cli compile` で単体 core にした。Binaryen の `wasm-dis` で前者にはループ内の `Pair` 用 `struct.new_default` とコンストラクタ呼び出し、後者にはそのどちらもないことを確認した。生成 Wasm を `wasm-shell` で実行すると、両方とも入力 0・1・1,000 に対して 0・1・1,000,000 を返した。一方、この成果物では**両方のメソッド入口**にトレースフレーム用 `struct.new` がある。今回確認できたのはこの一時オブジェクトの割り当てを省けること。オブジェクト生成 · メソッド入口 · トレースフレーム

**✅ [2個の int フィールドをローカル変数に置換](../src/wasm/bytecode/lower/scalar_pair.rs)** 通常の検証と呼び出し先の解決後に、Object 直下の final クラスで、コンストラクターが Object の初期化と2個の final int への引数の代入だけを行う形を認識する。元の位置でクラス初期化と整数の引数評価を行い、代入先と引数を対応付けて Wasm の i32 ローカルに置く。メソッド全体で同じ Java ローカルの参照を調べ、作成と同じ基本ブロック内での直接のフィールド読み取りだけを許す。参照の公開、別名、同期、副作用のあるコンストラクター、finalizer、例外ハンドラー、分割配布、動的定義クラスなどは対象外。解析量を制限するため、生成箇所が16個を超えるメソッドは除外する。省略した割り当てのメモリ不足は再現しない。

**✅ 参照型・幅の違う値と getter への拡張。** 同じ条件で `int`、`long`、`float`、`double`、オブジェクトと配列の参照を組み合わせた2フィールドも扱う。参照の読み取り後に不要な一時ルートを消す。実体化する経路がなく使わないフィールドの引数は、評価後に直ちに破棄し、一時ローカルを確保しない。final クラスの引数なし getter は、本体がフィールドを直接読み取って返すだけで同期を伴わない場合にプリミティブ値の読み取りに置換する。[Java 比較](../tests/fixtures/ScalarPairProbe.java) では参照の同一性、配列変更、NaN、同期や副作用の保持を検証する。[局所計測](../tests/measure-lowering.sh) の Java 25 向け開発ビルドでは、参照の組が 120.91 → 30.17 ns/回、getter 経由が 199.23 → 20.43 ns/回。後者の Wasm は 85 B 増加した。異なる時点のビルドを比べた参考値で、アプリ全体の高速化率は未測定。

[ScalarPairProbe](../tests/fixtures/ScalarPairProbe.java) でフィールドの宣言順、同じ値の複数回の読み出し、初期化順、除算例外、外部へ公開した参照の同一性、コンストラクターの副作用を OpenJDK 8・11・17・21・25 と照合した。Java 25 向け Wasm を逆アセンブルし、集計ループの `struct.new_default` と `struct.get` が消え、外部へ公開する処理には割り当てが残ることを確認した。`JAVAWC_MEASURE_CASES=scalar-pair` で2万回生成して加算する例はデバッグ版で中央値122.2→11.38 ns/回、検算値はともに−1,094,967,296。比較したビルドの Wasm 全体は247,260→247,337 B で、サイズ削減は確認していない。

### 生成箇所ごとに選ぶ表現

| Java での利用 | 生成する表現 | 適用条件 |
|---|---|---|
| 上例の値オブジェクト、範囲を持つ短命なカーソル、長さと添字が固定の小配列 | プリミティブフィールド・要素を Wasm local またはオペランドスタック上の値に置く。更新は対応する値への代入にする。 | 同一インスタンスへの別名をすべて追えること。`q = p; q.x = 3` の後の `p.x` も同じ値を読む。ループの次の反復まで前の値が生きる場合は別の値として扱う。 |
| private な補助メソッドで作り、呼び出し元が中身だけ使う戻り値 | 呼び出し側へインライン化するか、内部シグネチャで複数のスカラーを返す。短い同期呼び出しに渡すだけなら、解析済みの callee にスカラーを渡せる。 | 呼び出しから戻ること自体は GC を要求しない。公開 export、未解析の override や native binding に渡る経路は Java 参照の ABI を維持する。 |
| 数値変換やエンコーダーの作業用 `byte[n]`・`int[n]` | 必要サイズを検査してから、インスタンス専用のリニアメモリ上の一時領域に確保する。呼び出し開始時の位置を保存し、終了時にそこまで戻す。 | 初版はプリミティブのみ。ゼロ初期化、負の長さ、サイズ積の桁あふれ、各添字の境界検査を保つ。再帰・再入では呼び出しごとの領域を分ける。正常終了・早期 return・Java 例外の全経路で、最後の `finally` による利用が済んでから領域を戻す。canonical ABI 用の既存アリーナとは所有権を分ける。[一時メモリ](../src/wasm/memory.rs) · 後始末のコード生成 |
| 通常は内部で消費し、特定の分岐でだけ外部に公開する値 | 第52節の部分エスケープ解析で、公開や参照比較に必要な分岐でだけ WasmGC オブジェクトを生成し、最新のフィールド値を格納する。 | 全別名を一つの実体へ結び、コンストラクタの副作用を元の位置で一度だけ実行する。証明できない場合は元の GC 表現を使う。 |

**GC 参照を含む場合もフィールド単位で考える。** たとえば一時的な `Pair<String, int[]>` 相当のクラスでは、外側のラッパーを消し、内側の文字列・配列の参照は型付き Wasm local で GC が追跡できる。リニアメモリに GC 参照のアドレスを書き込む設計にはしない。Servlet の非同期処理、保管されるラムダ、セッション、static フィールドへ渡る値は、メソッドやリクエストの終了後にも使われ得る。キャプチャの実装

### 採用の順序と判定

1. **最初は単一メソッドのスカラー置換。** 第2節の型付き解析で、生成元、別名、フィールドの読み書き、呼び出し先、例外辺を記録する。プリミティブだけを持つクラスと解析可能なコンストラクタから始める。コンストラクタが `this` を外部に登録する、未知のメソッドを呼ぶ、参照同一性・同期・リフレクション・弱参照や finalization の挙動が外部から観測される、のいずれかを処理できなければ GC 表現を選ぶ。初期化式の副作用・クラス初期化・例外の位置は元の順序を保つ。
2. **次にメソッドをまたぐ値と一時配列。** 呼び出し先が「引数を読むだけ」「参照を返す」「外部に保存する」のどれかを要約する。実行時長の一時配列は、ループ全体で確保を積み増さず、最後の利用後に領域を再利用する。領域不足時の処理、解放済み領域の再利用、再入、Java 例外を通してから対象を拡大する。
3. **割り当て数とピークメモリを別々に判定する。** 現行版・自動変換版・手書きスカラー版を同じエンジンで比較する。上例では同じ結果を返し、`Pair` 用のループ内割り当てがゼロになることを最初の合格条件にする。コンストラクタや例外経路の呼び出し先も点検し、残るトレース用割り当ては別計上する。リニアメモリ方式ではコール深度を変え、GC ヒープの生存量、ページ数の高水位、RSS、処理時間を併記する。領域を戻しても増えた Wasm ページはそのまま再利用されるため、GC の割り当て数だけで省メモリを判断しない。

この変換は、残りの Java プログラムが WasmGC を使う状態で導入できる。将来、数値計算だけの core モジュールを GC 非対応のエンジンにも配布する場合は、初期化・例外・トレース・import を含む依存先まで調べ、未使用の GC 型と命令を取り除いた成果物を Wasm GC 機能無効の validator で検証する。

### ビルド時に回収位置を決め、実行時に作業領域を返す

長さが入力で決まる `byte[]` でも、すべての参照の最後の利用をコンパイラが特定できれば、その直後から同じ領域を再利用できる。WasmGC の配列を個別に `free` する命令はない。そこで、対象の `new` を最初からランタイム所有の一時領域への確保に変え、アプリには確保・返却の呼び出しを生成する。GC 配列のローカル参照を `null` にする方法では、最後の強参照が消えても実際の回収時期は GC が決める。[WebAssembly の命令仕様](https://webassembly.github.io/spec/core/syntax/instructions.html)

**作業配列を使い回した AOT 実験。** 入力の長さで作った配列の偶数または奇数の位置だけに書き、末尾から全要素を読んで整数を返す Java メソッドを使った。呼び出すたびに書く側の偶奇が入れ替わるため、前回の値が残れば結果が変わる。現行の `javawc-cli compile` が生成した Wasm のこの配列だけを手作業で置き換えた。別に AOT コンパイルしたランタイムが一時領域を貸し出し、その範囲をゼロ初期化する。アプリが正常に戻る直前と、Java 例外を捕捉して同じ例外を再送出する直前に、ランタイムへ開始位置を返す。[現行の配列生成](../src/wasm/bytecode/lower.rs) · [Java 配列生成の評価順と初期値](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.10.2)

| 8 KiB の配列を順に4,096回使う1回の実行 | 現行の GC 配列 | 明示的に返す一時領域 |
| --- | ---: | ---: |
| 対象の GC 配列の生成数 | 4,096個（要素の累計32 MiB） | 0個 |
| ランタイムの一時領域の使用 | なし | 確保・返却各4,096回、同時使用の最大8 KiB |
| GC 完了回数（初期 GC ヒープ 1 MiB） | 65回 | 0回 |
| GC 完了回数（初期 GC ヒープ 16 MiB） | 4回 | 0回 |

Wasmtime 51.0.1 の copying collector を使い、各条件を新しい Store で実行し、呼び出し中のコレクターの完了ログを数えた。結果は両版とも OpenJDK 25.0.2 と同じ `-268435456`。別の13条件には、長さゼロ、負の長さ、確保後の範囲外アクセス、一時領域に収まらず元の GC 経路を使う長さを含めた。各呼び出し後に領域の使用位置が開始値に戻り、例外直後の再利用でも結果が一致した。試作ランタイムのリニアメモリは64 KiBの固定1ページで、表の8 KiBは実際に同時使用した配列部分を示す。RSS、GC 停止時間、Java アプリ全体の処理時間は未測定である。[計数に使ったコレクター](../third_party/wasmtime/src/runtime/vm/gc/enabled/copying.rs)

**自動変換では、生成箇所ごとに次の順で回収位置を決める。**

1. **全別名の最後の利用を経路ごとに求める。** ローカル代入、引数、返り値、分岐の合流、ループの戻り辺、例外ハンドラー、`finally` 内の読み出しまで追う。例えば `b = a` の後に `a` の使用が終わっても、`b` を読む経路では領域を保つ。確保に成功したすべての出口で最後の利用後にちょうど1回返し、確保前の失敗では返さないことを制御フロー上で検証する。
2. **寿命に合う回収方法を選ぶ。** 呼び出しやループ反復の中に寿命が入れ子で収まる配列は、開始位置まで巻き戻す。先に確保した A が後の B より早く不要になる場合、B も使い終わるまでは A の位置へ巻き戻せない。A が大きく早期再利用に価値があれば、ランタイムが個別に貸し出すブロックに置き、A の最後の利用でそのブロックだけ返す。複数のノードが相互参照しても、外部参照が残らず寿命が揃う場合は第15節の領域一括返却を使える。
3. **初版は同期・非公開のプリミティブ配列から始める。** 未解析の呼び出し、static フィールド、Servlet の非同期処理などに参照が渡る箇所は GC 表現を使う。弱参照、Cleaner、finalization、`reachabilityFence`、参照同一性を観測する経路も対象から外す。再帰や再入では呼び出しごとに開始位置を保存し、並行に動く実行単位には独立した領域を用意する。サイズと容量を検査し、一時領域が足りなければ元の Java 配列の確保・失敗経路を通す。[Reference.reachabilityFence](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/Reference.html#reachabilityFence(java.lang.Object))
4. **実アプリでの採用条件を測る。** まず既知の作業配列1箇所で自動変換し、通常完了・早期 return・例外・再入・容量不足で元の結果と照合する。配列サイズと同時実行数を変え、GC の回数・停止時間、要求の p95、ピーク RSS、リニアメモリの高水位、AOT サイズを比較する。高水位には返却後も保持するページを含め、短い配列ではゼロ初期化とモジュール間の貸し出し・返却にかかる時間も数える。

**✅ 個別返却と一括返却の比較** [計測スクリプト](../tests/measure-regions.sh) は [貸し出し側](../tests/fixtures/regions/runtime.wat) と [利用側](../tests/fixtures/regions/workload.wat) を別々の Wasm に変換し、[Wasmtime の計測用プログラム](../examples/measure_regions.rs) でリンクする。同じ長さの作業配列 64 個を最後まで使う場合と、偶数番の 32 個を途中で読み終えて直ちに新しい配列に置き換える場合を比較した。個別返却は空きブロックを連結し、一括返却は最後に確保位置を戻す。両者とも貸し出し時に全範囲をゼロ初期化する。これは回収方式を選ぶための手書きの実験で、自動変換のヒープ・RSS は第52節で測定した。

| 配列長と使い方 | 作業領域の最大値（一括 → 個別） | 保持ページ（一括 → 個別） | 1 周の時間（一括 → 個別） |
| --- | ---: | ---: | ---: |
| 64 B、全て保持 | 4 → 4 KiB | 1 → 1 | 1,485 → 1,524 ns |
| 64 B、半数を置換 | 6 → 4 KiB | 1 → 1 | 2,126 → 2,207 ns |
| 8 KiB、全て保持 | 512 → 512 KiB | 9 → 9 | 3,748 → 4,073 ns |
| 8 KiB、半数を置換 | 768 → 512 KiB | 13 → 9 | 6,405 → 6,100 ns |

Linux、Wasmtime 51.0.1、CPU 1 個。各方式を交互に新しい Store で 9 回測定し、3 組の中央値の中央を示した。各回は 128 周の予熱後に 128 周実行し、先頭と末尾のゼロ初期値、計算結果、最大確保位置、返却後のページ数を検査した。保持ページにはオフセット表 256 B を含む。全ての寿命が揃うときは一括返却が短い。個別返却の優先候補は、途中で終了する寿命を証明でき、再利用により保持ページも減る大きな作業領域とする。

## 14. データの使われ方から GC 割り当てを減らす

寿命に加えて「値がいつ最後に読まれるか」「書き込み先が既にあるか」「新しい参照を区別できるか」も解析する。特に効果を見込みやすいのは、長さが実行時に決まる配列でも、同時に必要な要素数はビルド時に決まるケース。

### 隣接する値の集計では中間配列を消せる

次のコードは全件分の配列を作るが、集計が使うのは常に隣り合う2要素だけである。

```java
int[] a = new int[n];
for (int i = 0; i < n; i++) {
    seed = 31 * seed + 7;
    a[i] = seed;
}
int total = 0;
for (int i = 1; i < n; i++) total += a[i - 1] ^ a[i];
return total;
```

生成と集計を一つのループにまとめると、生成した `seed` と直前の値で同じ和を計算できる。作業配列の要素領域は `4 × n` バイトからゼロになり、追加で生存する値は `int` 一つで済む。4,096要素なら論理上の要素領域は16 KiB。要素を一度ずつ生成し、もとの順序で集計するため、符号付き整数の桁あふれを含めて結果を保てる。現在のループ変換 · 配列の割り当て

現行の `javawc-cli compile` で元の版と手書きの「直前値だけ持つ」版を単体 core にコンパイルした。`wasm-dis` で当該メソッド本体を調べると、前者は `array.new_default` が1か所、後者は配列生成命令が0か所だった。長さ 0・1・2・31・4,096 の各入力で、両版の結果を JVM と生成 Wasm 上で照合した。長さ4,096、初期値 `Integer.MAX_VALUE` の結果はどちらも `-508727319`。負の長さでは手書き版も元の位置で `NegativeArraySizeException` を発生させ、両版で捕捉できた。これは変換可能性の確認で、自動最適化後の実行時間・ピークメモリは未測定。

最初の変換対象は、外部へ出ないプリミティブ配列を単一ループが順に埋め、直後のループが同じ順に一定幅で読む形に絞る。生成・集計が副作用のない整数演算で、添字の妥当性が証明できる場合から始める。例えば生成の後半で例外 A、集計の冒頭で例外 B が起こり得る場合、元のプログラムは A が先だが、ループをまとめると B が先になり得る。このケースは一般経路に残す。さらに広げるなら、直近 K 個の利用は固定幅バッファ、任意の過去要素の参照は元の配列を選ぶ。

### コピーと繰り返し生成を省ける三つの変換

| 対象 | どの割り当てが消えるか | 適用を見送る境界と検証 |
|---|---|---|
| 戻り値を既存の出力バッファへ直ちにコピーする処理 | 例として private な `pack(v)` が4バイト配列を返し、呼び出し側が即座に `System.arraycopy` で送信バッファへコピーする場合、内部用の `packInto(v, dst, offset)` を生成できる。最終バッファへ直接書けば、中間配列と4バイトの再コピーが両方消える。 | 初版はプリミティブ配列で、書き込み範囲・入出力の非重複・出力中に失敗しないことが確定する箇所とする。元は `pack` が完了するまで宛先は変化しない。途中の例外で部分書き込みが見えるケース、null や短い宛先の検査を前倒しして副作用の順を変えるケースを比較する。既存 arraycopy |
| 防御的コピーの直後に1要素だけ読む処理 | 同梱 `InetAddress.getAddress()` は毎回内部配列を clone する。具象型と呼び先が確定し、利用が `getAddress()[0]` だけなら、内部配列から1要素を読むコードにできる。逆に `getByAddress(new byte[]{…})` のように呼び出し側に別名が残らない経路では、コンストラクタのコピーを消して入力配列の所有権を引き継げる場合がある。 | 公開 API が返す配列を呼び出し側が保存・変更する場合や、渡した元配列を後で変更する場合には、配列ごとの変更が独立に見える表現を保つ。IPv4、IPv6、IPv4-mapped IPv6 の変換、範囲外添字、未知の override を試験する。一般の `clone()` では、コピーを取ってから読むまでに元配列を変える呼び出しがあれば、その間の書き換えも追う。同梱 InetAddress · 配列 clone の生成 |
| キャプチャのないラムダを何度も返す処理 | `() -> 42` のように入力も `this` も捕捉しないラムダは、外部へ返しても評価箇所ごとにインスタンスを共有できる。現行の `closure_object` は捕捉数ゼロでも毎回 `struct.new_default` を生成する。初回だけ生成し、2回目以降は共有参照を返すことで、外部へ出るケースでも反復割り当てを消せる。 | Java はラムダ評価時に既存インスタンスを返すことを認めており、その参照同一性は規定していない。既存プログラムへの影響を確認するため、`==`・同期・identity hash が観測される箇所は初版の対象外とする。初期化順序を維持し、共有単位を式・対象型・定義クラスローダーに限定する。束縛済み `obj::method` は受信者と生成時の null 検査を伴うので別扱いとする。クロージャの生成 · [JLS のラムダ評価](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.27.4) |

導入時は、まず同梱 `InetAddress` の1要素読みのように呼び先・消費箇所が一つずつの例で、割り当て削減とコピーの独立性を試験する。ループ融合は第13節の別名解析に添字の依存関係と例外順序の検査を加えた後に適用する。評価では対象配列の割り当て数・コピーした要素数・ピーク生存量を記録し、例外用オブジェクト等のランタイム経費と区別する。

## 15. 長く生きる値と循環参照の表現を選ぶ

### 循環グラフを入力配列の添字でたどる

`int[] links` の要素が次のノードの添字を表すとする。Java では、この入力から `Node[]` と要素数分の `Node { int id; Node next; }` を作り、`slots[i].next = slots[links[i]]` と結線できる。ノードがメソッド内でしか使われず、リンクも入力も走査中に変わらなければ、次の二つは同じ経路をたどる。

| 操作 | ノードを生成する版 | 入力配列を再利用する版 |
|---|---|---|
| 開始位置 | `p = slots[0]` | `i = 0` |
| 現在の値を使う | `sum = 31 * sum + p.id` | `sum = 31 * sum + i` |
| 次へ進む | `p = p.next` | `i = links[i]` |

重要なのは**走査前の結線にも意味がある**点である。例えば `links = {0, 2}` は先頭が自己ループで、2番目の辺は範囲外。元の版は一歩も走査しなくても結線時に失敗する。添字版でも全辺を同じ順に検査する。入力が有効と既に証明できる場合だけ、この事前走査を消せる。別スレッドや途中のコールバックが入力を書き換え得る場合には、元の結線が作ったスナップショットを保つ。

手書きの両版を現行のコンパイラで単体 core にし、空・自己ループ・3頂点の循環・複数の辺が同じ頂点を指すグラフ・到達しない不正な辺を含む計8条件を、JVM と生成 Wasm で照合した。3頂点を100歩たどると両版とも `-1796781569`、不正な辺では両版とも `ArrayIndexOutOfBoundsException` を捕捉した。空入力は走査前に返す。正常な非空入力では、ノード版が作る N 個の `Node` と1個の `Node[]` を添字版では一つも作らずに済む。Wasm 逆アセンブルでも添字版のメソッド本体には配列生成命令がない。入力配列、トレース記録、異常時の例外は別途必要である。

### 入力配列をそのまま利用できない場合

| 証明できる性質 | 変換案 | 採否を決める条件 |
|---|---|---|
| サイズが実行時に決まり、ある処理の終了時に全ノードがまとめて不要になる | パーサーの構文木や親への逆参照を持つノード列を、一時領域のレコードと領域内の添字で表す。構築中のリンク変更や循環も表現でき、終了時は領域を一括で戻せる。 | 初版は整数と領域内の辺に限定し、null を実在する添字と区別する。個別ノードの外部流出、他領域からの長寿命参照、非同期処理への引き渡しがあれば適用を見送る。Java 参照を含む拡張では型付きの GC スロットを別に確保し、最後の利用後にクリアする。深い再帰・例外・途中失敗・最大容量を測る。 |
| 一時バッファの所有者が呼び出しやキューを経て一つに決まる | 例えば private なデコーダーが作った数値バッファを内部キューへ渡し、単一の消費者が処理するなら、Rust 側のバッファの所有権を移せる。キュー内にある間も内容のコピーや Java 配列の生成を省ける。 | 生産者の全別名の最終利用、キュー操作の成功・失敗時の所有者、取り消し・破棄時の解放を証明する。投入に失敗した後の再試行、二重投入、消費前キャンセルを試す。所有者や最後の利用が一意に決まらない公開キューは一般経路に残す。 |
| 配列の元と clone が両方公開されるが、書き込み頻度は低い | コピーオンライトを候補にする。Java 配列の同一性を持つラッパーを2個作り、要素領域を共有する。どちらかへの最初の書き込みでその側の領域を複製する。初版は大きなプリミティブ配列で比較する。 | 現行 `clone_array` は即時に領域を確保してコピーする。新方式は全書き込み経路を制御できる閉じた成果物に限る。添字代入・反射・`arraycopy`・バッファビュー・native 経由の書き込みで、その配列の最新領域に到達する必要がある。ラッパーの `==`、連続 clone、元とコピーへの交互更新、重なる範囲のコピーを試す。容量上限による確保失敗を再現する構成では、元の clone の位置で複製用の容量を予約するか、即時コピーを選ぶ。書き込みが多い場合は即時コピーと比較する。現行の clone · 配列の配置 · [Java 配列の clone](https://docs.oracle.com/javase/specs/jls/se25/html/jls-10.html#jls-10.7) |
| フィールドへの格納後、その値も到達可能性も観測されない | 寿命が長い所有者の private フィールドを配置から外す。大きな作業配列への参照なら、所有者が生き続けても配列を回収できる。右辺の生成まで消せるかは別に判定する。 | 右辺の呼び出し・初期化・例外と受信者の null 検査を元の順に保つ。継承先、反射、シリアライズ、native、volatile、弱参照・Cleaner・到達可能性を保つ契約まで利用を確認する。効果は割り当て件数に加え、所有者を保持した状態での生存バイトで測る。[Reference.reachabilityFence](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/Reference.html#reachabilityFence(java.lang.Object)) |
| private な定数配列を、既知の比較処理だけが読む | 同梱 `TrailerFields.RESTRICTED` は HTTP trailer に使えない ASCII 名を列挙し、`allowed` が照合する。この使い方なら文字データとオフセットをビルド時に持ち、入力文字列と直接比較できる。比較のためだけの Java の `String[]` が起動時に不要になる。 | `static final` だけでは要素は不変にならない。全書き込みと公開先を確認し、他の static 初期化の実行順と失敗は維持する。空・未知・非 ASCII・既知の名前を試し、他でも使う intern 済み文字列は削減量に数えない。TrailerFields · [クラス初期化の条件](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.1) |

**大きくて疎な配列。** 閉じた処理が使う `byte[1 << 24]` で、入力に応じて少数の区間だけを書き換える場合は、論理長を保持し、最初の非ゼロ書き込み時に該当ページだけを確保する方式もある。未確保ページの読み出しはゼロを返す。添字の検査はページ参照の前に行う。連続領域を要求する native 呼び出しや公開ビューがある場合は適用を見送り、割り当て上限を保証する構成では生成時に論理サイズ分の予算を確保できることを条件にする。触れたページの割合とアクセスの局所性を変えて、表のメモリと間接参照を含む損益分岐点を測る。配列アクセス

**実行時に選ぶキャプチャ付きラムダ。** 例えば `flag ? x -> x + k : x -> x - k` を private な集計にだけ渡す場合、関数の候補は2個、捕捉値はどちらも整数 `k` 一つと分かる。内部の呼び出しに選択タグと `k` を渡し、集計ループの入口で加算版か減算版を選べる。ラムダの選択条件と捕捉値は元の位置で一度だけ評価する。型変換、参照同一性、シリアライズ、集計後に残るコールバックがあれば通常のクロージャを選ぶ。両方の分岐と符号の異なる `k` で検証し、ループの複製によるコードサイズも測る。ラムダの生成

## 16. ランタイム自身が通常経路で作るオブジェクトを減らす

**メソッド入口のトレースフレームを省く。** 現行の `enter_trace` が対象にするメソッドでは、入口で親フレームを指す `struct.new` を実行する。`Throwable.fillInStackTrace` はその時点のフレームを別の列に写す。そこでまず、トレース取得も暗黙例外も起こらず、未知のコードを呼ばない整数演算の葉メソッドをビルド時に識別し、入口・行番号更新・出口の処理を一緒に取り除く。「例外を投げない」だけでは不十分で、呼び先が `new Throwable()` を作って保存するだけでも呼び元が見える。スタックの外部観測を許す構成も判定に含める。メソッド入口の条件 · フレーム生成とスナップショット

比較実験では `int bump(int x) { return x + 1; }` を1万回呼んだ。数値処理だけの成果物には元から `bump` のフレーム生成がなかった。同じクラスにトレースを取得する別メソッド `capture()` を含めた成果物では、`bump` 内のフレーム生成箇所にカウンタを置くと1万回だった。この成果物の `bump` 本体だけを数値処理版の生成コードと手作業で差し替えたところ、生成箇所は消え、カウンタは0、計算結果は両版とも1万になった。別に呼んだ `capture()` のトレース深さは両方とも1だった。これは割り当て回数の実測で、処理時間と RSS は未測定。

観測可能な呼び出し列では、実行中のメソッド ID と現在行をスレッドごとの再利用可能な数値スタックに push/pop し、取得時に必要な範囲だけを例外専用の不変領域へコピーする。クラスミラーは定義元を区別できる ID から復元するか、必要な型付き参照を保持する。入れ子の再入、例外の巻き戻し、`<clinit>`、ネイティブ行番号、取得後に別のフレームが同じスロットを再利用する場合を試験する。第13節の `Pair` 例では、処理本体と入口の割り当てを別々に検証できる。既存のスタックトレース試験

**捕捉先が決まる暗黙例外を分岐にする。** 例えば `try { return a / b; } catch (ArithmeticException e) { return 0; }` で、同梱の例外の構築効果が外部から見えず、ハンドラが `e` を使わなければ、ゼロ除算時に直接そのハンドラへ分岐できる。両オペランドの評価順を守り、通常の整数除算では `MIN_VALUE / -1` の結果を保つ。最初は同じメソッドの単一の演算と catch に限定する。例外の再送出、cause・suppressed・トレースの観測、ユーザー定義コンストラクタ、`finally` が完了の仕方を変える場合は通常の経路で照合する。失敗が多い入力で、例外オブジェクトの生成回数と捕捉結果を比較する。除算の生成 · 例外生成 · [整数除算の仕様](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.17.2)

**ロックの再入で同じ取得記録を使う。** ランタイムは保持中のオブジェクトごとに、所有スレッドと取得回数を一つの記録にまとめる。`A → B → A` と入れ子にして A を `wait` すると、A の記録を一時的に外し、タイマーが戻ったときに同じ記録を復元する。B の記録はそのまま保持する。次に、同時に保持するモニター数による検索コストと、記録に必要な領域を測る。スケジューラが待機中に別スレッドを実行できるようになった段階で、通知や割り込みによる復帰と再取得を検証する。取得記録 · [JLS の wait](https://docs.oracle.com/javase/specs/jls/se25/html/jls-17.html#jls-17.2.1)

**WASI ファイル記述子の管理表を GC の外に置く。** 現行のアダプターは open ごとに記述子 ID・リソース番号・位置を持つ GC ノードを作り、単方向リストを検索する。この3値は整数であり、リストのリンクはアダプター内部だけで使う。アダプターのリニアメモリに、開いている記述子だけを収める表を置ける。配置を変える際は内部ヘルパーの GC 参照をスロット番号へそろえて変換する。外部の ID は現行どおり単調に発行し、close 済み ID が別ファイルを指すことを防ぐ。ID 上限・表の拡張失敗・二重 close・位置更新に注目し、WASI リソースが一度だけ drop されること、繰り返し open/close しても表の容量が累積 open 数に比例しないことを確認する。[記述子の確保・検索・解放](../src/wasm/http/filesystem/descriptors.rs)

**CLI 起動時に使う引数だけを Java に変換する。** 現行の `Arguments::lower` は `String[]` の領域を作り、各引数のバイト列を一時配列にコピーしてデコードする。例えば `main(String[] args)` が `args.length` だけを読むプログラムなら、ランチャー専用の入口には引数の個数だけを渡せる。`args[0]` だけ使う場合は、必要な範囲とゼロ件時の例外を保って最初の文字列だけを作る。公開された Java メソッドを他から呼ぶ場合のシグネチャは維持する。ホストの取得失敗、UTF-8 の扱い、クラス初期化の副作用、Component の一時領域を戻すタイミングを確認し、参照を保存・変更するプログラムには独立した Java 配列を渡す。0件・1件・多数の長い引数で起動時の確保バイトを比較する。[引数の取得と Java 配列の構築](../src/wasm/launch.rs)

### 優先順位と見直しの基準

1. **最初はトレースフレームと防御的コピー。** 純粋な葉メソッドの大量呼び出しと `InetAddress.getAddress()[0]` に対し、生成元を特定して動的な割り当て件数を数える。入力・例外の差分試験と、対象の割り当てがゼロになることを最初の合格条件にする。
2. **次は要素数に比例する領域。** 第14節の隣接集計と第15節のノード走査で、手書き版を自動変換の比較対象にする。入力サイズと呼び出し回数を独立に増やし、GC ヒープ、リニアメモリの高水位、RSS、実行時間を比較する。コピーオンライトは clone 後に書く割合も変え、余分な分岐と遅延コピーを含めて判断する。
3. **残る割り当てを由来別に説明する。** 逆アセンブルの `struct.new*`・`array.new*` を、Java の生成式、コンパイラが挿入する配列・文字列・クロージャ、例外・同期・トレース、起動・メタデータ、WASI 境界へ対応付ける。呼び先や Rust アロケータ、ホスト側へ移った確保も計上する。公開された可変オブジェクトの参照グラフについて、最後の利用・所有者・まとめて解放できる範囲のいずれも証明できなければ、WasmGC に寿命管理を委ねる。新たな実負荷で未分類の生成元や支配的な保持経路が見つかった時点で、次の具体案を追加する。

今回、`src/` で Wasm の構造体・配列の生成命令を直接記述する Rust ソースは25ファイルあった。文字列・boxing・enum・リソース・リフレクションには第5〜7節、第10〜12節に既存案がある。第14〜16節は、その棚卸しで残った中間データ、閉じた参照グラフ、ランタイム内部の記録、起動引数を扱う。同梱 Java 側の `new` は同じ生成コードを経由するため、どの SDK メソッドが実負荷で何回確保したかはソース位置付きの動的計測で補う。

## 17. 既に読み込んだデータを使い、I/O の作業配列を減らす

次の3件は同梱 Java ライブラリの実装だけで試せる。比較では対象メソッドを一時パッケージに置き、既存版と手書きの変更版を JVM 上で実行した。表の数値は対象箇所を通った回数と配列の要素領域で、ヘッダーや GC 回数を含まない。

| 入力と操作 | 既存版 | 変更版 |
|---|---|---|
| `BufferedReader.readLine()` で `"abc\n"` を4,096行読む。読み込みバッファは8,192文字 | 行ごとの `char[64]` を4,096回生成 | 2回。読み込みバッファ内で完結した残り4,094行は、その範囲から直接返却文字列を生成 |
| URL エンコードされたフォームで1文字の名前と値を100組デコードする | UTF-8 用の `ByteArrayBuffer` を200回生成。各初期配列は1,024バイト | 中間バイトバッファは0個。デコードに必要な状態と出力用の文字領域を使用 |
| 残り8,192バイトの同梱 `ByteArrayInputStream` で `readAllBytes()` を呼ぶ | 返却分を含む3配列、計32,768バイト | 返却する1配列、8,192バイト |

**行読み取り。** 読み込み済みの区間に CR または LF が見つかれば、その場で次の読み取り位置を記録し、`new String(buffer, start, length)` で独立した文字列を返せる。試作では未充填時、区間をまたぐ行、直前の CR に続く LF を処理中の場合は既存経路を使った。容量1・2・3・7・64で改行・非 ASCII・単独サロゲートを混ぜ、`read()` とも交互に呼ぶ計400ケースで、同梱版・変更版・JDK の読み取り結果が一致した。適用は具象型を確定できる呼び出しから始め、サブクラスが上書きした `read()` の副作用、閉じた後の例外、EOF の状態を維持する。同梱 BufferedReader · [Java の readLine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/BufferedReader.html#readLine())

**フォームのデコード。** 現行は名前と値のそれぞれについて、パーセントエスケープをほどいたバイトをバッファにため、ちょうどの長さに複製し、UTF-8 として再度読む。試作ではエスケープを1個処理するごとに既存の `Utf8.Decoder` へ渡した。`RETRY` では置換文字を出し、同じ復号済みバイトをもう一度渡す。固定11件と乱数3,000件で、文字列または例外の型・メッセージが一致した。`+` と `%2B`、補助文字、途中で途切れた UTF-8、不正なエスケープを含む。初版は UTF-8 の経路だけに適用し、名前と値の追加順や既に処理した組の扱いを保つ。フォーム処理 · UTF-8 デコーダー · 作業バッファ

**配列を元にする入力ストリーム。** 現行の汎用 `readNBytes` は8,192バイトをちょうど埋めると、EOF を知る前に容量を16,384バイトへ拡張し、最後に8,192バイトへ詰め直す。元配列・現在位置・終端が分かる具象型なら `min(要求長, count - pos)` の独立した配列に一度コピーして位置を進められる。区間付きコンストラクタ、残量の前後の要求長、続く1バイト読み、reset、返却配列の変更を比較した。一般の入力ストリームでは `available()` を残りの全長とみなせず、サブクラスの読み取り処理も観測され得るため、専用経路の対象型を限定する。同梱 InputStream の生成 · ByteArrayInputStream の位置管理

同じ調査で、割り当て件数と長時間の保持量に別々の対策を取れる箇所も見つかった。

| 対象 | 追加候補と判定 |
|---|---|
| 空の Servlet 属性、空のレスポンス | `ServletAttributes` は生成時に2本の参照配列、`ServletResponseBody` が持つ `ByteArrayBuffer` は初期状態で1 KiBを確保する。最初の有効な書き込みまで本体配列を遅延し、空の読取・削除・flush をその状態のまま処理する。最初の拡張と失敗後の再試行、空でも必要なヘッダー送信・commit、公開したスナップショットの独立性を比較する。属性 · レスポンス本文 |
| 長い1行の後に短い行が続く HTTP 購読 | `LineSubscriber.emitLine` は長さを0に戻し、拡張済みの文字配列を購読中は保持する。長い行がまれな場合は、返却文字列が独立した後、短い行が一定回数続いた時点で作業配列を縮める。一度だけ極端に長い入力と長短が交互の入力で、購読中の保持量と再拡張の回数を比べる。LineSubscriber |
| イベントの購読者がいない Servlet | 要求の開始時に `ServletRequestEvent` を作り、終了時に同じイベントを渡している。登録が確定した時点でリスナー種別ごとの有無を記録すれば、対象がゼロのデプロイでは、イベントと2回の走査を省ける。動的登録が許される期間は状態を更新する。購読者がいるときはイベント同一性、初期化順・逆順の破棄、途中例外後の通知を既存試験で照合する。要求の開始と終了 · リスナー |

## 18. 配列に書く回数とリニアメモリの高水位を減らす

### 実行時に決まる同じ値で配列を初期化する

`int[] a = new int[n]; for (int i = 0; i < n; i++) a[i] = v;` を対象にする。配列そのものを返す場合でも、初期化が終わるまで別のコードから観測されず、`v` が評価済みの整数なら、WasmGC の `array.new` に値と長さを渡せる。第12節の定数データ方式と異なり、`n` も `v` も実行時に与えられる。Java 配列のラッパー、長さ検査、呼び出しごとの独立性を維持する。配列生成 · [Wasm の配列命令](https://webassembly.github.io/spec/core/exec/instructions.html)

現行コンパイラの生成 Wasm では、このメソッド本体に `array.new_default`、ループ、`array.set` が各1か所ある。手書きの変更版では生成を `array.new` 一つにし、ループと要素への明示的な書き込みを消した。生成 Wasm を実行し、長さが負・0・1・4,096の場合、負の初期値、和の桁あふれ、2回の呼び出しで得た配列の一方だけを更新する場合を照合した。4,096要素では生成コード上の4,096回の代入が消える。要素領域の容量は同じで、エンジン内部で初期値を書く費用は残る。要素ごとに `next()` や `new Node()` を評価するループと、途中結果が別名から読めるループは元の処理を維持する。

### Canonical ABI の最後の確保をその場で拡張する

**✅ 実装済み** `cabi_realloc` は旧領域の終端が現在のカーソルに一致し、新しいアラインメントにも適合する場合、先頭アドレスを維持して末尾だけ伸ばす。新しい終端の桁あふれと `memory.grow` の成功を確認してからカーソルを更新する。間に別の確保がある場合は従来の移動が必要になる。[アロケータ](../src/wasm/memory.rs) · [ランチャーからの出力](../src/wasm/launch.rs) · [Canonical ABI](https://github.com/WebAssembly/component-model/blob/main/design/mvp/CanonicalABI.md)

コンパクトソース `void main(String[] args) {}` から生成した Component の core を取り出して計測した。アラインメント8で 4 → 8 → 16 → 32 → 60 KiB と同じ領域を伸ばした結果は次のとおり。両方とも最初に書いたバイトを保持した。間に別の領域を確保してから最初の領域を90,000バイトへ拡張するケースでも、双方の内容を保持した。

| 同じ入力での結果 | 変更前の生成 Wasm | 末尾拡張の試作版 |
|---|---:|---:|
| `memory.copy` で移したバイト数 | 61,440 | 0 |
| 最終の `memory.size`（1ページ64 KiB） | 2 | 1 |

生成したアロケータの単体試験でも、上記の連続拡張でアドレスが変わらず1ページに収まることを確認した。別の確保を挟む場合、アラインメントの変更、ページをまたぐ拡張、桁あふれ後のカーソルも検査する。実アプリでの効果は同一領域の拡張頻度に依存する。

### 生成した値が外へ出ても使える配置の工夫

| 対象 | 表現と適用条件 |
|---|---|
| 全書き込みの値域が分かる内部 `int[]` | 例えば要素値がすべて `x & 255` なら、初期値0を含めて8ビットで表せる。Wasm の packed 配列とゼロ拡張ロードを使うと、100万要素の論理領域は4,000,000バイトから1,000,000バイトになる。演算自体は Java の32ビットのまま行う。別名経由の代入・`arraycopy`・反射・native を含めて全書き込みを証明できることが条件。公開する場合は Java の `int[]` としての型・同一性を保てる ABI に限る。負値が入る表では符号拡張、番兵、境界値も試す。[現行の packed 配列の型定義](../src/wasm/mod.rs) |
| 生成後に公開する小さな不変オブジェクト | フィールドに引数を代入するだけの解析済みコンストラクタでは、初期値を並べて `struct.new` を発行し、`struct.new_default` とコンストラクタ内の個別ストアをまとめられる。オブジェクト1個と同一性は残る。第13節のスカラー置換を適用できない返却オブジェクトにも使える。スーパークラス初期化、引数評価、初期化子、例外、構築途中の `this` の公開・仮想呼び出し、割り当て失敗の順を確認する。初版は定義元が既知で初期化に観測可能な副作用がないクラスに限る。コンストラクタの生成 · [JLS のインスタンス生成順](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.4) |

## 19. コンパイラの一時メモリと配布 Wasm のデータ量を減らす

**✅ Unicode エスケープの位置表を圧縮した。** [字句解析の入力変換](../src/java/compiler/input.rs) は UTF-16 の変換前後で位置がずれる境界だけを記録する。CRLF は1文字にまとめ、不正なエスケープの直前の終端と直後の開始位置を区別する。境界が8か所を超えると32コード単位ごとに索引を作る。

64ビット環境で1,048,576コード単位の中央に `\u0061` を1個含む入力では、位置表の確保量が16 MiB から96 B になった。変換後の文字列は集計に含めない。変換のない入力では位置表を確保しない。改行、サロゲート、不正なエスケープを混ぜた3万入力で旧実装と照合した。CRLF やエスケープの多い入力で位置を頻繁に問い合わせる場合は検索時間が増えることがある。[JLS の Unicode エスケープ](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.3)

**名前が違っても内容が同じリソース。** 異なる4パスに同一の16 KiBを収めたソース JAR を現行 CLI でコンパイルすると、生成 core は105,174バイトで、同じペイロードが4回現れた。ビルド時に長さとハッシュで候補を集め、バイト列の完全一致を確認して一つの passive data segment にまとめれば、この例では本文49,152バイトの重複を省ける。各パスのリソース ID とローダーの検索順は維持し、ID から格納セグメントへの対応を生成する。ストリームの位置や返却配列の変更は各 open で独立させる。空ファイル・同じ長さで内容が違うファイル・同じ内容の異なる URL も試す。49,152は本文だけの見積もりで、索引や命令を含む最終削減量は実装後に測る。[data segment の出力](../src/wasm/mod.rs) · ID からの配列生成

**実行時の文字列を、ビルド時に分かる名前集合と照合する。** 現行の文字列 `switch` は定数ごとに文字列比較を生成し、`ClassLookup.findCompiled` も組み込んだクラスごとに比較を生成する。入力文字列が実行時に来る場合でも、候補が多ければ長さと識別に使える UTF-16 コード単位で分岐し、残った候補だけ完全一致を確認できる。既にハッシュを使う構成では同じハッシュの候補だけを比較する案も計測する。少数候補、同一接頭辞が長い名前、Java ハッシュが衝突する `"Aa"` と `"BB"`、未知の名前を含める。`switch` の null・ガードの順序、クラス検索のローダーの可視性と初期化を維持し、データ表のサイズと先頭・末尾・不一致の所要時間を測る。文字列 switch · クラス名の照合

**採用順。** 単独で差分検証できる `BufferedReader` と配列元ストリームを先行させる。次に UTF-8 フォーム処理と一様な配列初期化を、既存経路との切替を設けて比較する。ABI の末尾拡張、字句解析の位置表、リソース共有は、それぞれ再確保の頻度、ソース中のエスケープ密度、配布入力の実際の重複率を測って優先付けする。今回の調査は、前節までの Java オブジェクト生成に加え、同梱ライブラリ内の短命配列・保持容量、ゲストのリニアメモリの再確保、ビルド時だけの一時表、配布物に残るバイト列までを対象とした。

## 20. ヘッドレス AWT の描画を既存ライブラリへ渡す

**過去の性能比較では `TYPE_INT_ARGB_PRE` 画像同士の `AlphaComposite.SrcOver` 合成を対象とした。** Rust ホストから Pixman を呼ぶ試作では、javawc の出力をネイティブコードに AOT コンパイルした状態でも、画素単位の Java ループより短時間で同じ画像を得られた。Java 側の `BufferedImage`・`Graphics2D` を入口とし、画像形式、合成規則、変換、クリップ、画素の所有元を確認した後、画像全体または矩形ごとにライブラリを呼ぶ。[Pixman](https://www.pixman.org/) · [Java の AlphaComposite](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/AlphaComposite.html)

### AOT 済みの Java ループと Pixman の比較

x86-64 Linux で、javawc が生成した core を Wasmtime 51 の `Engine::precompile_module`（Cranelift の `Speed`）でコンパイルし、その成果物をロードした。比較元は WasmGC の2本の `int[]` を走査する Java の画素ループ。比較先は生成 Wasm から画像1枚につき1回、native binding 経由で Rust ホストの Pixman 0.42.2 を呼ぶ経路。入力と宛先はどちらも異なる32ビットの乗算済みアルファ画像で、拡縮・変形・マスクは使っていない。

| 画像サイズ | AOT 済み Java ループ | AOT 済み Wasm → Rust → Pixman | 全画素の照合 |
|---|---:|---:|---|
| 32 × 32 | 10.61 µs | 4.05 µs | 1回後と400回後に一致 |
| 1,024 × 768 | 9,348 µs | 326 µs | 1回後と12回後に一致 |

表は1回の合成時間。各経路を2組ウォームアップし、実行順を交互に入れ替えた7組の中央値を取った。Java 側は32ビットの乗算済み各成分に対し、宛先成分と `255 - 送信元アルファ` の積を255で丸めて割り、送信元成分を加えた。Pixman 側はホスト所有の連続画素領域と `PIXMAN_OP_OVER` を使う。ホスト呼び出しと Pixman 画像記述子の生成・破棄を計測に含め、画素領域の初期化・転送・比較は計測外とした。測定対象は合成だけで、AWT の公開 API 全体は今後実装する。

**開発時の正解データは OpenJDK から取る。** 別の比較では OpenJDK 25.0.2 のヘッドレス `Graphics2D.drawImage` と、同じ JVM から FFM で呼ぶ Pixman に、アルファが 0・1・127・128・254・255 と乱数値を含む同じ画像を渡した。両サイズとも1回の合成後に全画素が一致し、反復後の画像ハッシュも一致した。1,024 × 768 の中央値は JDK が1.251 ms、画素がネイティブ側にある Pixman が0.302 ms、毎回入力と宛先をネイティブへコピーして結果を戻す Pixman が0.619 ms。最後の値は JVM とネイティブ間の転送込みの測定で、WasmGC 配列をホストと同期する費用は本番の表現で別に測る。

### Java に公開する画素と、作業領域の所有者

- **内部で完結する画像。** デコード → 複数回の合成 → エンコードを一つの所有元で行う。ホスト配置ならゲストへはデプロイメント単位の画像ハンドル、矩形、合成規則を渡す。ゲスト配置なら、同じリニアメモリにリンクした処理へアドレス・長さ・stride を渡す。ビルド時に最後の利用が分かれば、整数ハンドルが指す画像もその位置で解放できる。公開後まで生きる画像には、ビューの寿命を含む所有者を設ける。
- **アプリが画素を直接触る画像。** `DataBufferInt.getData()` が返す可変配列や `getSubimage()` が共有する領域を通じた変更は、次の描画から見えなければならない。参照が外へ出る場合は Java 配列を正本とし、必要な操作では同期する。以後の書き込みをすべて捕捉できる場合にだけ変更矩形を転送する。親・子画像の stride、開始位置、重なりがある自己描画を試す。[BufferedImage](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/image/BufferedImage.html) · [DataBufferInt](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/image/DataBufferInt.html)
- **走査線で処理できるフィルター。** ヘッドレス JDK で RGB を反転しアルファを保つ変換を試した。独立した入力・出力なら、1,024 × 768 の全画面分の作業用 `int[]`（3 MiB）を1行分（4 KiB）にしても、ARGB・乗算済み ARGB・3バイト BGR の全画素が一致した。これは入出力画像を除いた一時領域の寸法である。同じ親画像上で出力を1行下にずらすと、前向き走査は次の入力行を上書きし、全画面コピー版と実際に異なる結果になった。重なる範囲では依存順序を確認して走査方向または一時領域を選ぶ。

### 描画機能別のライブラリ選択

| 機能 | 最初に比較する経路 | 採用のために比較する出力・費用 |
|---|---|---|
| 矩形・画像の合成、拡縮 | Rust 側で `skia-rs` のイメージシェーダーを使い、最近傍補間と反転を行う。 | 透明境界、未乗算との変換、補間の丸め、ソースと宛先の重なり。小さい矩形が多数ある負荷では、境界をまたぐ回数とコピー量も測る。[Pixman](https://www.pixman.org/) · [fast_image_resize](https://github.com/Cykooz/fast_image_resize) |
| `Graphics2D.fill/draw`、パス、ストローク | Rust ランタイムに組み込んだ `skia-rs` で図形と文字のアウトラインを CPU 上でラスタライズする。クリップや描画状態は Java 側で解決し、まとめられる連続操作は元の順序で渡す。 | winding rule、dash、join・cap、アフィン変換、アンチエイリアスとレンダリングヒント。Java の独自 `Paint`・`Composite`・`Stroke` のコールバックを観測できる場合は対応する Java 経路を通す。Skia 系と OpenJDK の画素一致は個別に判定する。[skia-rs](https://crates.io/crates/skia-rs) · [RenderingHints](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/RenderingHints.html) |
| フォントとテキスト | `unicode-bidi` と `icu_segmenter` で方向と境界を扱い、`harfrust` で字形と位置を決める。`skrifa` のアウトラインを図形と共通の描画処理に渡す。繰り返し描く字形のキャッシュにはバイト上限を設ける。 | 合字、結合文字、双方向テキスト、和文の代替フォント、`GlyphVector` の位置とメトリクス。書体・フォント版・サイズ・変換・ヒンティングをキャッシュキーに含め、フォールバックや Java のフォント選択はライブラリへの入力として明示する。[文字組みの比較](../tests/compare-font-layout.sh) |
| ImageIO の読み書き | `skia-rs-codec` を使い PNG・JPEG・BMP・WBMP を読み込み、JPEG の書き込みは `jpeg-encoder`、PNG・WBMP の書き込みは `skia-rs-codec` を使う。BMP は標準的な非圧縮形式の読み書きに Rust の専用処理を使う。GIF は `gif` で指定フレームを読み、単一フレームを書き出す。Java 11 以降の対象版では Rust 実装の TIFF 読み書きも提供する。現状は入力全体をバッファーに保持する。読み取り領域・縮小指定、出力画像形式、コーデックの行・パス構造に応じ、必要な行を最終画素領域へ書く。 | パレット、透明色、インターレース、色プロファイル、メタデータ、部分読み・中断時の通知を比較する。明示的に選んだ ImageIO provider の挙動を保つ。デコードだけでなく、描画して書き出すまでの時間とピークメモリを測る。[skia-rs-codec](https://crates.io/crates/skia-rs-codec) · [ImageReadParam](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/javax/imageio/ImageReadParam.html) |

### Wasm のネイティブ AOT を配布工程に含める

1. JAR・WAR のクラスファイルから WasmGC を生成し、配布先に合わせて Wasmtime の `precompile_module`／`precompile_component` を実行する。ホスト側の Pixman 等は対応 OS・CPU 用の Rust ホストとともに配布する。現行の Component ホストは起動時に `Component::new` を使っており、事前コンパイル成果物のロードを別途追加する。[Component ホスト](../src/runtime_cli/component_host.rs) · [Servlet ホスト](../src/runtime_cli/servlet_host.rs) · [Wasmtime の事前コンパイル](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html)
2. 成果物を元 Wasm のハッシュ、ターゲット、必要な CPU 機能、Wasmtime とエンジン設定、ランタイム ABI・ライブラリ版に対応付ける。配布元が生成・検証したネイティブ成果物をロードし、対象が合わない場合は適合する成果物を選ぶか元 Wasm から再生成する。WasmGC を使用する成果物には対応する GC 機能を設定する。[Wasmtime Engine](https://docs.wasmtime.dev/api/wasmtime/struct.Engine.html)
3. ビルド時間、配布サイズ、初回ロード、最初の1枚、定常時の p50/p95、ピーク RSS を分けて記録する。合成試作の core は16,255バイト、x86-64 向け AOT 成果物は299,664バイトだった。ここにはホスト側 Pixman の配布サイズを含まない。採用判定には描画のみ、読込 → 描画 → 書出し、各回 Java 配列を公開するケースを含め、Rust／ネイティブの画素領域もメモリ使用量に加算する。

## 21. SDK を拡張するときに適用できる追加候補

| 対象 | 追加する内部表現・処理 | 試験と適用の境界 |
|---|---|---|
| `BigDecimal` の短い十進数 | 非スケール値が収まる入力は符号付き64ビット整数と scale で処理し、演算時の桁あふれや大きな桁合わせでだけ Rust の多倍長表現へ移す。第50節で金額の合算と明細ごとの丸めを比較した。 | `1.0` と `1.00` の `equals` と `compareTo` の違い、ゼロの scale、丸めモード、境界をまたぐ加減乗算、非終端の除算を JDK と照合する。[Java BigDecimal](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/math/BigDecimal.html) |
| StAX で流す XML | `XMLStreamReader` の利用が `next()`、名前・属性の比較、部分テキストの消費に限られる場合、現在のイベント・名前空間のスタック・デコーダー状態を保ち、文書全体のノードは構築せずに処理できる。 | テキストのチャンク境界、名前空間の継承、空要素、設定された coalescing、エラー位置、返却文字列の寿命を試す。アプリが保持・変更する DOM オブジェクトは独立した寿命を維持する。[XMLStreamReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/stream/XMLStreamReader.html) |
| Java オブジェクトのシリアライズ | 通常の既知クラスでは、ワイヤ形式で連続するプリミティブのデータだけを固定バッファへまとめて書く。共有・循環のためのストリーム上のハンドル表は別に保ち、`reset()` で仕様どおり忘れる。 | `writeObject`・`writeReplace` 等のフック、同一参照の反復、自己参照、reset 前後を OpenJDK と相互に読み書きする。長いストリームでハンドルを任意のタイミングで忘れると同一性が変わる。[ObjectOutputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/ObjectOutputStream.html) |
| 深く連結した未完了の `CompletableFuture` | 同梱の `finish → listener.accept → target.complete` は段ごとに呼び出しがネストする。既知の内部処理は、まだ実行すべき listener を明示的な作業列に置き、完了を反復で伝播できる。スタック深度とフレーム記録を減らす。 | 分岐した後続処理の順序、コールバックからの再入、キャンセル、`afterCompletion`、例外のラップを維持する。コールバックがスタックを観測する経路を含め、短い鎖では追加管理の費用も測る。同梱 CompletableFuture |

この時点で、現行コードの生成箇所、同梱 SDK、Component 境界、ホスト描画、AOT 配布の各段階に対し、比較元・適用条件・測定項目がそろう。次の優先順位付けには、実アプリの描画操作の内訳、画素の所有元が切り替わる回数、割り当て元ごとの保持バイトを使う。

## 22. 基本演算と標準 API を追加 JAR なしで使えるようにする

以降の優先順位は、コマンドラインアプリやサーバーが共通して使う Java の基本機能を対象とし、**配布先ではネイティブ AOT 済み Wasm をロードする**前提で決める。最初に、正しいプログラムをコンパイルできる範囲を広げる。次に、AOT に渡る前なら分かる参照の同一性、配列の実型、割り当ての寿命を使って余分な仕事を除く。以下の試作は一時ディレクトリで行った。手書きの比較版と現行コンパイラを区別して記載する。

### 素の CLI で通る最小プログラムを基準にする

**✅ アーカイブ入力で19項目を比較済み** `bash tests/compare-runtime.sh --archive-basics` は [基本 API](../tests/fixtures/BasicArchiveProbe.java) と [浮動小数点剰余](../tests/fixtures/FloatingRemainderProbe.java) で OpenJDK 8・11・17・21・25 と一致した。時刻は前後の単調性を確認した。

以下はアーカイブ入力へ移行する前の測定記録。公開メソッドを一つずつ持つ Java ソース19件のうち OpenJDK 25.0.2 の `javac` では19件、当時のソース入力 CLI では8件がコンパイルできた。現在の CLI では JDK でコンパイルして JAR または WAR に収めたクラスファイルを入力する。

| 調べた式 | 当時の CLI の結果 | 優先する変更と互換性試験 |
|---|---|---|
| 拡張 for での `int[]` の和、配列の `clone`、`System.arraycopy`、整数除算、`long >>> int`、`String.equals`、`System.nanoTime()`、定数式の `double % double` | 8件成功 | 比較元として残す。配列コピー・文字列比較には下記の動的計数を足す。 |
| 引数同士の `float % float` と `double % double` | 2件とも演算子の変換で失敗 | 浮動小数点剰余のゲスト関数を到達時だけリンクする。定数式と実行時の値を同じ境界入力で検証する。 |
| `String.indexOf(int)`、`String.startsWith(String)` | 2件とも組み込み未対応 | UTF-16 の配列を直接検索・比較する。補助文字はサロゲートペアを検索して UTF-16 の添字を返す。範囲外のコードポイント、孤立サロゲート、空の接頭辞、null 引数も JDK と比較する。[String](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) |
| `Integer.parseInt(String)`、`Integer.divideUnsigned(int,int)` | 2件ともメソッドを解決できず | パース時は負側で累積して最小値も扱い、ASCII 数字を直接処理する。他の文字には Java の基数別の数字判定を使う。全角数字、符号だけ、空白、桁あふれを試す。符号なし除算はゼロ除算を Java 例外に変換してから Wasm の `i32.div_u` へ渡す。[Integer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Integer.html) |
| `new StringBuilder().append(int).length()`、`new ArrayList<Integer>()` の add/get、`new HashMap<Integer,Integer>()` の put/get | 3件とも使用する型を解決できず | CLI と Component に共通の同梱実装を用意する。その上で §3、§13 の変換を適用する。builder の別名からの更新、リストの null と添字例外、マップの null キー・衝突・上書き時の戻り値を、特殊化をオン・オフして照合する。 |
| `java.util.Arrays.binarySearch(int[],int)`、`java.util.Objects.requireNonNull(Object)` | 2件とも完全修飾の呼び出しを解決できず | 型とメソッドの宣言を同梱して名前解決から試す。配列の探索は空配列と挿入位置の符号化を試す。同値が複数ある場合は仕様の許す位置を受け入れる。null 検査は非 null なら受け取った参照を返し、null なら所定の例外を投げる。[Arrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html) · [Objects](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Objects.html) |

### 浮動小数点剰余をゲスト内で完結させる

**✅ frem・drem のゲスト関数を実装** [剰余の命令生成](../src/wasm/bytecode/link/remainder.rs) は型ごとに到達した場合だけ組み込む。有限数を整数の仮数と指数に分けて計算する。指数差が小さければ1回の整数剰余で計算し、大きければ除数の末尾のゼロを指数へ移してから、64ビットに収まる幅ずつ剰余を求める。符号付きゼロ、非正規化数、無限大、NaN、ゼロ除数を含む450組の結果をビット単位で照合し、疑似乱数20万組の結果を1,000反復ごとのハッシュで比較した。NaN は Java の標準ビット表現に正規化する。比較テストでは生成物に旧ホスト関数のインポートがないことも確認する。既存 Wasm の実行用に旧ホスト関数は残した。

Java 25 向け開発ビルドで `(i * 1.25 + 0.5) % divisor` を3万回ずつ7組、順番を逆にして2回測った。各先頭2組を除いた中央値は除数7.25で202→5.2 ns、除数 `0x1.2p-800` で240→31 ns。double のみを使う Wasm は117,156→117,522 B。

以前の定数評価器は浮動小数点の `%` を評価するが、実行時の命令選択は整数剰余に限られる。WASI SDK 33 の libm の `fmodf`、`fmod` を呼ぶ独立 Wasm を作成し、各精度で境界値13種の全169組と疑似乱数1,024組を実行した。**float、double ともに1,193件すべてで JDK と一致**した。NaN は Java の `floatToIntBits`／`doubleToLongBits` に合わせて正規化し、ゼロの符号はビットで比較した。無限大、非正規化数、最大有限値、ゼロ除数を含む。試作で確かめたのはゲスト関数の結果で、javawc の演算子への接続はこれから行う。定数評価 · 命令選択 · [JLS §15.17.3](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.17.3)

接続時は `(f32,f32) → f32` と `(f64,f64) → f64` の内部関数を使い、ボックス化やホスト呼び出しを省く。Rust の数学ライブラリを採用するときも同じ入力を通す。単純な `x - trunc(x/y)*y` は中間の商があふれる有限入力で破綻する。AOT ビルドでも Java の NaN・符号付きゼロの規則を維持し、到達する精度だけを含む成果物の増分サイズを記録する。

## 23. 文字列、配列、呼び出しで繰り返す仕事を減らす

**✅ 5項目を実装・比較済み** `bash tests/compare-runtime.sh --repeated-work` と `--array-update` を OpenJDK 8・11・17・21・25 と照合した。以下の表は変更前の処理と試作時の比較を示す。

- [String](../src/wasm/bytecode/standard.rs) は `equals` の参照一致と `concat` の空引数で早期に返す。[配列コピー](../src/wasm/bytecode/arrays/copy.rs) は実行時の型が代入可能なら一括転送する。[仮想呼び出し](../src/wasm/bytecode/link.rs) の `virtual_cases` は最寄りの祖先と同じ呼び先を省く。[比較テスト](../tests/fixtures/RepeatedWorkProbe.java) では null、別インスタンスの同値文字列、コピー失敗前の部分更新、オーバーライドを継承した孫クラスも確認した。
- [配列更新](../src/wasm/bytecode/lower.rs) は同じ基本ブロック内で `dup2` と配列読み出しに成功した組のスタック位置を追う。配列か添字を取り出したら証明を破棄し、後置演算で組ごと移動した場合に位置を補正する。書き戻しの null・境界検査だけを省き、参照型のストア検査は維持する。[比較テスト](../tests/fixtures/ArrayUpdateProbe.java) は右辺による配列・添字の変更、例外時の評価順、入れ子、long・double の後置演算を含む。Java 25 用の生成 Wasm で `array.len` が210→200か所、135,393→135,125 B。別の `return a[i]++` の反復テストでは同命令が1か所減り、119,260→119,235 B、開発ビルドの中央値は5.82→5.27 ns/回。各5万回の9組から最初の2組を除き、実行順を逆にして2回測った。

| 変更前の処理 | 比較版で確かめた差 | 実装時に守る条件 |
|---|---|---|
| 同じ `String` への `s.equals(s)` でも長さと UTF-16 の全要素を比較する | 長さ4,096の同一インスタンス1組で `array.get_u` の実行回数が **8,192回 → 0回**。別インスタンスで内容が等しい場合は両版とも8,192回。 | 解決済みの `String.equals(Object)` で、レシーバーと引数を Java の順で一度ずつ評価し、レシーバーの null 検査後に `ref.eq` を使う。null 同士でもメソッド呼び出しは例外。異種型・長さ不一致は既存経路を使う。文字列の命令生成 |
| `s.concat("")` は返す値が `s` でも新しい文字配列を確保する | 空引数を先に判定する比較版では文字配列の生成が **1回 → 0回**。JDK と両版で返却値が `s` と同一であることを確認。 | null のレシーバーと引数、引数式の副作用を保つ。非定数の `s + ""` には文字列連結式固有の同一性規則がある。別の候補として `new String(s)` は新しいラッパーの同一性を保ち、不変と証明した内部配列だけを共有する。`new String(char[])` は入力の事後変更から隔離する。[String](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) · [JLS §15.18.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1) |
| `System.arraycopy` は参照配列の実行時タグが異なると全要素を順に型検査する | 実型が `Child[] → Parent[]` の組にガードを加えた生成 Wasm では、4,096要素で個別の検査付きストア呼び出しが **4,096回 → 0回**。一括 `array.copy` で全要素をコピーする。逆向きで2要素目が不適合な例では、両版とも1要素目を残して例外。 | 実際のコピー元の要素型から先の要素型への代入可能性を証明する。宣言上は `Object[]` でも実体は `Child[]` の場合がある。プリミティブ配列の組み合わせ、長さ0、境界、重なり、null、多次元配列を含め、検査順と失敗前の書き込みを維持する。実装 · [System.arraycopy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#arraycopy(java.lang.Object,int,java.lang.Object,int,int)) |
| `return a[i]++` は1回の読み書きに、Wasm 上で null 検査・配列長取得・添字比較を各2か所生成する | 同じ配列参照と添字を保存し、読み出し時の成功を直後の書き戻しに利用する。評価順を観測するテストでは、null と長さ0の配列に対し、単純代入 `a[1]=rhs()` では RHS が各1回、複合代入 `a[1]+=rhs()` では各0回。JDK と現行 Wasm で一致。 | 同じチェック済みの配列・添字だけに証明を付ける。参照配列へのストアの型検査は別途必要。RHS が配列の別名を書き換えても、以前に読み取った左辺の値と配列参照を使い、他の例外や副作用を移動しない。式の命令生成 · [JLS §15.26](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26) |
| インターフェース呼び出しのディスパッチャーは同じ実装を継承する具象クラスにも個別に `ref.test` を生成する | 実装を持つ3クラスと、それらを継承する12クラスの例で、生成 Wasm の型テスト箇所が **15か所 → 3か所**。全具象レシーバーと null の16ケースで JDK・元 Wasm・変更版の結果が一致。 | 実装先が等しい部分木を親のテストにまとめ、オーバーライドした子のテストを親より前に残す。interface の default、bridge のキャスト、外部モジュールで増える型を含む場合は対象集合と既定経路を保持する。§12 の `instanceof` の簡約に加え、ここでは呼び先も一致する必要がある。仮想ディスパッチ |

文字列比較は AOT 後の時間も調べた。x86-64 Linux、Wasmtime 51、Cranelift `Speed` で同一モジュールを事前コンパイルしてロードし、4,096文字の同一インスタンスを4,096回比較した。計数用命令を外し、ウォームアップ3回後に順序を巡回した7回の中央値で、現行の **9.20 µs/比較 → 参照一致を先に調べる手書き版 2.79 µs/比較**だった。両版とも一致件数は4,096。メソッド呼び出し・ループを含む単一環境の値である。採用時は短い文字列、別インスタンス、共通接頭辞の長さ、参照一致率を変えて損益を測る。他の行の命令・検査・確保の回数は CPU 時間と分けて扱う。

## 24. Wasm の事前最適化とネイティブ AOT を基本の配布工程にする

**Java の意味を使う変換 → ゲスト Rust 関数のリンク → Wasm 全体の最適化 → 配布先用ネイティブ AOT** の順で評価する。Java の型・同一性・例外順を使う判断はフロントエンドに置く。一般的な命令簡約や未使用関数の除去は、同じ公開 ABI を保ったまま Wasm 最適化器と AOT バックエンドに任せた結果を先に測る。以下は x86-64 Linux、Binaryen 130 と Wasmtime 51.0.0 で取った基準値。[Binaryen](https://github.com/WebAssembly/binaryen) · [Wasmtime の事前コンパイル](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html)

### 起動時間と成果物の大きさ

| 現行 javawc から作った入力 | 元 Wasm | 元 Wasm から作った AOT | Wasm から起動 | AOT から起動 |
|---|---:|---:|---:|---:|
| 整数除算の core、`-17 / 3` を返す | 12,597 B | 150,632 B | 34.76 ms | 7.67 ms |
| 15具象クラスの core、インターフェース経由で呼ぶ | 38,098 B | 412,208 B | 65.52 ms | 7.57 ms |
| 標準出力に `42` を1行書く CLI の WASI Component | 55,521 B | 580,072 B | 87.94 ms | 8.35 ms |

同じ Wasmtime CLI の `compile` と `run` を使い、GC・例外を有効化、コードキャッシュを無効化し、最適化レベルを2に統一した。各回は新規プロセスで起動し、OS のファイルキャッシュが温まった状態で順を交替した15回の中央値を取った。起動時間にはプロセス生成から出力回収・終了までを含む。結果はそれぞれ −5、7、42 で一致した。ここで短縮したのは起動時のコンパイルを含む時間である。ファイルサイズ、物理常駐量、Java ヒープは別々に測る。

**Wasm を最適化してから AOT する効果も大きい。** 上の core 2件を `wasm-opt -O2` に通すと、整数除算は Wasm **3,723 B**・AOT **47,968 B**、多相呼び出しは Wasm **10,598 B**・AOT **114,616 B** になった。公開関数名と除算2ケース・多相16ケースの結果を照合した。比較として、元の2つの Wasm に Wasmtime の `opt-level=s` だけを指定しても、この2件の AOT ファイルのバイト数は変わらなかった。

再現時は `wasm-opt --mvp-features` を起点に、今回の core で使用する `--enable-gc --enable-reference-types --enable-exception-handling --enable-mutable-globals --enable-multivalue --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int` を指定する。試しに `--all-features` で最適化すると exact reference types を含む出力になり、同じ Wasmtime 設定でロードできなかった。製品ではリンク後の機能とターゲット設定から許可リストを作る。Component は内包する各 core の import/export、共有 GC 型と canonical ABI を保って最適化し、再構成後の Component 全体を検証してから AOT する。別途リンクする JAR の外部から呼ばれる関数もルートに含める。[Component のリンク](../src/wasm/component.rs)

### ネイティブ化を経ても残る差で採用を決める

以下は両方の Java 経路を同じ条件でコンパイルした比較。時間の範囲は、独立した2回の計測のそれぞれで取った中央値の最小・最大を示す。

| 候補と比較単位 | Wasm 最適化と AOT をかけた結果 | 判断 |
|---|---|---|
| 同じ4,096文字の `String` 同士の比較 | 通常 **7.18–7.24 µs**、先に参照一致を調べる版 **2.12–2.15 µs**／比較。一致件数は同じ。 | フロントエンドで優先して実装する。 |
| `Child[] → Parent[]` に4,096要素をコピー | 通常 **2.60–2.68 ms**、実要素型の組へのガードを加えた版 **1.24–1.37 ms**／コピー。各回80コピー、半数が null。 | 型の組が静的に既知なら直接一括コピーにする。実型だけが判明する呼び出しには、タグ判定のコストを短い配列と逆方向でも測ってから適用する。 |
| 同じ int の `x/d` と `x%d` を使うループで、剰余を `x - (x/d)*d` として商を再利用 | AOT のみで通常 **2.58–2.60 ns**、比較版 **2.20–2.28 ns**／反復。Wasm 最適化後の AOT では通常 **2.56–2.57 ns**、比較版 **2.55–2.63 ns**。 | 追加の専用変換は保留。変数除数10、疑似乱数の被除数100万件でチェックサムが一致。ゼロ・最小値・−1を含む49組でも Java と Wasm の例外・折り返しを照合した。共有するなら同じ値の評価1回と例外順の証明が要る。整数除算の生成 |
| `x/8` を符号補正付き右シフトに展開 | Wasm 最適化後の AOT で通常 **1.17–1.22 ns**、手展開 **1.18–1.24 ns**／反復。同じ入力・加算結果。 | Java 側の書き換えは見送る。負数でゼロ方向へ丸める規則を保ち、他の CPU で必要になったときに再測定する。[JLS §15.17.2](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.17.2) |

**確保を減らしたときの実メモリも確認する。** 最適化後の同一 AOT ファイルで、4,096文字の文字列に空文字列を4,096回 concat した。各方式とも新規プロセスで1回予熱後7回、返却参照の一致回数はすべて4,096。`/usr/bin/time` のプロセス全体の最大 RSS は中央値で通常17,164 KiB、空判定を先に置く版17,188 KiBだった。§23 の確保削減を確認できても、この条件でピーク RSS の低下は観測できなかった。常駐量が目的なら、実アプリで同時に生存する配列の容量と GC ヒープの高水位も照合する。

### ホストで同じ成果物を再利用する

1. `javawc-cli run` の core・Component と `serve` に、ビルド時に作った対象別の成果物をロードする経路を設ける。現在の組み込みホストの該当箇所は `Module::new`、`Component::new` を呼ぶ。元 Wasm のハッシュ、リンクした依存先、最適化器・エンジンの版と設定、CPU・OS・ランタイム ABI を成果物に結び付ける。デシリアライズするのはビルド工程が生成して真正性を確認できる成果物に限る。通常の Wasm を渡す従来の入口も試験する。[core ホスト](../src/runtime_cli/core_host.rs) · [Component ホスト](../src/runtime_cli/component_host.rs) · [Servlet ホスト](../src/runtime_cli/servlet_host.rs) · [Wasmtime のロード API](https://docs.wasmtime.dev/api/wasmtime/struct.Module.html#method.deserialize_file)
2. 複数のインスタンスを起こすホストでは、同じエンジン・リンク構成のコンパイル済みコードと `InstancePre` を再利用し、Java の static、モニター、リクエストの状態は必要な分離単位に置く。現行 Servlet はデプロイ時にインスタンスを生成している。比較対象は複数デプロイ、ワーカー増設、短命 CLI の連続起動とする。インスタンス数ごとに初期化時間、常駐量、共有ページを按分した PSS を測る。[Wasmtime Component InstancePre](https://docs.wasmtime.dev/api/wasmtime/component/struct.InstancePre.html)
3. 大きな読み取り専用表をゲストのリニアメモリに置くときは、アラインメントを合わせた初期データを AOT ファイルから共有できる構成を試す。Wasmtime の `memory_init_cow` が適用できる対象・OS で、読み取り専用ページ数、初回書き込みで複製されたページ、起動時のページフォルトを記録する。対象はリニアメモリの初期像。Java の GC 参照、クラス初期化の副作用、インスタンス間で独立すべき可変値には §13–15 の寿命・所有権の判定を使う。[Wasmtime Config](https://docs.wasmtime.dev/api/wasmtime/struct.Config.html#method.memory_init_cow)

## 25. 再点検で残った基本機能と実装順

| 対象 | 実装候補と検証結果 | 採用を決める試験 |
|---|---|---|
| `PrintStream.println(Object)` | 同梱版は文字列化後に LF を連結し、UTF-8 の最大長配列に書き、必要なら縮め、autoFlush 時は改行を再探索する。文字列化を一度だけ行い、符号化後の長さと LF の1バイトを数え、最終配列へ直接書いて一度だけ下流に渡す。ASCII 4,096文字では、符号化用の `byte[12,291]` と `byte[4,097]` が `byte[4,097]` 一つになる計算で、連結文字列も不要。 | 同梱ソースを別パッケージで動かし、比較版と同じバイト列・write 回数・flush 回数・エラー状態を36ケースで確認。null、空文字、途中の改行、補助文字・孤立サロゲート、`toString()` が null、autoFlush の有無、書き込み失敗を含む。製品版は長さをオーバーフロー検査して確保し、出力先が渡された配列を保持する場合も内容・範囲・寿命を保つ。入力が短い場合は2回の走査の費用も測る。PrintStream · UTF-8 |
| 複数配列を読むループ | `for (i=0; i<n; ++i) a[i]+=b[i]` のようなループを、`n>0` かつ両配列が非 null で `n` 要素以上あれば範囲検査を共有する経路へ進める。条件を満たさない場合は元のループに入る。途中の失敗を入口の例外に変えると、既に済んだ書き込みが消える。 | 手書きの入口ガードを加えた Java と生成 Wasm で、0回・負回数、null、片方が短い場合の部分更新、両引数が同一、通常の7ケースを JDK と照合した。試作の高速側には現行の添字検査が残る。実装時はループ変数の折り返し、参照の再代入を除外してから、検査数と AOT 後の時間を測る。配列の反復 |
| `try`-with-resources と空の `close()` | 正確な型が既知で close が空・例外なしの資源では、その資源の後始末を省ける。コンストラクタの効果を残した小例で、本体の `try_table` は通常3か所、明示的に省いた版は1か所。ところが `wasm-opt -O2` 後は両方とも1か所、call も各1か所だった。 | まず既存最適化器に任せる。差が残る場合だけ、他資源の逆順 close、初期化途中の失敗、主例外と suppressed の順序を守って省く。外側の Java オブジェクトが漏れずフィールドが値だけなら §13 のスカラー置換も適用できる。同梱 `ByteArrayInputStream.close()` が空でもサブクラスは上書きできる。資源の変換 · ByteArrayInputStream |
| `assert` を無効にしたビルド | assert の条件と詳細式の副作用を数えた例では、無効時0、有効時は両方を1回ずつ評価して `AssertionError` となり、JDK と一致。元 Wasm は双方37,347 B、最適化後は無効7,322 B、有効8,035 B。定数の無効判定を最適化器に渡すだけでも差が出る。 | 独自の除去は、リンク時到達性や型表に余計な依存が残る場合に限る。無効な assert 内の式もコンパイル時の検査対象。スーパークラス初期化中の再帰呼び出しから有効に見える場合は現在の状態判定を保持する。assert の生成 · 初期化状態 · [JLS §14.10](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.10) |
| コンパイラ側で生存する文字列リテラル | `intern_string` は UTF-16 列を索引のキーに所有し、新しい値では順序付きテーブルに同じ列を clone する。一つの不変スライスを両者で共有し、同値検索は借用スライスで行う。長い固有リテラルでは1件につき内容1コピー分を削れる。 | リテラルの個数と長さを別々に振り、Rust アロケータの保持バイト・ビルド時間を測る。短い値は参照カウント等の固定費も含めて比較する。NUL、孤立サロゲート、重複値、初出順、出力の再現性と Java のインターン同一性を試す。文字列索引 |
| 多数のローカル変数を持つメソッドのコンパイル | 確実な代入の解析は、変数ごとに `assigned` と `unassigned` の2ビットを1バイトに保存し、分岐の合流で全要素の AND を取る。変数の多いメソッドでは二つのビット集合に詰めてワード単位で合流できる。 | 到達不能を表す状態と `finally` を通るフローを保持する。多数の分岐や blank final のあるクラスで診断の位置・内容を照合し、ビルド時のピークと処理時間を測る。少数変数ではワード境界の余りと固定費を含めて比較する。確実な代入の解析 |

**✅ 配列の複合代入ループで検査を共有** [ループ変換](../src/wasm/bytecode/lower/array_loop.rs) は同型のプリミティブ配列2本と int の上限を受け取る静的メソッドで、先頭から1ずつ添字を進める単一ループの命令列を照合する。加減乗算、整数と boolean のビット演算、浮動小数点の除算を扱う。byte・short・char の縮小変換は配列への格納にまとめ、boolean は下位1ビットを格納する。上限が0以下なら配列に触れず、両配列の型と長さが適合すれば直接ループに入る。適合しない場合は一般経路で先頭から処理する。スケジューラー用のループ位置は両方に登録する。

[ArrayLoopProbe](../tests/fixtures/ArrayLoopProbe.java) で null、同一配列、短い配列の部分更新と例外位置、符号付きゼロなどを OpenJDK 8・11・17・21・25 と照合した。Java 25 向けの4,096要素の int 加算で Wasm が119,618→119,722 B、1要素あたり3.69→1.99 ns。開発ビルドで250反復を12組、実行順を逆にして2回測り、各先頭2組を除いた中央値。

8,192要素の byte 加算は1回29.7→14.7 µs。Java 25 向け開発ビルドで100回を8組、順序を逆にして2回測り各先頭2組を除いた中央値。

**✅ 先頭からの配列コピー** 同じ形の単一ループで `a[i] = b[i]` を行う場合、boolean 以外の同型プリミティブ配列で両方の長さが十分あり、実行中に他の Java スレッドへの切り替えが不要なときに限り Wasm の `array.copy` を使う。上記5世代で同一配列、片側が短い場合の部分更新、符号付きゼロと NaN のビット列を確認した。上記と同じ条件で8,192バイトのコピーは27.1 µs→88 ns、Wasm は116,463→116,554 B。

**✅ 代入状態の合流を64変数単位に変更** [JavaCompiler の制御フロー解析](../src/java/compiler/emit/body/control/assignments.rs) は宣言の存在、確実な代入、書き込みの可能性を個別のビット集合で保持する。先頭64変数分を直接格納し、以降は使用中の64変数ごとに索引を持つ。スコープ外、未代入、代入済み、どちらとも決まらない状態、到達不能の全組み合わせを境界の前後で単体テストした。

`JavaCompiler.run` で blank final と finally を含むソースを変換した。450変数・220分岐の中央値は474→400 ms、5変数・5分岐は268→271 ms。各版4プロセスで4回ずつ実行し初回を除いた。生成クラスは同一で、未代入の x139 を指す診断も一致した。開発ビルドのプロセス全体の最大常駐メモリは両例で約2 MiB 増え、実測した効果は大きなメソッドのコンパイル時間に限られる。

**✅ PrintStream の ASCII 行をまとめて符号化** [StreamEncoder](../src/runtime_cli/archive/structured/output.rs) は改行を本体の UTF-16 配列に追記せず、別のスライスとして扱う。未処理の上位サロゲートがなく本体と改行が ASCII の場合、UTF-8 の出力長を確定して8 KiB の境界を保ちながら一括変換する。その他は従来の文字単位の処理で、サロゲートと符号化状態を引き継ぐ。Java 8・11 の引数と改行を別々に出力する挙動、サブクラスのメソッド呼び出しも維持する。

`bash tests/compare-runtime.sh --print-packets` と `bash tests/compare-print-stream-object.sh` は OpenJDK 8・11・17・21・25 と一致した。[20ケース](../tests/fixtures/PrintPacketsProbe.java) では書き込みサイズ、バイト列のハッシュ、flush と toString の回数、出力失敗を照合した。Java 25 向けの同じ Wasm で、出力先が長さを加算する `println(Object)` を100回ずつ7組、実行順を入れ替えて2回測った。開発ビルドで各先頭2組を除いた中央値は8文字が18.7→18.1 µs、4,096文字が251→153 µs、8,192文字が446→258 µs。

**✅ UTF-16 リテラルの共有** [リンカー](../src/wasm/bytecode/link.rs) で既存の値はスライスで検索する。新規の値だけ `Rc<[u16]>` を作り、索引と処理待ちの列で共有する。2,048文字の異なるリテラル2,048個を含む JAR を Java 25 向けに3回ずつ変換した。最大常駐メモリの中央値は148,768→135,324 KiB、経過時間は0.47→0.50秒。生成物はともに8,629,990 B。比較した開発ビルド間で組み込みクラスの共有ミラー番号が411か所で512ずつ変わったためバイナリ一致の証明には使えない。各ビルド内での再生成はバイト単位で一致し、出力は4,194,304。分割 JAR・WAR は `bash tests/compare-split-jar.sh` を通過した。

**✅ 配列生成の非負サイズ判定** [変換処理](../src/wasm/bytecode/lower.rs) は直前の Wasm 命令で非負の定数を積んでいる次元だけ負数検査を省く。全次元が非負の定数で型の解決が済んでいれば一時ローカルを経由せずに生成する。動的な型の解決順と、長さが0の外側配列でも内側の負数を検査する動作を維持する。[配列サイズの比較](../tests/fixtures/ArrayDimensionsProbe.java) は `--array-update` で OpenJDK 8・11・17・21・25 と一致した。

**✅ 単一リソースの空の close を除去** [バイトコード変換](../src/wasm/bytecode/lower/empty_close.rs) で、先頭で直接生成したリソースを直線的な本体で使用し、正常・例外の両経路が同じ空の `public close()V` を呼ぶ javac の形を認識する。クラスまたはメソッドが final の場合に限る。コンストラクターと本体は残し、同期付き、複数リソース、上書き可能な close、共有状態を持つ分割構成は対象外。[比較テスト](../tests/compare-empty-close.sh) は OpenJDK 8・11・17・21・25 でコンストラクターの失敗、ゼロ除算、close の副作用と suppressed 例外を照合した。別の Java 25 向け比較例で、整数引数をフィールドに保存して生成回数を数え、200 をその値で割り、呼び出し側でゼロ除算を捕捉した。通常の Wasm は 7,605 → 6,310 B、Binaryen 130 の `-O2` 後は 7,278 → 6,017 B、`try_table` は最適化後も 3 → 1。4入力で OpenJDK と一致した。

**✅ assert の既定除去と保持オプションを実装・比較済み** [変換処理](../src/wasm/bytecode/lower/assertions.rs) は、クラスファイル版 51 以降で javac の合成フィールドと `AssertionError` の生成・送出を確認でき、外部から分岐が入らず例外処理の境界をまたがない検査を除く。手書きの送出は維持する。除去後も合成フィールドは残し、標準形の初期化を無効状態に固定する。クラスローダーの設定や再帰的な初期化で実行される検査も除去対象になる。

`compile --keep-assertions` で保持した場合は、実行時に有効・無効を選べる。JAR・WAR の直接実行では `--keep-assertions` または `-ea` 等の有効化指定で保持する。除去した Wasm には `javawc-stripped-assertions` セクションを付け、実行時に有効化を要求されたら再変換を案内する。[比較テスト](../tests/compare-assertions.sh) で OpenJDK 8・11・17・21・25 と保持時の動作を比較し、既定時の条件式・詳細式の副作用消失、手書きの例外、削除済み Wasm の診断も確認した。

条件式と詳細式でカウンターを増やす Java 25 向けの小例で、同じ JAR の `--entry` 変換は保持時 20,572 B、既定時 16,764 B。Binaryen 130 の `-O2` 後は 18,811 → 15,767 B。ソースから手で assert 文を削除した比較版の 5,745 B は合成フィールドやクラス初期化自体が生成されない場合の値。

**実装順は次の通りとする。**

1. **配布・測定の基準を固定する。** 最小の core と標準入出力を使う Component の両方を対象に、元 Wasm、最適化後 Wasm、各々のネイティブ AOT を作る。Java の出力・例外・公開 ABI、ビルド時間・配布バイト・起動・定常時間、ゲスト GC とホスト／リニアメモリのピークを記録する。各最適化のオン・オフを同じビルドで比較できるようにする。
2. **基本 API の穴を埋め、文字列と配列を先行する。** §22 の実行時剰余と標準宣言に互換性テストを設ける。`String.equals`、空の `concat`、型安全な一括コピーはそれぞれ独立して実装できる。別参照・短い配列・失敗を含む対照群でも測る。Java の可変コレクションが動く共通経路を用意した後で、§3 の Rust 特殊化を同じテストで比較する。
3. **同じ証明を複数の基本機能に使う。** 実型と継承した呼び先をディスパッチと配列代入で共有し、チェック済みの配列・添字を読み書きとループで利用する。§13 の割り当て元・寿命の要約は、builder、カーソル、資源オブジェクトのスカラー置換に使う。GC を外す候補はオブジェクトの生成回数、残る参照の追跡、実運用サイズでのピーク RSS を併記して採否を決める。
4. **重複する実装を増やさない。** シフト量のマスク、飽和する浮動小数点から整数への変換、同型配列の一括コピー、配列の拡張 for での長さ保持は既存経路を基準にする。除算の手展開や空の後始末は上記の AOT 結果から優先外とする。今回の再点検は、基本 API のコンパイル、生成 Wasm、最適化後の AOT と観点を変え、同じ改善を二重に数えずに終えた。次に順位を更新する入力は、実アプリの割り当て元別バイト、受信型分布、文字列同一率・配列長、起動頻度である。数値命令 · 配列コピー · 拡張 for

## 26. 配布時に閉じる情報で実行時の判断を前倒しする

**入力の値が未知でも、その値を誰が受け取り、何をするかはビルド時に決められる場合がある。** HotSpot は、現在ロード済みのクラス階層に依存して仮想呼び出しを直接化し、その前提が崩れた場合に備える。JDK 25 には過去の実行で得たメソッドプロファイルを次の起動に使う機能もある。javawc で活用したいのは、アプリ、同梱 SDK、リンクする実装を配布単位で確定し、初回実行より前に**起こり得る全ケース**を解析できる部分である。GraalVM Native Image の閉世界解析と reachability metadata もこの設計の先例になる。[HotSpot のクラス階層依存](https://github.com/openjdk/jdk/blob/master/src/hotspot/share/code/dependencies.hpp) · [JDK 25 の AOT Method Profiling](https://docs.oracle.com/en/java/javase/25/migrate/significant-changes-jdk-25.html) · [GraalVM の到達性メタデータ](https://www.graalvm.org/latest/reference-manual/native-image/metadata/)

| いつ何が確定するか | 例 | 生成するコード |
|---|---|---|
| 最終リンク時に、ある呼び出し元から届く値が一種類と証明できる | アプリにログ出力先が複数あっても、特定のファクトリからは常に破棄用の出力先が返る | その呼び出し元だけ専用化する。入力の型を確認する分岐も、実行中の再コンパイルも必要ない。 |
| 候補集合はビルド時に閉じ、どれを使うかが起動時または要求ごとに決まる | インスタンス生成時に二つの codec のいずれかを選び、処理中は固定する | 各版を AOT し、起動時または処理入口で一度選ぶ。途中で実装を変更できる API なら変更が届かない区間に限定する。 |
| 実行して初めて分布が分かる | 呼び出しの99%がある実装、キーの多くが ASCII、配列の大半が短い | PGO は候補選定とコードの配置に使う。実際の型・値を調べて高速経路へ進み、外れた入力は同じ成果物の汎用経路で処理する。 |

### 呼び出し元を区別すると、仮想呼び出しの先にある割り当ても消える

現行の dispatch は宣言ごとにクラス階層を調べる。§23 の「継承した呼び先が同じ型をまとめる」だけでは、同じ宣言に本当に異なる二実装がある場合は両方残る。そこで、二実装とも使うアプリを作り、一つのファクトリが返すオブジェクトの `final` フィールドまで追う手書き比較を行った。調べたループの中心は次の1行である。呼び出し先の選択 · ディスパッチャー

```java
channel.sink.accept(new Event(payload(i)));
```

`quiet()` は毎回 `new Channel(new Quiet())` を返す。`Quiet.accept` は空で、もう一方の `Remember.accept` はイベントをフィールドに保存する。`Event` のコンストラクタは値をフィールドに書くだけである。一方、`payload(i)` はカウンタを増やし、指定された反復で例外を投げる。quiet 専用のループでは `payload(i);` を元の位置に残し、イベントの生成と受け渡しを省ける。出力先が要求ごとに変わる入口には、正の反復回数と `sink instanceof Quiet` を一度検査して同じループを使う版も用意した。

| 1,024反復で実際に通った経路 | `Event` の生成回数 | `Sink.accept` ディスパッチャーに入った回数 |
|---|---:|---:|
| 現行の汎用ループ、出力先は Quiet | 1,024 | 1,024 |
| quiet ファクトリ専用のループ | 0 | 0 |
| 入口で Quiet と判定して専用ループを選択 | 0 | 0 |
| 同じ入口から Remember を選択 | 1,024 | 1,024 |

計数は生成 Wasm の該当する構造体生成命令とディスパッチャー入口にカウンタを入れて行った。出力先3種（Quiet、Remember、null）、反復回数5種、引数で例外を起こす位置3種の45入力を用意した。通常版、ファクトリ専用の経路を持つ版、入口ガード版の **135通り**で、戻り値に反映した副作用回数・例外の種類・最後に保存した値が OpenJDK 25.0.2 と一致した。反復0回の null と、null 呼び出しでも引数の例外が先に起きるケースを含む。製品化ではクラス初期化、オーバーライド、例外採取時のフレームも証明対象とし、観測される処理は元の位置に残す。

カウンタを外した同一 core を Binaryen 130 の `-O2`、Wasmtime 51 の Cranelift `Speed` で x86-64 Linux 向けに事前コンパイルした。4,096反復、3回予熱後7回の中央値を呼び順を変えて2回測ると、通常版は **16.17–16.66 µs/反復**、quiet 専用版は **4.03–5.09 µs/反復**だった。チェックサムは双方 8,382,464。呼び出し・トレースなども含む小例の時間であり、消えた1,024個は `Event` だけを数えた値である。

### 固定された処理手順を入力データ専用のコードに変える

もう一つの候補は**部分評価**である。SDK がスキーマや命令表を読みながら実行する処理で、その表が固定なら、各命令を選ぶループをビルド時に展開できる。入力値は引き続き実行時に渡す。試作では小さな整数インタープリターに「7を足す、3を掛ける、−1と XOR、5で割る」の4命令を渡し、通常の解釈ループと、同じ Java の整数規則で `(((x + 7) * 3) ^ -1) / 5` を計算する専用関数を比較した。

1入力あたりの命令表の要素読み出しは **8回 → 0回**。最小値・最大値付近を含む10入力、別名から表を書き換える対照例、ゼロ除算・未知命令・不完全な命令の失敗を含む33件で、計数版 Wasm と計数なしの最適化済み AOT が JDK と一致した。対照例では同じ `static final int[]` の内容を別名から変更しただけで結果が変わる。証明に必要なのは参照の `final` に加えて**表の内容を書き換える経路がないこと**である。上と同じ AOT 条件で1万入力を処理したとき、2回の中央値は通常 **8.07–12.88 µs/入力**、専用版 **4.21–4.90 µs/入力**だった。

最初の応用先は、同梱 SDK が内部で保持する固定長バイナリレコードの読取手順とする。各フィールドのオフセット、幅、バイト順、変換先型から読み取りコードを生成できる。バッファと値は実行時に受け取る。短い入力で途中まで進んだ位置・公開済みの値・例外、ユーザー指定変換器の呼び出し順を保存する。任意のスキーマを受け取る公開入口には汎用版を残す。多数の大きなスキーマでコード量が膨らむ場合は同じ手順列を共有し、AOT バイト増分と利用頻度で専用化する件数を制限する。

### ほかに最終リンク時の情報が効く箇所

| 対象 | ビルド時に利用する情報と効果 | 実行時に残す境界 |
|---|---|---|
| インターフェースを越える引数・戻り値 | 実装ごとに「この引数を保存する」「この引数をそのまま返す」「この入力条件なら null を返さない」を要約する。特定の呼び出し元に届く実装のすべてが同じ性質を満たせば、呼び出し後の null 検査・ラッパーや、別 JAR 越しの一時オブジェクトを省ける。 | 反射、再入可能な callback、未解析の native/provider を要約に含める。外部に保持される可能性のある参照には GC で追跡できる寿命を与える。 |
| 配布設定から選ばれるサービスや DI の接続 | 明示的な配布設定で選んだ provider、注入先とスコープを解決し、ファクトリ呼び出しや内部のアダプターを専用化する。初回の要求から使える。 | provider の発見とインスタンス生成を分け、遅延初期化、順序、生成失敗、リクエストごとの寿命を保つ。更新可能な `System.getProperty` 等の値は、起動時に読み込んだ不変設定と別に扱う。同梱のシステムプロパティ |
| 反射で選ばれる呼び出し | 名前候補・定義ローダー・対象メンバーが有限なら、権限検査・引数変換・呼び先を組にしたアダプターを事前生成する。名前が動的でも表引きの後は既知メソッドへ進める。反射 API の拡張時にも使える。 | 同名でも定義ローダーが違えば別型。カスタムローダーへの委譲、アクセス失敗、呼び先が投げる例外のラップ、初期化を要求する呼び方を保持する。到達メンバーが列挙できない API は対応済みの汎用経路で扱う。クラス検索 · [JVMS §5.3](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3) |
| 初期化時にだけ作る表 | 既知の引数と純粋な計算で決まる表の内容だけを生成物に収める。初回の Java アクセス時には必要な領域・同一性を用意して公開する。 | 親クラス初期化、再帰時に見える既定値、最初の失敗と再アクセス時の例外を残す。環境変数・時刻・乱数・ホストサービスを読む箇所は各インスタンスで実行する。初期化計画 · [JLS §12.4.2](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2) |
| 内部クラスのフィールドと同期 | 到達する全読み出し・書き込みと観測 API を調べ、未読のプリミティブ欄を内部レイアウトから除く。外部へ公開されず所有スレッドも変わらないオブジェクトでは、観測されないモニター操作を除去する。 | 代入 RHS の副作用、反射、ワイヤ形式、共有 ABI、volatile、`wait/notify`・`holdsLock`・再入を考慮する。参照欄の削除は参照先の寿命や弱参照からの見え方も変え得る。ホストが一つのスレッドで動作するだけでは Java の論理スレッド所有を証明できない。モニター |

### リンク単位で証明し、差し替え可能な入口を守る

現行 CLI で `Caller.bill(7)` が `price(7) + 1` を返す core を一度コンパイルし、`Caller.price(int) = rate#Rate.price` という同一の binding に、`--module rate=…` で二つの実装を接続した。2倍する provider で **15**、3倍する provider で **22** が返った。宣言名も Wasm シグネチャも同じなので、アプリ単独のコンパイルでは倍率を固定できない。配布物に provider 本体を固定する最終リンクなら、その実装をインライン化し、定数や副作用の要約を呼び出し元に伝播できる。別コンパイルと native bindings · [Component のリンク](../src/wasm/component.rs)

1. **まず呼び出し元ごとの受信型を求める。** エントリーポイント、公開 export、反射で到達するメンバー、ホストからの callback、初期化を起点に、割り当て元から引数・戻り値・フィールドへの参照の流れを追う。既存のメソッド解決を共用し、再帰と仮想呼び出しを、到達先が増えなくなるまで反復する。未解析の参照が一つでも合流した箇所は保守的に扱う。最初の適用範囲を同一 core のファクトリと不変フィールドに限れば、上記の Quiet と Remember が採用試験になる。階層と実装解決
2. **次に固定した配布物へ広げる。** JAR／Wasm の内容、native binding と実装、ローダー・公開 ABI、到達性の指定、固定した設定値から、各特殊化が依存するものを記録する。異なる provider を許す成果物では通常の import を使い、固定した版は依存先の更新時に再解析・再 AOT する。同じインスタンスを処理中に前提が変わり得るなら、入口の一度きりのガードでは足りない。可変区間は汎用経路に残す。
3. **効果は初回と定常時で分けて判定する。** 同一入力で現行の汎用 AOT、型や表を証明した専用 AOT、実行時ガード付き AOT を比較する。返り値・副作用・例外・公開された参照が一致し、割り当て数とディスパッチ回数が予測どおりかを先に確認する。その後で本番に近い型の混在率、短い要求、provider 更新前後、成果物サイズとピーク RSS を測る。今回実行した専用版は手書き比較であり、以上の解析と最終リンカーへの組み込みは実装項目である。

## 27. ビルド時の Annotation Processing と Java・Spring のプロキシ生成

### Java 標準の Annotation Processing（JSR 269）

アプリケーションの Java ビルドで `javax.annotation.processing.Processor` を実行し、処理ラウンドと生成ソースのコンパイルを完了する。生成されたクラスと必要なリソースは配備用 JAR・WAR に含める。`javawc-cli compile` はこれらを通常の入力として Wasm に変換する。

配備後の起動時やリクエスト処理時にプロセッサーの探索・実行は行わない。アプリケーションが実行時に呼び出す組み込み `JavaCompiler` でも、JSR 269 の処理ラウンドは対象外とする。`RetentionPolicy.RUNTIME` のアノテーションは、引き続き実行時にリフレクションで参照できるようにする。

### OpenJDK を参照した Rust の `java.compiler`

実行中のアプリケーションが `java.compiler` を呼ぶ場合は、組み込みの Rust コンパイラがソースから JVM クラスファイルを生成する。

`javax.lang.model.SourceVersion`、`ElementKind`、`TypeKind`、`Diagnostic.Kind` と `Completions` を Rust ランタイムで実装した。Java 11 以降では、これらのクラスを `java.compiler` モジュールに所属させる。組み込みのコンパイラには、互換性のため Java から `com.sun.tools.javac.api.JavacTool` として見える型を割り当てる。字句解析、構文解析、型解決、クラスファイル生成は Rust のコードが担う。`third_party/openjdk` と `third_party/tomcat` は参照資料として扱い、Cargo のパッケージ対象から除外する。ビルドとコンパイラ API の実行はこれらのディレクトリや JDK のインストールから独立している。[Rust のコンパイラ](../src/java/compiler.rs) · [Java compiler モジュール](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/module-summary.html)

`JavaCompiler.run` と `getTask` は `-parameters` を受け付ける。クラスファイルの `MethodParameters` 属性に仮引数名と修飾子を記録する。内部クラスと列挙型のコンストラクター、ブリッジメソッドの暗黙・合成引数も含む。レコードの正規コンストラクターの仮引数名は既定で記録する。Java 21・25 のコンパイラでは、名前の出力を指定しない場合も暗黙・合成引数のフラグを記録する。Wasmtime 上で実行した両 API の出力を、Java 8・11・17・21・25 の OpenJDK と比較した。[クラスファイル生成](../src/java/compiler/emit.rs) · [JVM MethodParameters 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.24)

`ToolProvider.getSystemJavaCompiler().run(...)` から Rust のクラスファイル生成器を実行できる。WASI の事前オープンを通して UTF-8 ソースとクラスパスの依存 JAR を読み、`-d` の出力先またはソースと同じディレクトリに `.class` を生成する。Java 11 以降では `--release` で対象を選べる。[コンパイラの実行エントリーポイント](../src/runtime_cli/archive/compiler.rs)

Java 25 の `run` と `getTask` はコンパクトソースをコンパイルできる。ファイル名から暗黙クラスの名前を決め、既定コンストラクター、フィールド、メンバークラスを出力する。`java.base` の暗黙インポートと起動可能な `main` の検査を行う。ファイルとメモリ上のソースから生成したクラスを OpenJDK と Wasmtime の双方で実行した。[Rust のクラスファイル生成](../src/java/compiler/emit.rs) · [OpenJDK の Check](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Check.java) · [JLS の暗黙クラス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.8)

`run` と `getTask` は、対象リリースの Rust ランタイムと同じ宣言を使って、登録済みの標準型の継承関係、フィールド、メソッド、コンストラクターを解決する。Java 11 以降では標準モジュールの可読性と `exports` も反映する。`String[]`、`StringBuilder`、`System.out` を含む同じソースを Java 8・11・17・21・25 で比較した。ジェネリック型の完全なシグネチャと標準 API の網羅は実装途上。[ランタイムの型とメンバー宣言](../src/wasm/bytecode/declarations.rs) · [JLS のパッケージとモジュール](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html)

`getTask` は `call()` で Java ファイルオブジェクトのソースを読み、生成したクラスを WASI の出力先またはカスタムファイルマネージャーの出力ストリームに渡す。診断は `DiagnosticListener` または `Writer` に渡し、ソース範囲があるエラーでは元のファイルオブジェクトと UTF-16 の位置を保持する。カスタムファイルマネージャーからの依存型の検索は実装途上。[コンパイルタスク](../src/wasm/bytecode/compiler/task.rs)

`getStandardFileManager` は、WASI で事前オープンしたディレクトリ上のファイルを、ファイル名、`File`、`Path` から Java ファイルオブジェクトとして扱う。指定された文字コードでソースを読み、`CLASS_PATH` の JAR とクラスファイルディレクトリを依存型の解決に使う。クラスファイルは指定した `CLASS_OUTPUT` またはファイルソースと同じディレクトリに生成する。設定済みの場所ではパッケージと種別による列挙、検索パス順でのクラス・ソース・リソースの取得、JAR のメンバーの読み出しを扱う。マルチリリース JAR を初めて開く際はタスクの対象リリースを反映し、開いたビューは同じファイルマネージャーで再利用する。ZIP 内を表す `Path` と追加のファイルシステムプロバイダーは実装途上。[標準ファイルマネージャー](../src/wasm/bytecode/compiler/manager.rs) · [入力検索](../src/runtime_cli/archive/compiler/file_manager.rs)

Java 11 以降では、設定したモジュールパスからモジュール JAR、自動モジュール、展開済みモジュールの配置先を取得できる。モジュールソースパス上の `module-info.java` からもモジュール名を読み、取得した配置先をクラスやリソースの検索とモジュール別の出力に使える。`SYSTEM_MODULES` は対象リリースのモジュールを列挙し、各モジュールの記述子と登録済みランタイム型を `jrt:` の仮想クラスファイルとして返す。クラスファイルの内容は Rust 側の宣言から生成する。JRT の `Path` とファイルシステムプロバイダーは実装途上。[モジュールの探索](../src/runtime_cli/archive/compiler/modules.rs) · [仮想クラスファイル](../src/java/compiler/platform.rs)

Java 11 以降の Rust コンパイラは、単一の名前付きモジュールの `module-info.java` とソースを同じタスクでコンパイルできる。モジュール記述子には依存、公開、開放、サービス利用、サービス提供を出力する。ネストしたサービスプロバイダーはバイナリ名で記録する。公開静的な `provider()` があれば戻り値の型を、コンストラクターを使う場合は公開引数なしコンストラクターと生成可能性を検査する。`--module-path` または標準ファイルマネージャーの `MODULE_PATH` からモジュール JAR、自動モジュール、展開済みモジュールの依存を解決する。複数のソースモジュールの同時コンパイルと標準ライブラリの完全な型情報は実装途上。[モジュール記述子の生成](../src/java/compiler/emit/module_class.rs) · [OpenJDK の Modules](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Modules.java#L1007-L1063)

`JavaCompiler.run` と `getTask` は、`package-info.java` と `module-info.java` に付けた注釈の対象と保持ポリシーを判定する。クラスファイルには保持ポリシーに応じた属性を出力し、繰り返し可能な注釈は指定のコンテナにまとめる。`package-info.java` にソース保持の注釈だけがある場合も、既定の OpenJDK と同様に記述子を生成する。[宣言注釈の型検査](../src/java/compiler/emit/annotations.rs) · [OpenJDK の Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

Wasmtime 上では、`Class.getPackage()` で同じランタイムパッケージの `Package` を共有し、選択された `package-info.class` の宣言注釈を取得できる。名前付きアーカイブモジュールの `Module` は `module-info.class` の宣言注釈を返す。どちらも `AnnotatedElement` を実装し、繰り返し可能な注釈を展開する。システムモジュールの注釈は実装途上。[宣言注釈のリンク](../src/wasm/bytecode/annotation/declarations.rs)

**✅ 仮想クラスとフィールドのジェネリック型情報を比較済み** [フィールドの宣言](../src/runtime_data/field-signatures.tsv) を仮想クラス生成とリフレクションで共有する。`bash tests/compare-runtime.sh --platform-signatures` で Java 8・11・17・21・25 の OpenJDK と Wasmtime から取得したクラスファイルを JDK 25 で解析した。ClassLoader の公開・保護メソッドとコンストラクター、Void を含むラッパー 9 型の TYPE、String.CASE_INSENSITIVE_ORDER、ZoneId.SHORT_IDS の宣言を照合し、各フィールドの通常・注釈付きリフレクションの型名も比較した。

**✅ ClassLoader の公開・保護メソッドと検索フックを比較済み** `bash tests/compare-runtime.sh --loader-api` で Java 8 の 31 メソッドと Java 11・17・21・25 の各 40 メソッドについて、修飾子、ジェネリック型、宣言例外を含む `toGenericString()` を OpenJDK と比較した。`--loader-hooks` で `findLibrary` の既定値とオーバーライド、Java 11 以降の `findClass(moduleName, name)` の委譲、ClassNotFoundException の派生例外、その他の例外の伝播を確認した。ネイティブライブラリの動的ロードは対象外。

`ClassLoader.definePackage` はローダーごとにパッケージを定義する。`getDefinedPackage` と `getDefinedPackages` はそのローダーに定義したパッケージを取得し、`getPackage` と `getPackages` は親ローダーも検索する。`defineClass` で読み込んだクラスの `Class.getPackage()` も同じ `Package` を共有する。Java 11 以降では `defineClass` が未定義のパッケージも登録する。アーカイブのコンパイル時に、`Package.getPackage` と `getPackages` を Java の呼び出し元を定義したローダーに結び付ける。リフレクションとメソッド参照でも同じ検索を使う。動的に読み込んだパッケージの注釈は実装途上。[ClassLoader のパッケージ管理](../src/wasm/bytecode/resource/packages.rs)

Java 11 以降の `Class.getPackageName()` はクラスミラーが保持する intern 済みの名前を返す。配列は要素型と同じ名前を持ち、プリミティブ型と `void` には `java.lang`、無名パッケージには空文字列を使う。`defineClass` で作成するクラスミラーと動的な配列ミラーも同じフィールドを使う。[Class.getPackageName](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getPackageName())

無名モジュールの `Package` は、定義元 JAR のマニフェストにある仕様・実装情報と封印情報を公開する。パッケージ別の属性を個別に優先し、`isCompatibleWith` は仕様バージョンをピリオドで区切った整数として比較する。内包 JAR 間でパッケージが分かれる場合は、最初にクラスを取得または初期化した定義元の情報を保持し、封印に反する定義元の使用には `SecurityException` を投げる。名前付きアーカイブモジュールの封印にはモジュールの URL を用いる。[Package の実装](../src/wasm/bytecode/language/package.rs) · [JAR のパッケージ封印](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#package-sealing)

**✅ 継承階層のパッケージ封印と再試行を比較済み** [通常の JAR の比較](../tests/compare-package-hierarchy.sh)を OpenJDK 21・25 と javawc で実行した。親クラスと間接的に実装するインターフェイスの封印検査を静的初期化の前に行う。封印済みの場合は直接生成と `Class.forName` による計 13 回の試行が毎回 `SecurityException` になり、対象の初期化は実行されなかった。封印していない場合は親クラスを先に初期化し、マーカーインターフェイスの初期化は明示的に要求するまで遅延した。Java 25 では [Spring Boot の比較](../tests/compare-boot-packages.sh)にも初期化なしのロード、初期化の反復、封印違反後の再試行を追加し、全 18 ケースが一致した。

**✅ 配列生成・キャスト・型判定の依存解決を比較済み** 同じ比較を Java 21・25 で拡張し、依存 JAR が欠落した場合、封印した場合、通常の場合を確認した。参照型配列の生成では長さの検査前に要素型の階層を解決し、null のキャストと `instanceof` では封印検査を省く。Java 25 で通常とシンボル参照のリンクエラー比較も通過した。

**✅ Spring Boot の分割パッケージを比較済み** [比較テスト](../tests/compare-boot-packages.sh) で Spring Boot Loader 4.2.0 と OpenJDK 17・21・25 の各18ケースを照合した。実行可能 JAR・WAR、親ローダー、`PropertiesLauncher` の外部 JAR と内部 JAR の組み合わせで、3通りのロード順を比較した。内部 JAR は既存の未封印パッケージの定義を維持する。先に封印したパッケージへの別の定義元からの追加は拒否する。親と外部ファイルでは JDK の封印検査を適用する。外部と内部に同名クラスがある場合、内部のマニフェストによるパッケージ定義が外部クラスのロードに先行する。対象の Boot ローダー実装は配備物のクラス索引で判定する。

`FileObject`、`JavaFileObject`、`SimpleJavaFileObject` を Rust で実装した。URI、ファイル種別、名前の照合と、サブクラスが提供するソースやストリームに対する読み書きを扱う。Java 25 では `forSource` でメモリ上のソース文字列を渡せる。[ファイルオブジェクトの実装](../src/wasm/bytecode/compiler/file_objects.rs) · [Java SimpleJavaFileObject](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/SimpleJavaFileObject.html)

Rust の字句解析器は Unicode エスケープを処理してから改行を正規化し、トークン・コメント・診断に元の UTF-16 範囲を保持する。Java リリースごとの識別子判定、数値・文字・文字列リテラル、テキストブロックに対応する。[Rust 字句解析器](../src/java/compiler.rs) · [JLS 字句構造](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html)

Java 11 以降では、ブロックと基本 `for` で `var` ローカル変数の型を、対応する初期化式から推論する。プリミティブ、参照、配列、短絡評価を含む真偽式を扱う。ジェネリック型推論は実装途上。[JLS のローカル変数の型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.4.1) · [OpenJDK の Attr](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Attr.java)

明示型のローカル変数は初期化式を省略できる。条件分岐、短絡評価、ループ、`switch`、対応済みの `try` / `catch` で代入状態を追跡する。真偽値の定数条件と条件演算子 `? :` は、真と偽の経路ごとに代入状態を解析する。定数によって実行されない分岐の型も検査する。ラムダの評価時点で値が確定し、`final` または実質的に `final` なら値を捕捉できる。[Rust の確定代入解析](../src/java/compiler/emit/body/control/assignments.rs) · [JLS の確定代入](https://docs.oracle.com/javase/specs/jls/se25/html/jls-16.html) · [OpenJDK の Flow](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Flow.java)

条件式をローカル初期化、代入、戻り値、メソッドとコンストラクターの引数で使える。数値の昇格と定数の縮小変換、ボックス化・アンボックス化、参照型の合流を扱う。オーバーロード候補の対象型を参照型の条件式の両分岐に渡し、実行時は引数を左から右へ評価する。`var` の初期化では両分岐の結果型から型を決める。交差型の完全な推論と関数型の詳細な最適候補選択は実装途上。[条件式のコード生成](../src/java/compiler/emit/body/control/conditional.rs) · [JLS の条件演算子](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.25)

配列と `Iterable` の拡張 `for` は、走査対象の式を1回評価してから各要素をループ変数に代入する。型の拡大変換とボックス化・アンボックス化、ラベル付きの `break` と `continue` を扱う。ソース宣言、ランタイムのコレクション型、依存 JAR のジェネリック型情報から `Iterable` の要素型を解決する。継承された要素型、ワイルドカード、プリミティブへの代入を含む例で、JVM と Wasmtime の出力を Java 8・11・17・21・25 で照合した。[ループのコード生成](../src/java/compiler/emit/body/control.rs) · [JLS の拡張 for](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.14.2) · [OpenJDK の Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

クラスファイルの `Signature` 属性を読み取り、親型の型引数を継承関係に沿って代入する。クラス、インターフェース、レコード、メソッド、コンストラクターの型パラメーターと境界を生成し、JVM のメンバー参照には消去後の記述子を使う。型引数で具体化したフィールドや戻り値の読み取りにはキャストを入れる。上書きしたメソッドと継承元で消去後の記述子が異なる場合はブリッジを生成する。型引数と境界のすべての組み合わせの検査とキャプチャ変換は実装途上。[ジェネリック型の解決](../src/java/compiler/resolve/generic_types.rs) · [ブリッジの生成](../src/java/compiler/emit/bridges.rs) · [JVM のシグネチャ](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.9.1)

ジェネリックなメソッド・コンストラクターの呼び出しで、明示した型引数と実引数から推論した型を代入する。ソースと依存 JAR の境界を検査し、具体化した引数型でオーバーロードを選ぶ。型変数の置換によって変わった型の所属モジュールは呼び出し元の可視範囲から解決する。メソッドの候補を選んだ後で、初期化・代入・戻り値のターゲット型を使って型引数を絞り込む。配列初期化子や `switch` 式の結果にもターゲット型を渡す。可変長引数の配列は、再推論した要素型で生成する。[呼び出し時の型解決](../src/java/compiler/resolve/methods/invocation.rs) · [ターゲット型からの推論](../src/java/compiler/resolve/methods/invocation/target.rs) · [JLS 型推論](https://docs.oracle.com/javase/specs/jls/se25/html/jls-18.html#jls-18.5.2)

メソッドやコンストラクターの引数にジェネリックメソッドの呼び出しやダイヤモンド構文によるインスタンス生成がある場合は、候補ごとの仮引数型を内側のターゲット型にして適合性を検査する。`new`、明示的な `this(...)`・`super(...)`、enum 定数、レコードの正準コンストラクターに適用する。型変数を含む仮引数には呼び出し元の型消去情報を使う。選ばれた呼び出しの命令を Java の評価順序で生成する。[入れ子の呼び出しの解決](../src/java/compiler/resolve/methods/nested.rs)

通常の `new C<>(...)` では、クラスとコンストラクターの型引数を一緒に推論する。選んだコンストラクターに対し、代入先、戻り値、外側の仮引数から得られるターゲット型を適用する。型パラメーターの境界はソースと依存クラスファイルから読み取り、型消去後のコンストラクター記述子を出力する。相互に依存する引数型の推論、最小上界・交差型の完全な処理、ワイルドカードのキャプチャ変換は実装途上。[コンストラクターの解決](../src/java/compiler/resolve/constructors.rs) · [JLS のコンストラクター選択](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.3)

メソッド参照は、代入、戻り値、キャスト、呼び出し引数から関数型インターフェースを決め、抽象メソッドの型に合わせたアダプターと `LambdaMetafactory` 呼び出しを生成する。静的・束縛済み・非束縛のメソッド、クラスとインターフェースの `super::method`、コンストラクター、配列の生成と複製を扱う。束縛済みのレシーバーは参照を作るときに一度評価して null を検査する。戻り値の共変性により複数の JVM 記述子が必要なら `altMetafactory` のブリッジを生成する。型パラメーターを宣言する抽象メソッドと、メソッド参照を含むオーバーロードの完全な最適候補選択は実装途上。[関数型インターフェースの解決](../src/java/compiler/resolve/methods/functional.rs) · [メソッド参照の生成](../src/java/compiler/emit/body/expression/references.rs) · [JLS のメソッド参照](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.13)

ラムダの式本体とブロック本体を、関数型インターフェースの仮引数型と戻り値型に合わせて生成する。実際に参照する初期化済みローカル変数を捕捉し、捕捉の前後での再代入を検査する。字句上の `this` と `super` を保ち、入れ子のラムダにも捕捉値を渡す。明示型、推論型、`var`、無名の仮引数を対象リリースに合わせて扱う。完全な確定代入解析とオーバーロード推論は実装途上。[ラムダ式の生成](../src/java/compiler/emit/body/expression/lambdas.rs) · [JLS のラムダ式](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.27)

型の構文解析では修飾名、型引数、ワイルドカード、型注釈、配列次元を保持する。総称型を閉じる `>` は構文解析時に分割し、シフト演算子としてのトークンを保持する。パッケージ、インポート、モジュールディレクティブ、レコードや sealed 型を含む明示的なトップレベル型宣言のヘッダーを構文木にする。[Rust 構文解析器](../src/java/compiler/syntax.rs) · [JLS 型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-4.html) · [JLS パッケージとモジュール](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html)

親型、型パラメーターと境界、フィールド、メソッド・コンストラクターのシグネチャ、レコードコンポーネントの型注釈をクラスファイルに出力する。配列の次元、ネスト型、型引数、ワイルドカード境界は JVM の型パスで表す。レコードの注釈は適用先に応じてフィールド、暗黙のアクセサー、暗黙またはコンパクトな正準コンストラクターの引数に反映する。[JVM の型注釈属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20) · [JLS のレコードコンポーネント](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.10.1)

ローカル変数、リソース変数、パターン変数、複数型を捕捉する `catch`、キャスト、型を検査する `instanceof`、インスタンス・配列生成、メソッド・コンストラクター参照の修飾型に付く注釈を `Code` 属性に出力する。呼び出し、`this(...)`・`super(...)` による委譲、メソッド・コンストラクター参照の明示型引数は、位置と引数の番号を記録する。ローカル変数の代入とスタックマップからスロットの有効範囲を求め、パターン変数の離れた区間を一つの範囲表にまとめる。レコードパターン内の変数と `switch` のガード内の変数も対象とする。生成した例外テーブルの項目に各 `catch` 型の注釈を対応付ける。`AnnotatedType` による反射は実装途上。[パターン変数のスコープ](https://docs.oracle.com/javase/specs/jls/se25/html/jls-6.html#jls-6.3) · [JVM の型注釈の対象](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20.1)

参照値を交差型へキャストする場合はオペランドを一度評価し、各境界の `checkcast` を生成する。境界を使ってメンバー、代入、引数とジェネリック型推論を処理し、型注釈には境界の番号を記録する。ラムダ式とメソッド参照では `altMetafactory` で追加インターフェースと共変戻り値のブリッジを指定する。関数オブジェクトのシリアライズ往復は実装途上。[JLS のキャスト式](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.16) · [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

演算子、キャスト、ラムダ、メソッド参照、インスタンスと配列の生成、`instanceof` のパターン、パターンとガードを含む `switch` 式を構文木にする。アノテーションの式・配列・入れ子の値にも同じ式解析を使う。[式の構文解析器](../src/java/compiler/syntax/expression.rs) · [JLS の式](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html)

ローカル宣言、分岐、ループ、`switch` 文、同期、リソース付き `try` や複数例外を捕捉する `catch` を構文木にする。ラムダと `switch` の内部でも同じ文解析を使う。Java 8・11・17・21・25 の OpenJDK で構文木を比較した。[文の構文解析器](../src/java/compiler/syntax/statement.rs) · [JLS の文](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html)

フィールド、メソッド、コンストラクター、初期化ブロック、列挙定数と本体、アノテーション要素の既定値を構文木にする。ローカル型と匿名クラスにも同じメンバー解析を使う。修飾付きの `super(...)`、Java 25 のコンストラクターのプロローグ、コンパクトソースファイルを扱う。すべての構文に対する型検査とクラスファイル生成は実装途上。[メンバーの構文解析器](../src/java/compiler/syntax/members.rs) · [JLS のクラス宣言](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html)

宣言登録では、ソースの型とパッケージをモジュールごとに管理する。トップレベル型とメンバー型は正規名と JVM のバイナリ名を持つ。コンパクトソースファイルのクラスはファイル名からバイナリ名を作り、正規名でのソース解決から除外する。重複する型や型パラメータ、パッケージと型の名前の衝突、公開型とファイル名の不一致を診断する。[宣言登録](../src/java/compiler/enter.rs) · [OpenJDK の Enter](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Enter.java)

メンバークラス、インターフェース、列挙型、レコードについて、個別のクラスファイルと `InnerClasses` 属性を生成する。インターフェース内の暗黙に静的となるクラスも対象とする。同じネスト内の `private` 参照には、Java 11 以降で `NestHost` と `NestMembers` を使い、Java 8 では合成アクセサーと委譲コンストラクターを生成する。[クラスの所属情報](../src/java/compiler/emit/nesting.rs) · [Java 8 の合成アクセサー](../src/java/compiler/emit/private_access.rs) · [JVMS の InnerClasses 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.6)

非静的なメンバークラスは、外側のインスタンスを隠しコンストラクター引数として受け取り、合成フィールドに保持する。この参照をたどって、単純名での外側のフィールド・メソッド参照と `Outer.this` を扱う。`outer.new Inner(...)` は修飾式を一度評価し、割り当てと引数評価の前に null を検査する。既定のコンストラクター、`this(...)`、暗黙の外側の参照が必要な `super(...)`、`outer.super(...)` にも対応する。型引数を持つ外側の型は実装途上。[内部クラスのコード生成](../src/java/compiler/emit/body.rs) · [JLS の外側のインスタンス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.2)

`Outer.super` のフィールド参照は、親クラスの宣言を選び、外側のインスタンスに対して読み書きする。親クラスのインスタンスメソッドは、外側のクラスに置いた合成アクセサーから `invokespecial` で呼び出す。別パッケージの `protected` フィールドや静的メソッドへのアクセスにも同じクラスのアクセサーを使う。`Interface.super` は指定した直接の親インターフェースを通じてデフォルトメソッドを呼び、別の親型による上書きがある場合は診断する。[合成アクセサー](../src/java/compiler/emit/private_access.rs) · [JLS の親クラスのフィールド参照](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.11.2) · [JLS のメソッド呼び出し](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.3)

型名解決では、ソースの宣言とコンパイル対象が指定した依存 JAR のクラス情報を使う。明示・ワイルドカードの型インポート、メンバー型の静的インポート、Java 25 のモジュールインポートを扱う。モジュールの公開範囲には `requires transitive` と `exports ... to` を反映する。[型名解決](../src/java/compiler/resolve.rs) · [Java のインポート仕様](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html#jls-7.5)

ソースとクラスファイルから直接の親型をたどり、継承したメンバー型の名前とアクセス権を解決する。同じ宣言に至る複数の継承経路をまとめ、異なる宣言が競合したときは曖昧さを報告する。継承した型は修飾名と静的インポートで参照できる。ソースの継承循環、クラスとインターフェースの取り違え、`final` クラスの継承も診断する。自動モジュール、型引数と式の検査は実装途上。[継承階層の解決](../src/java/compiler/resolve/hierarchy.rs) · [JLS のメンバー型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.5)

フィールド解決は、宣言クラスと JVM の参照先となる修飾クラスの両方を保持する。単純名、型や式で修飾した参照、`super`、静的インポートを扱う。継承経路で失われるアクセス権、同名フィールドの隠蔽と曖昧さ、`protected` インスタンスフィールドの修飾型を検査する。記述子には型消去後の型と配列の次元を使う。式全体の型付けと定数のインライン化は実装途上。[フィールド解決](../src/java/compiler/resolve/fields.rs) · [JLS のシンボル参照](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

メソッド解決は型の決まった引数を受け取り、ソース宣言と依存 JAR の継承・静的インポートから候補を集める。固定長の厳密変換、ボクシングとアンボクシングを含む固定長変換、可変長呼び出しの順に適用できる候補を探し、選択した記述子と各引数の変換を返す。ジェネリック型推論とラムダなどのターゲット型の決定は実装途上。[メソッド解決](../src/java/compiler/resolve/methods.rs) · [JLS のメソッド呼び出し](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.2)

コンストラクター解決は、`new`、`this(...)`、`super(...)` と列挙定数で、対象型自身のコンストラクターを同じオーバーロード規則で選ぶ。既定コンストラクターとレコードの正準・コンパクトコンストラクターの記述子を生成し、外側のインスタンスや列挙定数名と序数を JVM の引数列に加える。コンストラクター本体の完全な検査は実装途上。[コンストラクター解決](../src/java/compiler/resolve/constructors.rs) · [JLS のコンストラクター](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.8)

Rust のソースコンパイラーは、通常のトップレベルクラスについて JVM クラスファイルを生成する。コンストラクターの委譲とフィールド初期化、メソッド呼び出し、`if`、`while`、`do-while`、基本 `for`、ラベル付きの `break`・`continue` を扱う。`throw`、複数型を捕捉する `catch`、`finally` に必要な JVM のスタックマップと例外テーブルを生成する。`finally` は正常終了と例外に加え、`return`、`break`、`continue`、`yield` を処理する。Java 8・11・17・21・25 の生成物を JAR にまとめ、OpenJDK と `javawc-cli` の Wasmtime 実行結果を比較した。[finally のコード生成](../src/java/compiler/emit/body/control/finally.rs) · [JLS の try 文](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.20)

文字列の `+` と `+=` は Java 8 で `StringBuilder`、Java 11 以降で `StringConcatFactory` に変換する。左結合の連結は数値加算と文字列連結の切り替わりを保ち、オペランドを一度ずつ評価する。ユーザー定義の `toString()` は次のオペランドの評価前に呼ぶ。対応する定数式は対象リリースの表記でインターンされるリテラルを出力する。10 進および 16 進の浮動小数点リテラルは実行時の `Float.parseFloat`、`Double.parseDouble` と丸めの実装を共有する。[連結のコード生成](../src/java/compiler/emit/body/expression/concat.rs) · [共有する浮動小数点パーサー](../src/java/floating.rs) · [JLS の文字列連結](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1)

try-with-resources はリソースを左から右へ初期化し、初期化に成功した非 `null` のリソースを逆順に閉じる。処理本体、後続の初期化、または先行する `close()` が例外を投げた場合は、後続の `close()` の例外を元の例外に追加する。既存の変数とフィールド、`var`、無名リソースの利用可否は対象リリースに従う。[リソースのコード生成](../src/java/compiler/emit/body/control/resources.rs) · [JLS の try-with-resources](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.20.3)

ソースの `throws` 宣言と依存クラスファイルの `Exceptions` 属性を読み取り、生成クラスにも同属性を書き出す。`throw`、メソッドとコンストラクターの呼び出し、暗黙の `close()` で生じる検査例外が捕捉または宣言されることを検査する。事実上 `final` の `catch` パラメーターの再送出と、ラムダおよびメソッド参照のターゲット型の `throws` も考慮する。標準 API の宣言情報と型引数が複雑に関係する例外推論は実装途上。[検査例外の解析](../src/java/compiler/emit/body/exceptions.rs) · [JLS の例外チェック](https://docs.oracle.com/javase/specs/jls/se25/html/jls-11.html#jls-11.2) · [JVMS の Exceptions 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.5)

整数型とそのボックス型、`String`、列挙型の `switch` を JVM の `tableswitch` または `lookupswitch` に変換する。コロン形式のフォールスルー、矢印形式、戻り値や初期化子に現れる `switch` 式と `yield`、Java 21 以降の `case null` を扱う。文字列と列挙定数名はハッシュが一致した候補の内容を比較する。[switch の生成](../src/java/compiler/emit/body/control/switch.rs) · [JLS の switch](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.11)

トップレベルの列挙型にクラスファイルを生成する。列挙定数を宣言順に初期化し、コンストラクターの委譲時に名前と序数を渡す。`values()` は配列のコピーを返し、`valueOf(String)` は名前から定数を検索する。列挙定数を並べ替えて追加した依存 JAR でも、網羅的な `switch` 式の分岐先と例外を Java 17・21・25 の OpenJDK と比較した。クラス本体を持つ定数は、名前と序数を親のコンストラクターに渡す匿名サブクラスになる。Java 17 以降は列挙型の `PermittedSubclasses` にこれらのサブクラスを記録する。分岐内での blank final フィールドの確定代入は実装途上。[列挙型の生成](../src/java/compiler/emit/enum_class.rs) · [JLS の列挙型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.9)

Java 17・21・25 のトップレベルのレコードに、コンポーネントのフィールドとアクセサー、正準・コンパクトコンストラクター、`Record` 属性を生成する。暗黙の `equals`・`hashCode`・`toString` は `ObjectMethods` のブートストラップを使い、Wasmtime 側では既存の Rust リンカーが展開する。可変長コンポーネントは、通常の可変長呼び出しと同じ配列生成を使う。コンポーネント注釈の伝播とジェネリック宣言は実装途上。[レコードの生成](../src/java/compiler/emit/record_class.rs) · [JLS のレコード](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.10)

`instanceof` の型パターンは、短絡演算や分岐・ループの到達経路に応じて変数を束縛する。Java 21・25 のレコードパターンは、依存 JAR の `Record` 属性からもコンポーネントを読み取り、宣言順にアクセサーを呼び出す。ガード付きの `switch` とアクセサーの例外を原因に持つ `MatchException` を扱う。ジェネリックな階層にまたがる網羅性判定は実装途上。[パターンの生成](../src/java/compiler/emit/body/control/patterns.rs) · [JLS のパターン](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.30)

Java 17 以降の封印クラスとインターフェースに `PermittedSubclasses` 属性を出力する。明示的な `permits` のほか、同一ソースファイルの直接サブタイプから許可一覧を推論する。Java 21・25 のパターン `switch` は、依存 JAR の封印型階層と、レコード内の封印型コンポーネントの組み合わせを使って網羅性を判定する。Wasm リンカーは、許可一覧に含まれない直接サブタイプを拒否する。[封印型の解決](../src/java/compiler/resolve/sealed.rs) · [JLS の封印クラス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.6)

`Class.isSealed()` と `Class.getPermittedSubclasses()` は、アーカイブ内のクラスと `ClassLoader.defineClass` で定義したクラスに対応する。許可一覧を照会すると、定義元のローダーで取得できる直接サブタイプのクラスミラーを新しい配列に返す。Java 17・21・25 の OpenJDK と比較し、欠落したクラス、直接サブタイプでないクラス、クラスの初期化、ローダーごとのクラスミラーを確認した。[封印型のリフレクション](../src/wasm/bytecode/reflection/sealed.rs) · [Java の Class API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getPermittedSubclasses())

`Class.getCanonicalName()` は、メンバークラスの名前を外側の型から、配列名を要素型から組み立てる。ローカルクラス、匿名クラス、Java 17 以降の隠しラムダクラスとそれらの配列には正規名がない。`getEnclosingClass()` と `getDeclaringClass()` は `InnerClasses` と `EnclosingMethod` を参照する。`ClassLoader.defineClass` で定義したクラスは、定義元のローダーで外側のクラスを解決する。[クラス名と宣言関係の実装](../src/wasm/bytecode/resource/class_type/nesting.rs) · [Java の Class API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getCanonicalName())

`Class.getEnclosingMethod()` と `getEnclosingConstructor()` は `EnclosingMethod` 属性の名前と完全な JVM 記述子を使う。ローカルクラスと匿名クラスについて外側の宣言を返し、クラスやインスタンスの初期化ブロックについては `null` を返す。実行時定義のクラスからリンク済みの外側のクラスを照会できる。外側のクラスも実行時に定義された場合は、プリミティブ型の静的メソッドを取得できる。[外側の実行可能メンバーの実装](../src/wasm/bytecode/reflection/enclosing.rs) · [Java の Class API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getEnclosingMethod())

Rust 製 `java.compiler` は、ソース中の名前付きローカル型を宣言のあるブロックや `switch` の文グループ内で解決し、個別の JVM バイナリ名を割り当てる。`EnclosingMethod` 属性に宣言元のメソッドまたはコンストラクターの完全な JVM 記述子を出力する。ローカルクラスから外側のインスタンスと外側のメソッドの型パラメーターを参照できる。[ローカル型の登録](../src/java/compiler/enter.rs) · [JLS のスコープ](https://docs.oracle.com/javase/specs/jls/se25/html/jls-6.html#jls-6.3) · [JVMS の EnclosingMethod 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.7)

名前付きローカルクラスは、外側のスコープにある確実に代入済みの `final` または事実上 `final` の変数や引数を参照できる。コンパイル時定数はインライン化し、他の値は合成フィールドに保持する。オブジェクト生成、`this(...)` と `super(...)`、コンストラクター参照は捕捉値を隠し引数として渡す。クラスファイルの `Signature` 属性にはソースで宣言した引数を記録する。[捕捉のコード生成](../src/java/compiler/emit/body/captures.rs) · [JLS の内部クラス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.3)

インスタンス生成式の匿名クラスは、親クラスまたはインターフェースを解決し、番号付きのバイナリ名と `EnclosingMethod` 属性を持つクラスファイルになる。親コンストラクターに引数を渡し、捕捉値を保持して、インスタンス初期化子を実行する。初期化子の検査例外は生成式で検査する。修飾付きの生成式では親クラスの外側のインスタンスも渡す。Java 11 以降の対象リリースではダイヤモンド演算子による型引数の推論と、その場合のメソッドのオーバーライド検査に対応する。継承した抽象メソッドに実装があることも検査する。複雑な階層でのメソッド継承や、推論された型引数に関する詳細な制約は実装途上。[匿名コンストラクターの生成](../src/java/compiler/emit/anonymous.rs) · [JLS の匿名クラス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.5)

`Executable.getParameters()` はアーカイブ内と `ClassLoader.defineClass` で定義したクラスのメソッドとコンストラクターから引数情報を取得する。`MethodParameters` が保持する名前とフラグ、および JVM 記述子の型を使う。名前がない引数は `argN` で表し、配列は呼び出しごとに複製する。不正な引数情報は照会時に `MalformedParametersException` として報告する。Java 21・25 では `Parameter.accessFlags()` も使える。[引数のリフレクション](../src/wasm/bytecode/reflection/parameters.rs) · [Java の Parameter API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Parameter.html)

アーカイブ内と実行時に定義したクラスのメソッドおよびコンストラクターでは、実行時保持の引数アノテーションを `Executable.getParameterAnnotations()` と `Parameter` の照会メソッドから取得できる。指定値、既定値、ネストしたアノテーション、配列値のコピー、繰り返し可能なアノテーションの型による検索に対応する。アーカイブ内の内部クラスと列挙型の暗黙引数は選択した Java リリースに合わせる。[引数アノテーション](../src/wasm/bytecode/reflection/parameter_annotations.rs) · [Java の Executable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getParameterAnnotations())

リンクしたクラスファイルの `Signature` 属性から、クラス、フィールド、メソッド、コンストラクター、引数、レコードコンポーネントのジェネリック型を取得できる。パラメーター化された所有型、ワイルドカード、ジェネリック配列、型変数の宣言元と境界型を保持する。ローカルクラスと匿名クラスの型変数は `EnclosingMethod` を使って解決する。署名に含まれる未解決の型と不正な署名は照会時に Java 例外を返す。実行時に定義したクラスとそのメンバー、レコードコンポーネントも、宣言元のローダーに従って署名を解決する。組み込み API のジェネリック署名は実装途上。[ジェネリック型のリフレクション](../src/wasm/bytecode/reflection/generic.rs) · [JVM の Signature 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.9.1)

アーカイブ内と実行時に定義したクラス、メソッド、コンストラクター、フィールド、レコードコンポーネントは実行時保持の宣言アノテーションを `AnnotatedElement` 経由で取得できる。クラスでは `@Inherited` をスーパークラスから継承する。型による検索は繰り返しアノテーションを展開し、継承対象の型は現在のクラスに該当する宣言がないときに親を検索する。`Method.getDefaultValue()` はボックス化したプリミティブ、クラスリテラル、ネストしたアノテーション、配列などを返す。[宣言アノテーション](../src/wasm/bytecode/annotation/declarations.rs) · [Java の AnnotatedElement API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

アーカイブ内の `RuntimeVisibleTypeAnnotations` を読み取り、親型、フィールド、戻り型、レシーバー型、引数、例外型、レコードコンポーネント、型変数の境界を `AnnotatedType` として取得できる。配列の各次元、ネストした型、型引数、ワイルドカードの境界を区別する。インスタンスメソッドと内部クラスのコンストラクターのレシーバー型は、外側と内側の型変数をそれぞれの宣言に結び付ける。`TypeVariable` でクラス、メソッド、コンストラクターの型パラメーター宣言のアノテーションを取得でき、型による検索は繰り返しアノテーションを展開する。[型使用アノテーションのリフレクション](../src/wasm/bytecode/reflection/generic/plan/annotated.rs) · [Java の Executable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getAnnotatedReceiverType()) · [Java の TypeVariable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/TypeVariable.html) · [JVMS の型使用アノテーション](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20)

Java 17・21・25 の `AnnotatedType.equals()` と `hashCode()` は、元の型とアノテーションの順序、所有型、配列の要素型、型引数と境界のアノテーションを使う。`toString()` は配列の各次元と型引数の位置にアノテーションを表示する。Java 8・11 の注釈付き型は、そのリリースのオブジェクト同一性に基づいて比較と文字列化を行う。アノテーション自体の文字列化では、明示値と既定値、配列、ネストしたアノテーション、クラスリテラルをリリース別に整形する。既定値の要素名がハッシュ衝突する場合、表示順が OpenJDK と異なることがある。[注釈付き型の値操作](../src/wasm/bytecode/reflection/generic/types/annotated.rs) · [アノテーションの文字列化](../src/wasm/bytecode/annotation/instances/text.rs) · [Java の Annotation API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/annotation/Annotation.html#toString())

`ClassLoader.defineClass` はクラスを登録する前に、定義元ローダーで直接のスーパークラスとインターフェースを解決する。型の種類、パッケージのアクセス権、`final` スーパークラスと封印型の許可一覧を検査する。Java 8・11 の `VerifyError` と Java 17・21・25 の `IncompatibleClassChangeError` を含め、同じクラスファイルで失敗時の例外を OpenJDK と比較した。同じ定義元ローダーとスレッドで型の解決が循環すると `ClassCircularityError` が発生する。解決に失敗した型は修正後に再定義できる。継承した `final` メソッドの上書きの検査は実装途上。[クラス定義](../src/wasm/bytecode/resource/defined.rs) · [JVMS のクラス定義](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3.5)

OpenJDK 8 のソースアーカイブと、11・17・21・25 の `java.se` の標準モジュールを構文解析した。Java 25 の `javac` のパーサーパッケージも対象に含め、合計55,747ソースファイルが通過した。

Java 25 の `java.lang.IO` を Rust ランタイムに組み込んだ。`readln` は初回呼び出し時の `System.in` と `stdin.encoding` を使い、増分デコードしながら行末と EOF を処理する。プロンプトの即時出力、CRLF、分割されたマルチバイト文字、不正な入力の置換、`IOError` の原因例外と再読み取りを OpenJDK と照合した。[Java 25 の IO](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/IO.html)

**✅ PrintStream のオブジェクト出力を比較済み** [比較テスト](../tests/compare-print-stream-object.sh) でロック取得前の文字列化と改行を確認した。Java 8 は構築時、11 以降の対象版は起動時の改行設定を使用する。

`System.setOut` と `System.setErr` は任意の Java の `OutputStream` を包んだ `PrintStream` を受け付ける。文字コード指定、文字とバイトの書き込み、自動フラッシュ、I/O 失敗の記録、例外トレースの出力先切り替えを扱う。Java 8・11 と 17 以降では、改行に伴う書き込みとクローズ時のフラッシュのタイミングを切り替える。[PrintStream の実装](../src/wasm/bytecode/print_stream.rs) · [Java の PrintStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/PrintStream.html)

`PrintStream` の `String`・`File` コンストラクターは、指定された文字コードを検証してから WASI の `FileOutputStream` を開く。従来のファイル API に合わせて作成・切り詰め・追記を行い、開けない場合は `FileNotFoundException` を返す。`printf`、`format`、`append` は同じストリームへ順に書き込むため、変換エラー以前に出力された部分が保持される。[WASI ファイル出力](../src/runtime_cli/archive/filesystem/output.rs) · [Java の FileOutputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/FileOutputStream.html)

`Formatter` の `%s` はゲストの `Formattable.formatTo` を呼び出す。コールバックには出力先とロケールを持つ `Formatter` を渡し、再帰的な書式化と `out()` への追記を許す。出力先で発生した `IOException` は `ioException()` に保存する。出力先・ロケールの同一性、相対引数指定のフラグ、書式化途中の部分出力を Java 8・11・17・21・25 で比較した。日時変換は実装途上。[Formatter の実装](../src/wasm/bytecode/formatter.rs) · [Java の Formatter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formatter.html)

Java 21・25 の `jdk.internal.opt.CommandLine` は Rust ランタイムで処理する。環境変数の引数、引用符、WASI の事前オープンディレクトリ内の `@file`、Java の `Reader` と `InputStream` の遅延読み取りを OpenJDK と照合した。[javac の環境変数と引数ファイル](https://docs.oracle.com/en/java/javase/25/docs/specs/man/javac.html#environment-variables)

既定ファイルシステムと `Path` の同一性、サービス登録されたプロバイダー、ファイル URI の往復、glob/regex の照合を Java 8・11・17・21・25 で比較した。[残課題「ファイルシステムのプロバイダー」](#todo-zipfs)・[ファイル監視](#todo-watch)・[正規表現の互換性](#scope-regex)。[FileSystems](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileSystems.html)

`IdentityHashMap` の参照比較、反復、ビュー、クローンと、マップを使った Set の動作を Java 8・11・17・21・25 の OpenJDK と照合した。Java 21・25 では `newSequencedSetFromMap()` の順序と両端の操作も照合した。[IdentityHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/IdentityHashMap.html) · [Collections](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Collections.html)

`Hashtable` の同期付きマップ操作と `Properties` の既定値、テキスト読み書き、読み取り失敗前に登録した値の保持を Java 8・11・17・21・25 で照合した。参照型の `Optional` にフィルター、連鎖、遅延評価を追加した。`Properties` の XML 読み書きは fastxml で処理し、同じ5バージョンで DTD 検証とストリーム操作を照合した。オブジェクト直列化は実装途上。[Hashtable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Hashtable.html) · [Properties](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html)

型パターンと enum の `switch` は Javac が生成するブートストラップを WasmGC の型検査と分岐に変換する。ガード失敗後の再試行を Java 17 のプレビュー版と Java 21・25 で照合し、Java 21・25 ではレコード分解と `MatchException` も照合した。[SwitchBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/runtime/SwitchBootstraps.html)

**✅ 実装・比較済み** Java 25 のプレビューを有効にすると、プリミティブセレクターの `typeSwitch`、ブートストラップのプリミティブ型・真偽値ラベル、および `instanceof` が使う厳密な数値変換を Wasm に下げる。符号付きゼロ、NaN、無限大、整数への変換境界、ガード失敗後の再試行を OpenJDK と比較した。符号付きの `byte`・`short` と符号なしの `char` の間では、変換後の値を元の i32 値と比較する。全 65,536 通りの 16 ビット値で双方向の判定と束縛値を照合した。[プリミティブパターンの変換](../src/wasm/bytecode/switch.rs) · [比較用フィクスチャ](../tests/fixtures/PrimitiveSwitchProbe.java)

**✅ ブートストラップのハンドル解決を比較済み。** [比較テスト](../tests/fixtures/BootstrapHandleProbe.java) はフィールドの読み書き、仮想・特殊・インターフェイス呼び出し、引数が不足する静的メソッドを指定し、使用時の `BootstrapMethodError` と原因、再試行、正常な呼び出しのキャッシュを確認する。`bash tests/compare-runtime.sh --bootstrap-handles` で `invokedynamic` は OpenJDK 8・11・17・21・25、動的定数は 11・17・21・25 と一致した。動的定数では不正なシグネチャの検出が入れ子の引数の評価に先行することも確認した。

**✅ ブートストラップ失敗時の再試行と原因を比較済み** `bash tests/compare-runtime.sh --bootstrap-failures` で [15 種類の失敗](../tests/fixtures/BootstrapFailureProbe.java) を各 3 回発生させた。`invokedynamic` は Java 8 で再試行し、11・17・21・25 でリンク失敗を原因なしで再送出する。`CONSTANT_Dynamic` は Java 11 で原因を省略し、17・21・25 で直接の原因を再現する。独自例外型の再解決、null の呼び出しサイト、ターゲット型の不一致、プリミティブ変換時の例外について、型、詳細、原因、インスタンスの同一性とブートストラップ実行回数を OpenJDK と照合した。

**✅ ブートストラップの引数変換順序を Java 25 で比較済み** `bash tests/compare-runtime.sh --bootstrap-arguments` で、入れ子の定数の評価、固定長・可変長引数の変換失敗の順序、戻り値と引数の数がともに不正な場合の例外、静的引数が 6 個と 7 個の場合の診断を OpenJDK と照合した。131 個の引数を使う呼び出しの結果も比較した。

**✅ 動的定数とメソッドハンドルの型変換エラーを比較済み** アプリのクラスや配列から Number への変換失敗と、Long・Boolean から Integer への変換失敗を区別する。`bash tests/compare-runtime.sh --explicit-cast` は Java 8・11・17・21・25、`--dynamic-handle` は Java 25 で、例外の詳細を含め OpenJDK と照合した。

**✅ 実装・比較済み** アプリ定義の `invokedynamic` を命令位置ごとにリンクし、`Lookup`、名前、`MethodType`、`MethodHandle` を含む静的引数を渡す。リンク後も可変の呼び出し先を毎回取得し、対象メソッドの例外は初期化失敗と区別する。[比較用 JAR](../tests/fixtures/InvokeDynamicProbe.java) で同じ定数プール項目を使う別々の命令、可変長引数、型不一致、初期化失敗を検証した。失敗したブートストラップを Java 8 では再試行し、11・17・21・25 では失敗を保持する。対象の 5 バージョンで OpenJDK の出力と一致した。

**✅ 実装・比較済み** [CallSite の比較](../tests/fixtures/CallSiteProbe.java) では `ConstantCallSite` の protected コンストラクター、初期化中のアクセス制限、`bindTo` で引数を固定した `dynamicInvoker` に対する呼び出し先の変更を OpenJDK 8・11・17・21・25 と照合した。

**✅ 実装・比較済み** `SwitchPoint` は無効化状態を WasmGC 上で共有し、引数を複製せずに呼び出し先を選ぶ。[スレッド間の比較](../tests/fixtures/SwitchPointThreadsProbe.java) では同一 Wasm インスタンス内の 2 スレッドで `MutableCallSite.syncAll`、`VolatileCallSite.setTarget`、入れ子と引数固定を含むガードの切り替えを確認した。無効化する配列に null がある場合の部分更新も OpenJDK 8・11・17・21・25 と一致した。

**✅ 実装・比較済み** [フィールドの動的定数](../tests/fixtures/DynamicVarHandleProbe.java) は `ConstantBootstraps.fieldVarHandle` と `staticFieldVarHandle` を呼び出し元の `Lookup` で解決する。`bash tests/compare-runtime.sh --dynamic-var-handle` でハンドルの同一性、継承フィールドの読み書き、アクセス拒否、フィールドや型の不一致、失敗の再送出を OpenJDK 11・17・21・25 と照合した。静的フィールドの検索時に 11・17・21 は検索に指定した子クラスまで初期化し、25 は最初のアクセス時に宣言元を初期化する。通常の `findStaticVarHandle` でも初期化時点を比較した。

**✅ 実装・比較済み** [VarHandle の比較更新](../tests/fixtures/VarHandleCompareProbe.java) で `compareAndSet`、`weakCompareAndSet`、`compareAndExchange`、volatile・acquire/release・opaque の読み書きを検証した。協調スケジューラ上で比較から書き込みまでゲストスレッドを切り替えず、弱い比較更新にも強い比較更新と同じ処理を使う。参照の同一性、符号付きゼロと NaN のビット比較、共変配列への不正な更新、2 スレッドの再試行を `bash tests/compare-runtime.sh --var-handle-compare` で OpenJDK 11・17・21・25 と照合した。バイト配列ビューの比較更新は 11・17・21 で整列した int・long・float・double に対応し、25 は通常の読み書きに限定する。

**✅ 実装・比較済み** [ByteBuffer 用の VarHandle](../tests/fixtures/ByteBufferVarHandleProbe.java) は 6 種の型と両バイト順に対応し、位置を変えずに上限と読み取り専用属性を検査する。スライスとファイルマッピングの開始位置を含めて整列を判定し、Java 25 のヒープバッファで順序指定付きアクセスを拒否する。`bash tests/compare-runtime.sh --buffer-var-handle` で OpenJDK 11・17・21・25 の出力とファイル内容を比較した。同一ファイルを別プロセスから同時更新する場合の原子性は保証しない。

**✅ 実装・比較済み** [VarHandle.AccessMode](../tests/fixtures/VarHandleModeProbe.java) の全 31 定数の順序、名前、メソッド名の相互変換、`isAccessModeSupported` と `accessModeType` を実装した。`bash tests/compare-runtime.sh --var-handle-modes` で final・static・インスタンスフィールド、配列、バイト配列ビューの計 9 種と全モードの組み合わせを OpenJDK 11・17・21・25 と比較した。操作を利用できない場合にもメソッド型を取得できる。

**✅ 実装・比較済み** [交換・加算・ビット演算](../tests/fixtures/VarHandleUpdateProbe.java) は `getAndSet`、`getAndAdd`、`getAndBitwiseOr`、`getAndBitwiseAnd`、`getAndBitwiseXor` と各 Acquire・Release 版を含む。更新前の値、整数の桁あふれ、浮動小数点の加算、参照の交換、型による制限、2 スレッドの加算結果を `bash tests/compare-runtime.sh --var-handle-update` で OpenJDK 11・17・21・25 と比較した。

**✅ 実装・比較済み** [配列要素の VarHandle](../tests/fixtures/ArrayVarHandleProbe.java) は `MethodHandles.arrayElementVarHandle` と動的定数の `ConstantBootstraps.arrayVarHandle` から生成する。プリミティブ全 8 種、参照配列、多次元配列の `get` と `set`、型変換、境界外と不正な格納の例外を OpenJDK 11・17・21・25 と比較した。`bash tests/compare-runtime.sh --array-var-handle` は 17・21・25 で[厳密な呼び出し型の検査](../tests/fixtures/ArrayVarHandleExactProbe.java)も実行する。

**✅ 動的定数の引数の循環参照を比較済み** `bash tests/compare-runtime.sh --constant-cycles` で OpenJDK 11・17・21・25 と一致。[比較プログラム](../tests/fixtures/ConstantCycleProbe.java) は自己参照と相互参照を含む JAR を起動し、参照時に `StackOverflowError` を捕捉する。循環に到達する前の引数評価と例外の優先順、循環しない共有参照のキャッシュ、再読み込み後の処理継続も確認した。

**✅ ConstantBootstraps のリンク失敗を比較済み** `bash tests/compare-runtime.sh --bootstrap-linkage` で Java 11・17・21・25 の OpenJDK と一致。[比較プログラム](../tests/fixtures/BootstrapLinkageProbe.java) は未定義メソッド・記述子の不一致・引数の過不足があるクラスを含む JAR を起動し、動的定数を参照したときの例外とメッセージ、引数の評価順、再送出時の原因例外、Java 11 での `explicitCast` の不在を確認する。

**✅ 動的定数で取得したクラスの static final フィールドを比較済み** `bash tests/compare-runtime.sh --computed-field` で Java 11・17・21・25 の OpenJDK と一致。[比較プログラム](../tests/fixtures/ComputedFieldProbe.java) では子クラス経由で参照したインターフェイスと親クラスの初期化順、long・double・参照値の取得、非 final・インスタンス・非公開・存在しないフィールド、型不一致、不正なクラス引数と null の例外、再解決の有無を確認した。

**✅ 入れ子の動的定数で作るメソッドハンドルを比較済み** `bash tests/compare-runtime.sh --computed-handle` で Java 11・17・21・25 の OpenJDK と一致。[比較プログラム](../tests/fixtures/ComputedHandleProbe.java) は `ConstantBootstraps.invoke` に実行時に解決したハンドルを渡し、レシーバー束縛、可変長引数、戻り値の int から long への拡大、型不一致・呼び出し先例外・不正なハンドル・null の失敗を確認する。定数の再読み込みで解決回数と呼び出し回数が増えないこと、Java 11 での再送出時の原因例外の違いも比較した。

<a id="scope-lookup"></a>

`DynamicCallSiteDesc.resolveCallSiteDesc` は指定した `Lookup` でブートストラップと呼び出し型を解決し、追加引数は記述子のまま渡す。`MethodHandleDesc.asType` は同じ型なら元の記述子を返し、異なる型では変換を記述子に保持して解決時に適用する。多段の型変換、`ConstantDescs` の両ブートストラップ生成メソッド、引数配列の複製、等価性、呼び出し結果、失敗時の例外を [DynamicSiteProbe](../tests/compare-dynamic-site.sh) で OpenJDK 17・21・25 と比較済み。

`ldc`、`ldc_w`、`ldc2_w` は `ConstantBootstraps` の null、プリミティブ型、enum、static final フィールド、明示的なキャストに対応する。static メソッド、コンストラクター、仮想・インターフェースメソッドを動的定数から呼べる。`REF_invokeSpecial` はクラスファイルの参照元を基準に親クラス、直接の親インターフェース、private メソッドを解決する。読み取り・書き込み用フィールドハンドルも呼び出せる。static フィールドにアクセスする前に宣言元クラスを初期化する。可変引数のハンドルは末尾の引数を型付き配列に集め、固定引数の配列パラメーターでは元の参照を渡す。定数プールの各エントリーで結果やブートストラップ失敗を保持する。失敗を再送出する場合、Java 11 は原因例外を省き、Java 17 以降は保持する。アーカイブに含まれる static メソッドとコンストラクターを動的定数のブートストラップとして実行できる。参照元の `Lookup`、定数名と型、対応するリテラルや入れ子の引数を渡す。`CONSTANT_MethodType` は直接読み込め、ブートストラップの引数にも渡せる。`methodType()`・`genericMethodType()` による実行時の生成と、戻り値型・引数列の変更にも対応する。`erase()`・`generic()`・`wrap()`・`unwrap()` も同じ署名のキャッシュを使用する。`fromMethodDescriptorString()` は指定されたクラスローダーで型を解決し、型を初期化せず署名を作る。定数とファクトリは、戻り値型と引数型の Java クラス同一性をキーとして、同じ署名のオブジェクトを共有する。同じ Wasmtime ストアにある Wasm モジュール間でキャッシュを共有し、ストアの生存期間中に署名を保持する。[動的定数の変換](../src/wasm/bytecode/constant_dynamic.rs) · [比較用フィクスチャ](../tests/fixtures/DynamicConstantProbe.java) · [キャストとハンドルの比較](../tests/fixtures/DynamicConstantExtensionProbe.java) · [可変引数の比較](../tests/fixtures/DynamicConstantVarargsProbe.java) · [フィールドハンドルの比較](../tests/fixtures/DynamicConstantFieldProbe.java) · [特殊呼び出しの比較](../tests/fixtures/DynamicConstantSpecialProbe.java) · [アプリケーションのブートストラップの比較](../tests/fixtures/ApplicationBootstrapProbe.java) · [MethodType 定数の比較](../tests/fixtures/MethodTypeConstantProbe.java) · [MethodType ファクトリの比較](../tests/fixtures/MethodTypeFactoryProbe.java) · [MethodType 署名変換の比較](../tests/fixtures/MethodTypeTransformProbe.java) · [MethodType ディスクリプターの比較](../tests/fixtures/MethodTypeDescriptorProbe.java)

`LongStream` は配列、範囲、反復、生成器と `OptionalLong.stream()` を同じ逐次パイプラインにつなぐ。要素は WasmGC 上で `long` として保持し、`mapToLong`、`mapToObj`、`boxed` で参照ストリームと接続する。短絡や例外で `flatMap` の内側のストリームを閉じる。`average()` と `summaryStatistics()` は Java と同じ 64 ビット加算で合計を求め、空の入力も区別する。既知の長さを使う `count()` と、`skip`・`limit` を含む経路でコールバックが実行される条件を対象 JDK と照合する。[逐次パイプライン](../src/wasm/bytecode/streams/long.rs) · [Java LongStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/LongStream.html)

**✅ OpenJDK 8・11・17・21・25 と比較済み。** `--abstract-split` で [参照型](../tests/fixtures/AbstractSplitProbe.java) と [int・long・double](../tests/fixtures/PrimitiveAbstractSplitProbe.java) の各 Spliterators 抽象クラスを継承した。空・単一要素・複数バッチ・サイズ不明の入力、分割前後の推定件数と特性、走査順、型消去後のオーバーライド呼び出しを照合した。

**✅ CharSequence の文字ストリームを OpenJDK 25 と比較済み。** [比較アプリ](../tests/fixtures/IntStreamUnicodeProbe.java) を `--sequence-streams` で実行し、ストリーム生成後に長さが変わる独自の `CharSequence` について `chars()`・`codePoints()`・件数を照合した。文字列化せずに `charAt` から読み取る。

**✅ プリミティブストリームの連結を比較済み** [PrimitiveConcatProbe](../tests/fixtures/PrimitiveConcatProbe.java) と [LongSpliteratorProbe](../tests/fixtures/LongSpliteratorProbe.java) を Java 8・11・17・21・25 の OpenJDK と比較した。`IntStream.concat`、`DoubleStream.concat`、`LongStream.concat` の走査順と分割を確認した。無限入力の短絡、`flatMap` の内部ストリームの解放、両入力のクローズ順と抑制例外も検査した。

`Spliterator.OfLong` は配列と範囲を分割する。要素数が `Long.MAX_VALUE` を超える範囲では複数の範囲を連結して、順序を保ちながら分割できる。`StreamSupport.longStream` は spliterator を直接受け取る形式と supplier から遅延取得する形式を扱う。`LongStream.concat()` のクローズは各入力を先頭から順に閉じ、後続の例外を抑制例外に残す。複数スレッドでの終端操作は実装途上。[分割と連結](../src/wasm/bytecode/streams/long_split.rs)

`LongStream.builder()` は追加順を保持し、`build()` 後の再構築と追加を拒否する。Java 17 以降の対象では `mapMulti()` がボックス化せずに要素を展開する。直後の `forEach`、`reduce`、`collect`、`toArray`、検索、条件判定、件数・数値集計には mapper の内側から値を渡し、短絡時は現在の mapper の終了後に上流の走査を止める。他の経路は mapper の呼び出し単位で出力を蓄えるため、下流コールバックの実行時点は OpenJDK の逐次処理と異なる場合がある。[mapMulti の処理](../src/wasm/bytecode/streams/long/multi.rs)

`Collectors.groupingBy` のグループ結合と仕上げ、`Comparator.comparing` の比較キーの評価順、NaN と無限大の判定、浮動小数点のビット変換とハッシュセットの操作を Java 8・11・17・21・25 の OpenJDK と照合した。[Collectors](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/Collectors.html)

`Arrays.copyOf` と `copyOfRange` は、プリミティブ配列と参照配列を元の実行時型または指定型でコピーする。`fill`、`equals`、`hashCode` と入れ子の比較・ハッシュも Java 8・11・17・21・25 で照合した。`String.contentEquals` は `StringBuffer` のモニターを保持して比較し、ユーザー定義の `CharSequence` では `length()` と `charAt()` を使用する。[Arrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html)

標準アノテーション型と対象バージョンの `ElementType` に加え、`Class.isAnnotationPresent(Class)` はクラスの実行時宣言アノテーションと `@Inherited` による継承を扱う。繰り返しアノテーションのコンテナ、型使用アノテーション、初期化を伴わない参照を Java 8・11・17・21・25 で照合した。バイト配列から定義したクラスについて、同じ名前で定義ローダーの異なるアノテーションの区別と、インターフェースへの代入可能性を Java 8・25 で照合した。反射によるアノテーションインスタンスの取得とプロキシ生成は実装途上。[AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

`BitSet` は WasmGC の `long[]` にビットを詰めて格納する。範囲操作、前後方向の検索、論理演算、クローン、配列と `ByteBuffer` の変換に対応する。`LongBuffer`、プリミティブストリーム、直列化は実装途上。[BitSet の実装](../src/wasm/bytecode/collections/bit_set.rs)

バイト配列から定義したクラスを `Class.forName` で初期化し、例外と再初期化時のエラーを OpenJDK 25 と照合した。ヒープ、読み取り専用、直接 `ByteBuffer` からの定義と、定義後のバッファ位置も照合した。

<a id="scope-regex"></a>

**✅ Java 8・11・17・21・25 の文字プロパティを比較済み。** 一般カテゴリ、Java 識別子、鏡映文字、表意文字、単語境界の判定は対象 JDK の `Character` データを使う。単独のサロゲートは `Cs` と `C` に含む。Java 8 の `C` は未割り当て文字を含まない。各版の OpenJDK の `Character.java` から [ブロックと文字体系の表](../tools/regex-blocks.py) を生成し、Java 21・25 には [絵文字の表](../tools/RegexEmoji.java) も用意した。[データ検査](../tests/VerifyRegexUnicode.java) で各版の全 1,114,112 コードポイントのブロックと文字体系を照合した。例えば Ahom の終端は Java 11・17 で U+1173F、Java 21・25 で U+1174F となる。

**✅ 正準等価、引用と構文エラーを比較済み。** [`Pattern.CANON_EQ`](../src/runtime_cli/archive/regex/canonical.rs) は Java 11 以降の通常のリテラルで正準分解後の長さから入力範囲を決め、検索位置とキャプチャを元の UTF-16 列上に保つ。文字クラスは先に NFC へ変換する。Java 8 では正準分解後に結合文字の直後の文字も含めて候補を作る。引用・エスケープや例外の `getPattern()` で展開結果が見える場合も処理順を再現する。展開は一組につき最大256候補、式全体で探索を16,384回までに制限する。上限を超えた場合は入力の正規化による照合に戻るため、極端な式での例外や引用結果までの一致は保証しない。

[比較スクリプト](../tests/compare-regex-unicode.sh) は `tools/low-load bash tests/compare-regex-unicode.sh` の引数に参照 JVM の `java` のパスを複数指定できる。上記のデータ検査と、[文字プロパティ](../tests/fixtures/RegexCharacterProbe.java)、[正準等価](../tests/fixtures/RegexCanonicalProbe.java)、[引用と構文エラー](../tests/fixtures/RegexCanonicalSyntaxProbe.java) の Wasm 比較を5版で実施した。128個の結合文字を含む入力、エラー位置、説明、展開後の式、`hitEnd()` を含む。

`Pattern`、`Matcher`、`String` の正規表現操作、NIO の `PathMatcher` は Rust の同じエンジンを使う。キャプチャ、先読み・後読み、後方参照、量指定子、領域、UTF-16 の検索位置、置換、分割を Java 8・11・17・21・25 で照合した。ストリームと関数による置換は [比較試験](../tests/compare-regex-streams.sh) を参照。[Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) · [Matcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html)

**✅ 正規表現の文字名と書記素境界**　[比較テスト](../tests/fixtures/RegexUnicodeEscapeProbe.java)の 31 ケースを OpenJDK 8・11・17・21・25 と照合した。`\N{文字名}` は対象バージョンの文字名表を使い、`\b{g}` は Java 11 の隣接文字による判定と Java 17 以降の書記素境界判定を切り替える。Java 8 の構文エラー、結合文字、絵文字、国旗、透過境界、選択と反復を含む検索の `hitEnd()` と `requireEnd()` を確認した。再検証は `bash tests/compare-runtime.sh --regex-unicode-escapes`。

**✅ Matcher の文字列表現とグループの読み出し**　[比較テスト](../tests/fixtures/RegexMatcherTextProbe.java)を OpenJDK 8・11・17・21・25 と照合した。検索前後、範囲変更、パターン変更、空一致、可変入力とスナップショット、独自の `CharSequence.subSequence()` の呼び出し回数と例外を確認した。Java 25 では検索・ストリーム・関数置換・名前付きグループの既存テストも通過し、仮想クラスの宣言は 4 型・73 メソッド・9 フィールドで一致した。

第25節の `--keep-assertions` で検査を保持した場合は、`-ea`、`-da`、`-esa`、`-dsa` を実行時に適用する。クラス、最も具体的なパッケージ、定義ローダー既定値の優先順位と、初期化済みクラスにおける `assert` の固定を Java 8・11・17・21・25 で照合した。Spring Boot レイアウトでは Java 11・17・21・25 でシステムローダーとアプリケーションローダーの設定が独立することを確認した。[アサーションの起動オプション](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html#standard-options-for-java)

<a id="scope-boundaries"></a>

`BreakIterator` の文字・単語・改行・文の境界は、対象 JDK から抽出した境界表とタイ語辞書を使って Rust で計算する。Java 21・25 の書記素クラスタ、`StringCharacterIterator`、サブレンジの UTF-16 位置、双方向走査を Java 8・11・17・21・25 で比較した。[BreakIterator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/BreakIterator.html)

**✅ 終端処理と StringCharacterIterator の入力差し替えを比較済み**　`tools/low-load bash tests/compare-runtime.sh --break-iterator` で OpenJDK 21・25 と比較した。[規則ベースのイテレーター](../src/wasm/bytecode/text/boundaries.rs) は、指定された CharacterIterator が終端位置を拒否するか、終端手前に移動するときだけ専用のカーソルを使う。IllegalArgumentException 以外の例外は伝播させる。StringCharacterIterator の文字列が更新されたときは次の走査時に境界を作り直し、指定された位置を保つ。Java 21・25 の書記素の境界は OpenJDK と同様に BreakIterator.setText で確定する。外部 BreakIteratorProvider の選択と一覧の結合は [java.text.spi](#scope-spi) で比較した。

**✅ アプリ独自の CharacterIterator の入力差し替えを比較済み**　規則ベースのイテレーターは、操作ごとに現在の範囲を問い合わせる。前後 16 UTF-16 コード単位から読み始め、逆方向の規則で安全な再走査位置を探し、前方の境界が確定するまで必要に応じて[読み取り範囲](../src/runtime_cli/archive/break_iterator/window.rs)を広げる。`BreakIterator.setText` を呼び直さずに `ab cd` を `a bcd` に変更すると次の単語境界は 1、`x z abc` に変更すると終端は 7 になる。[比較テスト](../tests/fixtures/BreakIteratorProbe.java)で同じ長さの変更、伸縮、空文字列、長い単語、補助文字、部分範囲の前後移動と位置指定を Java 8・11・17・21・25 で照合した。

<a id="scope-formats"></a>

`MessageFormat` は Rust で UTF-16 のパターンを解析し、数値、`choice`、`date`、`time` の処理を行う。[日時の比較](../tests/fixtures/MessageDateProbe.java) では、明示した日時書式はパターン適用時のタイムゾーンを保持し、書式を省略した `Date` は出力時の設定を使う。解析には `SimpleDateFormat` と共通の処理を使い、`Date` と解析終了位置を返す。Java 25 の [短縮数値の比較](../tests/fixtures/MessageCompactProbe.java) では `compact_short` と `compact_long` の表記、解析位置、丸め境界、`toPattern()` を7ロケールで確認した。`bash tests/compare-runtime.sh --message-format` は OpenJDK 8・11 で各5件、17・21 で各7件、25 で11件が一致した。複数の書式が同じ日時パターンに対応する場合、`toPattern()` は 21 以前では既定の書式を、25 では `FULL` から始まる列挙順を優先する。Java オブジェクトの文字列化は Wasm 内で仮想呼び出しする。数値の記号と既定書式は対象 JDK から抽出したデータを使う。[MessageFormat](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/MessageFormat.html)

**属性付きイテレーター** [MessageAttributeProbe](../tests/fixtures/MessageAttributeProbe.java) で `MessageFormat.Field.ARGUMENT`、`NumberFormat.Field`、`DateFormat.Field` の属性、範囲と集合による範囲検索、複製後の独立したカーソル位置を比較した。出力の UTF-16 位置に合わせて属性を記録し、連続する同じ属性値は一つの範囲にまとめる。入れ子の `choice` では外側の引数番号を残し、内側の数値属性を保持する。書式の取得後も数値と日時の属性が残る。[独自イテレーターの比較](../tests/fixtures/MessageCustomAttributeProbe.java) では OpenJDK 8・11・17・21・25 と一致した。子の属性キーと値は WasmGC 内で参照を保ったまま取り込み、引数番号は親を優先する。部分範囲、空文字、元データの変更、同じ属性が連続する引数、範囲内外の Annotation を確認した。独自イテレーターの空でない出力がある場合のみ、結合結果を AttributedString に変換する。

**サブフォーマッターの取得・設定** [MessageSlotsProbe](../tests/fixtures/MessageSlotsProbe.java) で出現順と引数番号による取得・設定の6メソッドを比較した。返す配列は毎回複製し、要素の書式オブジェクトは共有する。明示的な `null`、独自の `Format` による出力と解析、`clone()` 後の独立性、`applyPattern()` による初期化、`toPattern()` への変更反映を確認した。管理配列は取得・設定時に初めて割り当てる。日時書式はパターン適用後に既定のタイムゾーンを変更してから取得しても元の時刻を保ち、複製側のタイムゾーン変更は元に波及しない。Java 8 の `setFormat` は内部配列の容量、11 以降は出現数で上限を判定する。[MessageChoiceProbe](../tests/fixtures/MessageChoiceProbe.java) は `ChoiceFormat` の選択、再設定、解析、入れ子のメッセージ、Java 25 の波括弧の引用を扱う。[MessageAdapterProbe](../tests/fixtures/MessageAdapterProbe.java) は Java 25 のリスト、日時、短縮数値の書式を単独で使う場合と別のメッセージに設定する場合を扱う。比較は `tools/low-load bash tests/compare-runtime.sh --message-format` で実行する。

**Java 25 の日時書式** [MessageTemporalProbe](../tests/fixtures/MessageTemporalProbe.java) は ISO と RFC の定義済み書式15種類と `dtf_date`、`dtf_time`、`dtf_datetime` を対象とする。日時パターンは構築時に解析し、言語別の定義済み書式には指定ロケールを、独自パターンには OpenJDK 25 と同様に既定の書式ロケールを使う。年をまたぐ週、東京の時差、ナノ秒、解析後の `TemporalAccessor` のフィールド、無効な日付での null と読み取り位置を比較した。書式が一致しなかった場合と、読み取った日付が実在しなかった場合を区別する。

**Java 25 のリスト書式** [MessageListProbe](../tests/fixtures/MessageListProbe.java) で `list`、`list,or`、`list,unit` の `List` と参照配列、数値と null、空リスト、不正な型を比較した。地域ごとの書式は [JDK 25 から抽出](../tools/MessageListPatterns.java) して重複を除いて140組に集約し、ランタイムに格納する。JDK 25 を PATH に置いて [tools/low-load bash tests/compare-message-lists.sh](../tests/compare-message-lists.sh) を実行し、データの再生成と1,157言語タグの照合に成功した。各タグで3種類の書式、2・3・5要素の出力と解析、読み取り位置、`toPattern()` を確認した。対象は `MessageFormat` 内で使用する書式で、独立した `java.text.ListFormat` の全 API は含まない。

**✅ ResourceBundle の言語コード別名と形式の優先順位を比較済み** `bash tests/compare-runtime.sh --bundle-language` で Java 8・11・17・21・25 の OpenJDK と照合した。ヘブライ語・インドネシア語・イディッシュ語の旧名と新名、通常検索、Control 指定、`newBundle` の直接呼び出し、パッケージ変更、未知の形式の例外を確認した。`://` を含む名前は `toResourceName` で変換できるが、プロパティ検索と更新判定はローダーに委譲しない。

<a id="scope-extensions"></a>

**✅ Java 8 のインストール済み拡張を読み込み、比較済み**　[指定方法](../README.md#java-8-installed-extensions) は `compile` とアーカイブの `run` で `-Djava.ext.dirs=PATHS` を渡す。ビルド環境の JDK を暗黙に探索せず、指定したディレクトリ順、各ディレクトリ内ではファイル名順に JAR・ZIP を取り込む。同じ実体の重複を除外し、クラスとリソースをシステムローダーより先に親ローダーで解決する。`ServiceLoader.loadInstalled` と Java 8 の `ResourceBundleControlProvider` は拡張側の登録を使用する。

[OpenJDK 8 との比較](../tests/compare-java8-extensions.sh) で、アプリと重複するクラスとリソース、親から子への参照制限、仮想クラスファイル、サービスの列挙順、バンドルの選択、拡張ディレクトリ移動後の実行を検証した。Java 11 向けでは変換時に指定を拒否する。アーカイブの単体テストで Spring Boot と WAR に拡張を追加した場合の探索順と既存ライブラリの ID も検証した。

**✅ ResourceBundleControlProvider のクラスパス登録を比較済み** `bash tests/compare-runtime.sh --bundle-control-provider` で Java 8・11・17・21・25 の OpenJDK と照合した。Java 11 以降での一括生成、登録順、最初の非 null の選択、キャッシュ命中時の再照会、明示した Control の優先、独自ローダーと例外を検査した。Java 8 はアプリの JAR 内の登録を使わない。Java 25 の `bash tests/compare-bundle-providers.sh` では名前付きモジュールからの検索で Control プロバイダーが初期化されないことも確認した。

**✅ AbstractResourceBundleProvider の代表例を比較済み** `bash tests/compare-abstract-bundles.sh` で Java 11・17・21・25 の OpenJDK と照合した。2 個のモジュールを単一の Wasm に変換し、元の JAR を移動して実行した。既定のプロパティ検索、形式配列のコピーと検証、クラスとファイルの優先順位、プロバイダーの所属モジュールへの限定、`toBundleName` のオーバーライド、親からの値の継承、ヘブライ語の旧名と新名のバージョン差を確認した。

**✅ 名前付きモジュールの ResourceBundleProvider を比較済み** `bash tests/compare-bundle-providers.sh` で Java 11・17・21・25 の OpenJDK と照合した。アプリと翻訳プロバイダーを別々の JAR からコンパイルし、元の JAR を移動して Wasm を実行した。`uses` の有無、同一モジュールでの提供、ファクトリーとコンストラクターによる生成、候補間でのインスタンス共有、プロパティの親、キャッシュ削除、`getBaseBundleName()` を確認した。

**✅ ResourceBundle のモジュール指定を比較済み** `bash tests/compare-module-bundles.sh` で Java 11・17・21・25 の OpenJDK と照合した。配備した 2 モジュール間で、クラスとプロパティファイルの親子関係、限定・無限定 opens、exports のみのパッケージ、非公開パッケージ、無名モジュール経由の検索、呼び出し元とローダー別のキャッシュ削除を検証した。コンパイル後は両 JAR を移動して Wasm 単体で実行した。

**✅ ResourceBundle の明示ローダー検索とキャッシュ削除を比較済み** `bash tests/compare-runtime.sh --bundle-loader` で Java 8・11・17・21・25 を比較した。クラスとプロパティファイルの併用、既定言語へのフォールバック、検索失敗のキャッシュ、ローダー指定時の削除範囲、引数なしの `clearCache()` の Java 8 と 11 以降の違いを確認した。

**✅ Control 指定の有無をまたぐキャッシュ共有を比較済み** `bash tests/compare-runtime.sh --bundle-cache` で Java 8・11・17・21・25 の OpenJDK と照合した。クラス形式とプロパティ形式の検索順、同一インスタンスの再利用、検索失敗の共有、独自ローダーの分離、期限切れ、引数なしの `clearCache()` のバージョン差を確認した。指定ロケールと親のキャッシュが有効な場合に `getFormats` を呼ばないことも検査した。Java 25 ではローダー、モジュール、Control の個別比較も通過した。

**✅ Control 指定時の期限付きキャッシュを比較済み** `bash tests/compare-runtime.sh --bundle-control` で Java 8・11・17・21・25 の OpenJDK と比較した。期限切れ時の `needsReload`、同じインスタンスの再利用、再生成、親変更時の子の再構築、検索失敗後の再試行、JAR エントリーの更新時刻判定、プロパティの再読み込みを確認した。Java 25 では `--bundle-loader` と `bash tests/compare-module-bundles.sh` も通過した。

**✅ ResourceBundle.Control の代表例を比較済み** `bash tests/compare-runtime.sh --bundle-control` で Java 8・11・17・21・25 の標準形式、候補ロケール、フォールバック、独自の `newBundle` と `TTL_DONT_CACHE` を照合した。中国語の文字体系から地域を補うタイミングは Java 8 と 11 以降で切り替える。

<a id="scope-bundles"></a>

**文字体系と地域の切り替え**　[キャッシュ比較](../tests/compare-bundle-script-parent.sh)で、既定ロケール、明示ロケール、ローダー指定、Control 指定の4経路を OpenJDK 8・11・17・21・25 と照合した。文字体系だけを指定した検索では候補順を確認し、親が異なる場合に限り子を再作成する。既存の参照と、同じ地域で繰り返す検索の同一性を確認した。

`getBundle` の名前・ロケール指定は、呼び出し元のアーカイブを検索する。アーカイブのクラス形式と `.properties` 形式の検索、親へのフォールバック、キャッシュ、構築失敗時の例外を Java 8・11・17・21・25 で照合した。[残課題「ResourceBundle」](#todo-bundles)。[ResourceBundle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ResourceBundle.html)

**キャッシュの回収と初期化**　[比較スクリプト](../tests/compare-runtime.sh) の `--bundle-cache` で Java 8・11・17・21・25 の4本、計20件が一致した。Java 25 では `--bundle-control` と `--bundle-loader` の3本も比較した。[ソフト参照の検証](../tests/fixtures/BundleSoftProbe.java) は通常の GC 後にキャッシュが有効なことを確認し、javawc ではさらに割り当てによる回収と再読み込みを検査する。キャッシュ行自体をソフト参照の所有者とし、検索失敗を表す空の行と回収済みの値を区別する。[並行初期化と再入](../tests/fixtures/BundleInitProbe.java) は二つのファクトリー呼び出しを待ち合わせ、キャッシュ有効時には先に登録したオブジェクトを共有する。`TTL_DONT_CACHE` 指定時は別々の値を返す。協調実行で検証し、複数 CPU での同時更新は[ゲスト Java の並列実行](#todo-workers)に含める。

**JDK 内部バンドルの調査**　[直接検索](../tests/fixtures/BundleInternalProbe.java) を OpenJDK 8・11・17・21・25 のクラスパスで実行した。調査した8種類は Java 8 で取得でき、11 以降では `MissingResourceException` になった。原因の有無は版と検索履歴で異なる。Java 8 の対象8種類とその翻訳は参照環境で42クラス、元のクラスファイル合計282,264バイト。これは javawc のバイナリ増加量ではない。ログレベル、通貨、地域、時間帯名には既存の表があり、データを追加する前に対応するキーと値を照合する。

### `Proxy.newProxyInstance` のプロキシ型を事前生成する

プロキシ型、`Method` のメタデータ、呼び出しをハンドラへ渡すメソッドは、javawc がインターフェースの宣言から直接生成する。JDK 未導入の受け入れ試験では、登録したインターフェースを通した呼び出しがハンドラに届き、その戻り値が呼び出し元に返ることを確認する。

1. **✅ 完了** 到達したクラスファイルの `new Class<?>[] { A.class, B.class }` に相当する初期化から、インターフェースの順序を収集する。実行時に組み立てる列は、`META-INF/native-image/` 配下の `proxy-config.json` または `reachability-metadata.json` の `reflection[].type.proxy` で登録できる。条件付きの登録も事前生成の候補に含める。Java 25 の OpenJDK と、リテラルで列を作る場合と、別メソッドで配列を組み立てて両形式のメタデータから列を登録する場合を照合した。[型生成](../src/wasm/bytecode/proxy.rs) · [GraalVM のメタデータ](https://www.graalvm.org/latest/reference-manual/native-image/metadata/#reflection)
2. **✅ 完了** `Proxy.newProxyInstance(loader, interfaces, handler)` は、渡されたハンドラーを持つインスタンスを返す。事前生成されたクラスが見つからない場合は、実行時のインターフェース列から WasmGC クラスを生成してファクトリを登録する。各メソッドは `handler.invoke(proxy, method, args)` に転送する。[実行時のプロキシ生成](../src/runtime_cli/archive/dynamic_classes/proxy.rs) · [InvocationHandler](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/InvocationHandler.html)
3. **プロキシの動作を検証して Spring につなぐ。** 同じ列に異なるハンドラを渡した場合のクラス同一性と呼び先、同一シグネチャを持つインターフェースの順序と `Method` の宣言元、引数なしの `args == null`、プリミティブの boxing・unboxing、宣言外の検査例外のラップを試験する。`equals`・`hashCode`・`toString` の転送、`Proxy.isProxyClass` と `Proxy.getInvocationHandler` の結果も照合する。次の結合試験は Spring の JDK プロキシ経路で、外部からの呼び出しで advice が一度動き、委譲先の `this` 経由の自己呼び出しでは再実行されない例とする。手書きプロキシではこの回数を確認済みで、Spring 本体との接続は実装後に検証する。[Spring AOP のプロキシ仕様](https://docs.spring.io/spring-framework/reference/core/aop/proxying.html)

### Spring 同梱の CGLIB API で具象クラスをプロキシ化する

**業務インターフェースを持たない Bean も、その具象型のまま注入して advice を適用できるようにする。** 最初の結合対象は Spring Framework 6.2.0 の `ProxyFactory.setProxyTargetClass(true)` とする。Spring が呼ぶ `org.springframework.cglib.proxy` の API を javawc がソース互換で提供し、既存の `spring-aop` のソースから使う。プロキシの基底クラスと追加インターフェースをビルド入力で指定し、型レイアウト確定前に通常の WasmGC サブクラスを生成する。実行時には Spring が対象 Bean と advice を選べる。JDK、JVM バイトコード生成、実行時のクラス定義は不要になる。[Spring の CglibAopProxy](https://github.com/spring-projects/spring-framework/blob/v6.2.0/spring-aop/src/main/java/org/springframework/aop/framework/CglibAopProxy.java)

| Spring が使う操作 | javawc で実現する動作 |
|---|---|
| `Enhancer.createClass()`、`CallbackFilter` | クラスを要求された時点でフィルターを評価し、基底クラス、ローダー、追加インターフェース列、コールバック型とメソッドへの割り当てに適合する生成済みクラスを返す。`SpringProxy` など Spring が追加するインターフェースとクラスの命名規則を保つ。未登録の構成には必要な型と設定を示す。 |
| `Factory.setCallbacks()`、`MethodInterceptor`、`Dispatcher`、`NoOp` | コールバックはプロキシのインスタンスごとに設定する。各メソッドはフィルターが選んだ処理へ進み、advice の順序や対象への委譲には Spring の既存実装を使う。対象メソッドの `Method` と反射呼び出しには前項のアダプターを共用する。 |
| `MethodProxy.invoke(target, args)` と `invokeSuper(proxy, args)` | 前者は指定した対象上でメソッドを呼ぶ。後者はプロキシ自身をレシーバーとして親の実装を直接呼ぶ。転送先、自分自身への仮想呼び出し、引数・戻り値・例外を保つ。[MethodProxy](https://docs.spring.io/spring-framework/docs/current/javadoc-api/org/springframework/cglib/proxy/MethodProxy.html) |
| Objenesis を使うインスタンス生成 | 生成済み AOP プロキシに限り、WasmGC オブジェクトを確保してコールバックを設定する。対象 Bean のコンストラクタを二度呼ばず、引数付きコンストラクタしかない Bean も扱う。通常の `Enhancer.create()` で指定されたコンストラクタを呼ぶ経路は別に持つ。[Spring の生成手順](https://github.com/spring-projects/spring-framework/blob/v6.2.0/spring-aop/src/main/java/org/springframework/aop/framework/ObjenesisCglibAopProxy.java) · javawc の確保とコンストラクタ呼び出し |

小さな試作で `Enhancer` と `MethodInterceptor` の必要なシグネチャを用意し、具象クラス `Service` のサブクラスをあらかじめ生成した。`Service` 型で `outer()` を呼ぶと、内部の `this.inner()` を経て両経路とも **42** が返った。コールバック回数は、親実装をプロキシ上で呼ぶ `invokeSuper` で **2回**、別の対象インスタンスに委譲すると **1回**。現行 javawc と Wasmtime で確認したのはこの呼び分けまでである。

Spring 本体と接続する段階で、固定した版の AOP 生成戦略を上のファクトリに対応付ける。Spring のコールバックと advisor チェーンが使う `Method.invoke`、メソッド検索、依存ライブラリのソースもコンパイルできることが前提になる。利用者が独自のバイトコード変換を渡す `GeneratorStrategy` は初期の互換範囲外とする。

**受け入れ試験**は、JDK 未導入環境で実際の Spring の `ProxyFactory` に引数付きコンストラクタを持つ Bean と advice を渡し、返ったプロキシを具象型にキャストして呼ぶところまでとする。コンストラクタの副作用と外部呼び出しの advice が各1回であること、自己呼び出し、例外伝播、異なる advice を持つ2インスタンス、`AopUtils.isCglibProxy` の結果を確認する。`final` クラスの拒否、`final`・`private` メソッドが横取りされないことも試す。[Spring のプロキシ規則](https://docs.spring.io/spring-framework/reference/6.2/core/aop/proxying.html)

次の対象は `@Configuration(proxyBeanMethods = true)` とする。こちらは強化した設定インスタンス上で `@Bean` 間の呼び出しを受け、生成中のファクトリメソッドは `invokeSuper`、既存 Bean の取得は `BeanFactory` に振り分ける。Spring 専用の生成処理で `BeanFactory` の保持フィールドと静的コールバック登録を用意し、別の `@Bean` メソッドから参照した singleton がコンテナから取得したものと同一になることを結合試験にする。[Spring の ConfigurationClassEnhancer](https://github.com/spring-projects/spring-framework/blob/v6.2.0/spring-context/src/main/java/org/springframework/context/annotation/ConfigurationClassEnhancer.java)

## 28. 呼び出し側が観測する結果から、必要な計算を逆向きに決める

第26節では、どの実装が呼ばれるかを生成元から追った。逆方向にも情報を使える。呼び出し側が必要とするものが「符号化後のサイズが上限を超えたか」「破棄する直前に何件書けたか」「整列後の先頭値」のいずれかなら、元の API と同じ答えを少ない計算で出せる。以下の三案は、入力データが実行時まで分からなくても適用条件を判定できる。

### パス解決の中間配列を減らす

**旧案は見送り。** 旧試作の `UnixFileRuntime.validate` は UTF-8 に変換したバイト数だけを調べていた。現行の [ファイル操作](../src/runtime_cli/archive/filesystem.rs) はマウント先の解決に変換後のバイト列を使う。事前の長さ計算を追加すると文字列を余分に走査する。

**現行実装での対応。** 絶対パスは入力の UTF-16 を借用し、相対パスは作業ディレクトリの変換・重複区切りの除去・子の連結を一つの配列で行う。ファイル名と親の切り出しも部分列を直接ゲストへ渡す。子の区切りや不正な UTF-16 をこの段階で書き換えず、従来の NUL 検査、変換失敗、マウント境界を維持する。

### 破棄するまで長さしか観測されないバッファは、書き込み件数だけを持つ

旧試作の `ByteArrayBuffer` は1,024バイトから始まり、満杯なら倍の配列にコピーする。対象は次のような呼び出し元である。ByteArrayBuffer

```java
for (int i = 0; i < n; i++) b.write(next(i));
int count = b.size();
b.clear();
b.write(99);
return consume(count, b.toByteArray());
```

`clear()` の前に外部が利用する値が長さだけなら、各 `next(i)` を実行し、正常に戻ったときだけカウンタを増やす。例外ハンドラで `size()` を読む場合も、失敗した1件を含めない正しい値を返せる。clear 後に書く 99 と最終スナップショットは通常どおり実体化する。同じバッファであっても、実行区間ごとに必要な表現を変える例である。

| 4,096件の正常書き込みと、clear 後の1件 | `byte[]` の確保数 | 確保した要素領域の合計 |
|---|---:|---:|
| 現行バッファをそのまま使用 | 4 | 7,169 B |
| clear 前はカウンタ、後は現行バッファを使用 | 2 | 1,025 B |
| clear 前に内容も取り出す対照経路 | 5 | 11,265 B |

最後の行では元の表現を使い、破棄前の末尾バイトも返り値に反映した。6通りの反復数、4通りの引数の例外位置、スナップショットの有無の48組で、書き込み済み件数・引数の評価回数・観測したバイトを JDK と照合した。パス検証を含む計243入力を各2版で実行し、計数版 Wasm と計数なしの最適化済み AOT でも全486結果が一致した。

**旧試作専用の変換は見送り。** 現行のランタイムにこの内部クラスはない。[ByteArrayOutputStream](../src/wasm/bytecode/documents/streams/byte_output.rs) はサブクラスからバッファが見え、`writeTo` でも配列を渡す。単に `size` と `reset` が続くことだけを根拠に書き込みを省くと、別名や例外経路から観測する内容が変わる。上の確保量は旧試作の値である。

### 整列結果の先頭しか使わない場合は最小値を直接求める

`int[] t = a.clone(); Arrays.sort(t); return t[0];` では、コピーを公開せず、観測する要素は先頭だけである。呼び出し元までこの条件を証明できれば、`a[0]` を初期値にして整数最小値を1回の走査で求められる。入力長に比例する作業配列が消え、比較回数は空でない配列でちょうど `n - 1` 回になる。初期値を `a[0]` にすることで、空配列と null の例外も区別できる。[Arrays.sort](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html#sort(int%5B%5D))

**実装・比較済み。** [コンパイラ](../src/wasm/bytecode/lower/minimum.rs) は静的メソッド内で上記の命令列が完全に一致する byte・short・char・int・long 配列を対象とする。スレッド切替が可能な場合、null、空配列では元の処理を保つ。浮動小数点、コピーの公開、独自の比較器は対象外。[比較テスト](../tests/fixtures/SortedMinimumProbe.java) と通常整列の2プローブを OpenJDK 8・11・17・21・25 と照合した。

[通常の整列](../src/runtime_cli/archive/array_order.rs) も int・long・float・double の要素単位の読み書きを範囲単位に変更した。4,096 要素の int 配列で、同じ Wasm の既存配列へのコピー＋整列は **10.20 ms → 0.714 ms**。変更後のランタイムで複製＋整列＋先頭取得は **852 µs**、単走査は **3.78 µs**、試験用 Wasm は 110 B 増えた。いずれも開発ビルドで50回ずつ計測し、最初の2組を除いた中央値。

**✅ リリース版のコピーと整列を比較済み** [測定スクリプト](../tests/measure-array-sort.sh) で同じ Wasm と同じ 4,096 要素の int 配列を使い、整列時の読み書きだけを要素単位に戻した比較用ランタイムと範囲単位の実装を比較した。確保済み配列へのコピーと整列は **802.21 µs → 24.04 µs（約97.0%短縮）**。同一 CPU に固定し、各方式で50回ずつ10組のうち最初の2組を除き、正順と逆順を合わせた16組の中央値を求めた。開始順を入れ替えて3回測定した中央値を示す。全試行で抽出値の合計と整列後の配列のハッシュが OpenJDK 25 と一致した。

## 29. 型判定とリフレクションの検索表を最終リンク時に作る

アーカイブのリンク時にクラスリテラルや検索名の文字列リテラルを追跡し、リフレクションの呼び出しから実際に候補となる宣言だけを登録する。公開メンバーの検索には親クラスとインターフェースを含め、両方の値が実行時に決まる呼び出しでは汎用検索を残す。反射先のメソッドから新しい検索が見つかった場合も、既存のメンバー ID と宣言順を保って候補を広げる。[呼び出しのリンク](../src/wasm/bytecode/link.rs) · [メンバーの登録](../src/wasm/bytecode/reflection.rs)

実行時まで `Class<?> target` と `Class<?> source` のどちらも分からなくても、配布する型の集合が決まれば、`target.isAssignableFrom(source)` の答えは型の組ごとに決まる。第11節のコンパイラ内の階層キャッシュ、第12節の固定インターフェースに対する `instanceof` に加え、**実行時に二つの型を受け取る処理**にも使える。以下は現行の生成 Wasm を手で変換した比較である。[Class の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#isAssignableFrom(java.lang.Class))

### 現行の実装

- [型の代入判定](../src/wasm/bytecode/resource/class_type.rs) はリンク後の各型について、親クラスと実装インターフェースの ID 列を持つ。少数の親を持つクラスが多いため、全組み合わせのビット表を常に用意する案は見送った。同一ミラー、配列の要素型、プリミティブ、Object の判定を先に行い、残る関係は実行時登録済みの階層とリンク済みの表を使って解決する。
- [検索・列挙表](../src/wasm/bytecode/reflection/class_lookup.rs) は公開限定・宣言限定などの条件ごとに対象のメンバーだけを登録する。型の代入判定も含め、表中の最大値が 255 以下なら8ビット、65,535 以下なら16ビットの符号なし読み出しを選べる。リンク済みの配列型だけを使い、オフセットや負の失敗マーカーを含めて収まらなければ32ビットのままにする。
- [共有ミラーの索引](../src/wasm/bytecode/link/shared_mirrors.rs) は、非配列型の ID の上位部分からローカル添字＋1 を引く。0 は欠番。配列とプロキシには従来の経路を残し、表の費用が比較列の削減量に見合わない場合も従来の検索を使う。表の初回生成と保持メモリが必要になる。

**検証結果。** `bash tests/compare-runtime.sh --class-types` で [標準型と配列](../tests/fixtures/ClassTypeProbe.java) を OpenJDK 8・11・17・21・25、[異なる定義ローダーと隠しクラス](../tests/fixtures/CrossImageTypeProbe.java) を 17・21・25 と照合した。`String` と `String[]` から `Serializable` と `Serializable[]` への代入は両方とも true。Java 25 の前者の Wasm は変更前 **1,424,993 B**、検索表の幅選択後 **1,405,815 B**、共有ミラーの索引化と判定順の変更後 **1,340,067 B**。16型の全組み合わせを各10,000回調べた結果も OpenJDK と一致した。並行ビルド中のため速度の比較値は採用していない。分割 JAR・WAR、分岐を含む反射、反射キャッシュの比較も通過した。

以下の試作値は旧実装との比較である。

### 型の代入可能性を共有ビット表で調べる

旧試作の `type_assignable` は型タグの一致と配列の次元数を先に処理し、基底型の判定に進むと、コピー元の型ごとに分岐して代入先候補との比較を OR でつなぐ。このヘルパーは反射のほか、参照配列のストア検査にも使われる。派生クラスを96個加えた例では、基底型判定に123個の分岐と延べ406個の代入先候補が生成された。代入判定 · 配列ストア · 反射からの呼び出し

比較版は同一タグ、プリミティブ、次元の異なる配列、`Object`・`Cloneable`・`Serializable` の既存の処理を維持した。残りの判定では、代入元の基底タグから行番号を引き、代入先に対応するビットを読む。同じ基底クラス・インターフェース群へ代入できる型は行を共有する。この例では空の行を含む17種類にまとまり、行番号とビット表の要素領域は合計485 B だった。表は型ごとに共有し、Java オブジェクトへのフィールド追加は不要である。型数が多く関係が疎なら、行ごとの短い ID 列や、通常クラスのサブツリーを深さ優先順の区間で表す方式ともサイズを比較する。インターフェースの多重継承には別の判定が要る。タグの表現 · [Java の配列の部分型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-4.html#jls-4.10.3)

**型の完全性はサイズ・速度より先に検査する。** 追加 JAR なしの旧 CLI で、`Serializable.class.isAssignableFrom(String.class)` と `Serializable[].class.isAssignableFrom(String[].class)` は false、OpenJDK 25.0.2 では両方 true だった。生成済みの関係をそのまま表にしても、この差は残る。比較用の表に **String が Serializable を実装するという関係を1件**加えると、同じ配列ルールで両方直った。実装時は型情報の供給元を修正し、反射、キャスト、参照配列ストアから同じ関係を参照する。[String の実装インターフェース](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) · 型階層

### 型タグから既存の Class オブジェクトを直接引く

旧試作の静的な `mirror_by_tag` は、タグごとに比較し、一致したら既存のクラス表からミラーを返す。比較版は次元0のタグに対し、`tag >>> 8` から「既存表の添字＋1」を引く。0を未登録とし、登録があれば従来と同じ `Class` 参照を返す。96派生クラスの例では次元0の145タグを149 B の索引で扱い、配列の23タグは既存方式に残した。動的に生成する配列ミラーには、要素型の検索だけを高速化し、次元ごとのミラーの生成とキャッシュを維持する設計が取れる。この動的生成経路は今回の計測対象外である。静的ミラー表 · 動的配列ミラー

| 96派生クラスを含む同一アプリ | 最適化後の core Wasm | x86-64 ネイティブ AOT |
|---|---:|---:|
| 旧試作の比較列 | 50,985 B | 435,584 B |
| 代入判定だけをビット表に変更 | 47,448 B | 435,640 B |
| 次元0のミラー検索だけを索引化 | 48,474 B | **419,224 B** |
| 両方を変更 | **44,934 B** | 427,448 B |

元の型関係を保った4版を同じ手順で再アセンブルし、Binaryen 130 の `-O2` と Wasmtime 51 の Cranelift `Speed` を使用した。表はテスト用正解データを含まない成果物全体の実バイト数。最小の AOT ファイルになったのはミラー検索だけを変更した版だった。Wasm の命令数やサイズの減少から、ネイティブ配布サイズの改善を推定しない。

同じ96派生クラスの成果物で、異なる型ペアの代入判定と、複数のオブジェクトに対する `getClass()` と期待するミラーとの同一性検査を各4,096回実行した。起動と事前コンパイルを除き、各版3回予熱・7回の中央値を、版の順序を変えて3組測った。代入判定は現行 **2.77–5.18 µs/件**、ビット表だけの版 **2.76–5.04 µs/件**。ミラーの同一性検査は現行 **259–496 µs/件**、ミラー索引だけの版 **256–310 µs/件**。併用版でもそれぞれ **2.68–5.74 µs/件**、**301–638 µs/件** とばらつき、今回の入力で一貫した高速化は確認できなかった。ミラー索引を先行させる根拠は、この測定で確認できたネイティブ配布サイズの削減である。

派生クラスを8・32・96個に変え、プリミティブ、菱形のインターフェース、クラス、1・2次元配列を含む36・60・124種類の `Class` を用意した。各構成の全順序対（1,296・3,600・15,376組）を JDK で評価し、最適化後の AOT 上で各判定ビットを照合した。元の型関係を保った版には各構成で上記の2件の差があり、その関係を加えた比較版は全組で一致した。null 引数の例外、`isInstance(null)`、配列ストアの成功と失敗、`getClass()` とクラスリテラルの参照同一性も検査した。別ローダーの同名型、共有 Component の別ビルド、実行時に生成される配列型については、索引の適用境界として別に検証する。[クラスの定義ローダーと同一性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3)

### 公開メンバーが少ないクラスは、該当する行だけを列挙する

旧試作の `getDeclaredFields0(true)` 向けの列挙では、既に公開フィールド数を使って返却配列をちょうどの長さに確保している。一方、記述子は全行を読み、各行の public フラグを検査する。最終リンク時に元のスロット番号を宣言順に並べておけば、公開フィールドが少ない型では該当行だけを読むことができる。反射メンバー表 · フィールドの列挙

フィールド64個のうち公開が `f3` と `f61` だけのクラスで試した。テスト用の最小の `Class`／`Field` 宣言を使い、実際の列挙ヘルパーに2要素の索引を加えた。公開限定で読んだ記述子行は **64行 → 2行**、全宣言を求めた場合は両版とも64行だった。返却配列長、生成した `Field` の元スロット、別クラスの列挙、呼び出し側が返却配列を書き換えた後の再列挙を AOT で照合した。JDK でも公開名の集合が `f3, f61` であることを確認した。索引が共有するのは内部のスロット番号だけで、呼び出し側の配列や反射オブジェクトのアクセス状態は独立させる。継承メンバーまで含める `Class.getFields()` には、その探索規則に合わせた処理が別途必要である。[Class のフィールド列挙](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getFields())

## 30. 文字列リテラルの生成時期・内容の利用・同一性をリンク時に決める

エラーメッセージを返す公開メソッドは残す必要があっても、エラーが起きるまでその `String` を作る必要はない。一方、複数のクラスから同じリテラルが見えるときは、最初にどこから要求されても同一の参照を返す必要がある。**同じ Java ヒープで正準となる文字列を誰が生成するか**と、**各呼び出しが文字列本体を必要とするか**を最終リンク時に決める。[JLS §3.10.5](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.10.5) · [JVMS §5.1](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.1)

### 長い低頻度リテラルを初回利用時に実体化する

**✅ データセグメントから初回だけ生成** [リテラル関数](../src/wasm/bytecode/standard.rs) はグローバルが null の場合に `array.new_data` と `struct.new` を実行し、以降は同じ参照を返す。以下は以前の表現での比較。

測定した組み込み UTF-16 表現では、各リテラルを不変の Wasm グローバルに置き、その初期値で各コード単位の `i32.const`、`array.new_fixed`、`struct.new` を実行する。ソース内で同じ値を何度使ってもプールには一つだけ入るが、一度も通らない分岐の文字列もインスタンス生成時に実体を持つ。§5 のデータセグメント案に加え、**格納方法と生成時期を個別に切り替えた**。試作では UTF-16 の内容を一つの passive data segment に置き、必要時に `array.new_data` で配列を作る。生成した `String` は ID に対応する参照スロットに保存し、2回目から同じ参照を返す。[文字列グローバルの生成](../src/wasm/strings.rs) · リテラルの参照 · [Wasm の配列命令](https://webassembly.github.io/spec/core/exec/instructions.html)

| 256 UTF-16 単位のリテラル64種を持つ core | 文字列を使わない入口で生成済みの対象 String | 最適化後 Wasm | ネイティブ AOT |
|---|---:|---:|---:|
| 元のグローバル初期値 | 64個 | 62,975 B | 776,688 B |
| データセグメントにまとめ、起動時に全件生成 | 64個 | 46,064 B | 162,000 B |
| 同じセグメントから初回利用時に生成 | 0個 | 45,744 B | 162,000 B |
| 初回生成と、下記のハッシュ専用経路を併用 | 0個 | 46,152 B | 162,016 B |

対象64種の文字配列の要素領域は、全件生成で32 KiB。初回生成版は起動時0 Bで、ID を順に `7, 7, 8, 63, 8` と参照しても実体は3組、要素領域は1,536 B だった。別途64個の参照スロットと配布物内の文字データを持つ。表の比較から、AOT ファイルの縮小は主に格納方法の変更に由来し、遅延化の効果は未使用文字列の実体に現れた。数値は手書き比較版、Binaryen 130 `-O2`、Wasmtime 51 Cranelift `Speed`、x86-64 Linux の結果である。Compact Strings 用レイアウト、総 RSS、全リテラルを必ず使うアプリでの損益は別に測る。 ファイルキャッシュが温まった状態で、新規プロセスの生成から文字列を使わない入口の終了までを交互に12回測った中央値は、元の版7.99 ms、セグメントを即時生成した版7.77 ms、初回生成版7.70 ms。今回の明確な差は対象の GC オブジェクト数と成果物サイズに現れた。

### 動的に選ばれたリテラルでも、内容ハッシュだけなら文字列を生成しない

**✅ 既知の文字列の hashCode をビルド時に計算** [リンク処理](../src/wasm/bytecode/link/literal_hash.rs) は UTF-16 コード単位で32ビットの桁あふれを保って計算する。直接の `ldc` で `intern` がリンクされていなければ、ハッシュのための実体化を省く。`intern` があれば呼び出し順を維持する。分岐の合流で32文字以上の候補が8個以下と分かる場合、選択済みの参照を各リテラルのグローバルと比較する。未選択の候補は生成しない。選択された文字列自体は実体化し、候補と一致しなければ通常の hashCode を呼ぶ。メソッド境界を越える動的選択は対象外。

`bash tests/compare-runtime.sh --literal-hash` は OpenJDK 8・11・17・21・25 と一致した。[内容と選択の比較](../tests/fixtures/LiteralHashProbe.java) に加え、[初回登録の順序](../tests/fixtures/LiteralHashInternProbe.java) を検査した。Java 25 向けに4,096文字の直接参照と2候補の切り替えを測定した。各4,000回を7組、実行順を逆にして2回測り各先頭2組を除くと、開発ビルドの中央値は直接参照が3,767→6.6 ns、2候補が3,777→10.9 ns。Wasm は143,246→143,301 B。

例えば `word(k)` が入力 `k` に応じて固定の64リテラルか null を返す場合、`word(k).hashCode()` の結果も有限である。64個の Java ハッシュを UTF-16 コード単位からビルド時に計算し、実行時は選択された ID で整数表を引ける。§11 の同じ参照への反復計算の省略に加え、**初めて使う値にも適用できる**。選択処理の副作用は保ち、試作では範囲外の ID に元の経路を使い、null レシーバーの例外を維持した。内容ハッシュの実装 · [String.hashCode](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#hashCode())

全64種のハッシュだけを要求した直後、通常の初回生成版は64組を実体化し、整数表を使う版は0組だった。NUL、非 Latin-1 文字、補助文字、孤立サロゲートを含む。JDK 25.0.2 を正解として、`charAt` の924入力とハッシュの66入力で、4版の最適化済み AOT の値と例外の種類が一致した。参照を保持した後の再取得、別のメソッドにある同じリテラル、`new String(s)` が内容は等しく別参照であることも検査した。

入力 ID を変えながら512回ハッシュを求めるループでは、元の版 **5.53–5.56 µs/件**、整数表を使う版 **13.7–16.3 ns/件**だった。3回予熱後7回の中央値を、実行順を逆にして2組取った。専用版では文字走査に加えて `word(k)` の分岐・呼び出しも消えている。一方、`charAt` を繰り返したときは元の版 **5.35–5.44 µs/件** に対し通常の初回生成版は **6.37–6.53 µs/件**。長い低頻度リテラルを先行対象とし、初期化直後から頻繁に読むものには即時生成を選べるようにする。任意の利用者が返す文字列、`System.identityHashCode`、内容ハッシュの衝突を区別する `equals` には、それぞれの観測結果を保つ処理を残す。

### 同じ Java ヒープへリンクする JAR 間でリテラルを一元化する

別々にコンパイルした呼び出し側と供給側の両方に `"alpha"`、`"Aa"`、`"BB"` を置いた。`--module` で同じヒープに接続し、双方に互換な `Object` シグネチャで受け渡すと、**供給側から取り直した参照との比較と、渡した参照をそのまま返す往復は成功したが、呼び出し側の同内容リテラルとの `==` は偽**になった。逆方向に渡して供給側のリテラルと比較しても偽だった。JDK の同じ二クラスでは両方向とも真。手書き比較版で両側が共通の生成元を使うと、3文字列すべてで JDK と一致し、同じハッシュの `"Aa"` と `"BB"` は別参照のままだった。通常の core リンクと事前コンパイル済み core の両方で照合した。別コンパイルのリンク規約 · リテラルの索引

実装順は、まず供給元を固定するリンクで、各モジュールのローカル ID を **UTF-16 全列で等値を確認した共通 ID** に対応付ける。次に、動的に接続するモジュールでは、インスタンスを公開する前に同じプールへ登録する。並行する初回要求にも正準参照を一つだけ公開し、将来の `String.intern()` も同じプールに接続する。独立した Store には別のプールを設ける。

具体的な `String` 型をそのまま返す別の試験では、二つの core の WasmGC 関数型が一致せず、リンク時点で停止した。正準参照の共有に加え、具体型を渡す経路では String のレイアウトと再帰型グループを互換にする必要がある。標準ランタイムの共通型定義を使う経路から適用し、公開 ABI が異なる組み合わせには適用しない。今回の実測は比較用生成物によるもので、コンパイラ・リンカー本体への組み込みは実装項目である。

## 31. スレッドの終了・待機・再開に必要な処理だけを生成する

現行の協調スケジューラは、スレッドが終了するたびに、その `Thread` オブジェクトを待つ `join()` などの呼び出し元へ通知する。待機者が一人もいない場合も、通知先を探してキューを末尾までたどる。例えば128本を先に起動し、順に仕事を終えると、終了通知だけで127件、126件、…、1件と計8,128件を調べる。ここはスレッド数が増えるほど改善の余地が大きい。スレッド終了時の通知 · 通知先の探索

| 128本のワーカーで行った操作 | 通知で調べたキュー要素数 | WASI の時計読み出し回数 | WasmGC の待機レコード生成数 |
| --- | ---: | ---: | ---: |
| 各ワーカーは完了数を加算して終了 | 8,128 → 0 | 128 → 0 | 0 → 0 |
| 全員が同じロックで `wait(0)` し、親が一度 `notifyAll()` | 8,256 → 128 | 768 → 0 | 256 → 128 |

左は現行の生成コード、右は以下の3案を組み合わせた比較版。x86-64 Linux、Wasmtime 51 のスタックスイッチングを有効にし、計数用の命令を加えた core Wasm をネイティブ AOT して実行した。2行目に残った128件は、実際に通知する128本のスレッドを見つけるための走査である。1本・32本でもすべてのワーカーが完了し、通知後に各ワーカーがロックを取り戻したことを確認した。

### 通知を受け取れる待機者がゼロなら、キューを走査しない

最終リンクで、到達するすべての `Object.wait` の対象が終了する `Thread` と同一になり得ないと証明できる場合、終了処理から通知の呼び出し自体を除く。解析には SDK 内の `join()`、公開エントリーポイント、別モジュールから共有されるオブジェクトも含める。一般の `notify` と `notifyAll` では、待機者がゼロでもレシーバーの null 検査とモニター所有権の検査を先に行う。モニター操作の生成 · [JLS §17.2](https://docs.oracle.com/javase/specs/jls/se25/html/jls-17.html#jls-17.2)

リンク時に判定しきれない場合には、インスタンスごとに未通知のモニター待機数を一つ持つ。比較版はこの方式を使った。ルートスレッドも数に含め、通知・割り込みで待機結果が決まった時点、または未決のままタイムアウトで抜ける時点で一度だけ減らす。単に「まだ `wait` から戻っていない人数」を数える版も試したが、2行目の走査は **8,256件のまま** だった。`notifyAll` 直後に通知を受け取れる人数はゼロになる一方、最後のワーカーが再開するまでは `wait` の呼び出しが残るためである。別のロックに未通知の待機がある場合は従来の順序で走査する。

### 期限が再開判断に影響する経路でだけ、単調時計を読む

キューの先頭が待機していないか、既に通知・割り込みを受けていれば、そのタスクを直ちに選べる。`wait(0)` とロック取得待ちも、開始時刻を必要としない。呼び出し時に待機の種類と期限が定数なら AOT で時計読み出しを除き、引数が動的ならその場で判定する。この変更だけで表の時計読み出しは両方ともゼロになった。先頭が未解決で後続の期限を調べる走査、正の時間を指定した `sleep`・`wait`、必要に応じてホストを休止する経路には単調時計を使う。割り込み・引数の検査やタスクの選択順も維持する。待機時間とホスト休止 · Java の sleep 処理

### 通知後にロックが空いていれば、二つ目の待機レコードを作らない

`Object.wait` には、通知・期限・割り込みを待つ段階と、元のモニターを再取得する段階がある。今の生成コードは、再取得時にロックが空いていても一度 WasmGC のレコードを作ってから、すぐ再開できると判定する。再取得用のコードを分け、ロックが空いていれば直ちに保存済みのモニター記録と再入回数を復元する。所有者がいれば従来どおり待機する。この変更単独で2行目の割り当ては **256件から128件** になった。協調実行では空きの確認から所有権の復元まで中断点を置かず、並列実行を導入する際は同じ区間で排他的に取得する。待機からの再取得 · [JLS §17.2.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-17.html#jls-17.2.1)

実装は終了通知の走査省略から始める。既存のスケジューラ試験の Java ソースを使い、期限付き待機、`join`、通知後の割り込み、モニター再取得を含む `Probe.run` が元の版・3案併用版ともに期待値の42を返し、併用版の待機数が最後にゼロへ戻ることを確認した。上表は生成 Wasm の比較試作で測った操作回数である。コンパイラへの組み込み時には、複数のロックに待機が分散する場合と再取得の競合が多い場合も含め、追加のカウンター更新・所有権検査の費用、AOT での経過時間、GC ヒープのピークを測る。既存のスケジューラ試験

## 32. 動的計画法の作業表を、呼び出し側が必要とする結果に合わせる

編集距離を例にすると、同じ二つの入力でも、「正確な距離を返す」「距離が8以下かを返す」「編集手順を返す」では残すべき情報が異なる。§10 の二次元配列の平坦化に続く候補として、入力を実行時に受け取り、必要な表の形をビルド時に選ぶ。javawc でコンパイルできるアプリ側の例を使い、挿入・削除・置換の費用を各1、照合単位を UTF-16 コード単位として比較した。現在の多次元配列生成

| 呼び出し側が使う結果 | 全表版 → 専用版の作業配列の要素バイト | 計算した内部のマス | ネイティブ AOT での時間／件 |
| --- | ---: | ---: | ---: |
| 正確な距離 | 264,196 → 1,028（1行） | 65,536 → 65,536 | 1.81–1.83 → 4.39–4.42 ms |
| 距離が8以下か | 264,196 → 136（幅17の2行） | 65,536 → 4,280 | 1.77–1.79 → 0.38–0.39 ms |
| 同じ優先順で選んだ編集手順 | 264,196 → 17,412（1行と各マス2ビット） | 65,536 → 65,536 | 1.79–1.80 → 1.24–1.26 ms |

入力は長さ256の同じ2列を用意し、片側を16文字目から32文字おきに変更した。正確な距離は8。表のバイト数は宣言した作業配列のプリミティブ要素から計算し、入力・出力・外側の行参照・GC ヘッダーは除いた。マス数は別の計数版で確認した。時間は x86-64 Linux、Binaryen `-O3`、Wasmtime 51 の事前コンパイル済み core で測定した。各測定で3件予熱し、入力準備後に16件をまとめて計時。実行順を変えて得た7回の中央値を2組示す。

### 上限以下かを問う呼び出しでは、対角線の近くだけ計算する

単位費用の編集では、長さ `i` の接頭辞から長さ `j` の接頭辞に至るまでに、少なくとも `|i-j|` 回の挿入・削除が要る。したがって `distance(a,b) <= k` だけを使う呼び出しでは、`|i-j| <= k` のマスを計算すれば判定できる。距離が上限と等しい入力も含め、今回もっとも時間と領域が減った。最初は、意味を確認したメソッドへの呼び出しで、比較までに距離の別の利用がなく、上限の評価を前へ動かしても副作用・例外順が変わらない箇所を対象とする。[Ukkonen の近似文字列照合](https://www.cs.helsinki.fi/u/ukkonen/InfCont85.PDF)

小さな定数 `k` なら作業領域の最大サイズまでコンパイル時に確定する。`k=8` の136バイトは、参照が漏れないことを証明して呼び出しごとの領域に置けば、GC 配列の確保も省ける。比較試作は Java の `int[]` を2本使った。動的な上限では負値・入力長の差・大きな上限を扱い、`2*k+1` と添字は広い整数で計算してから表現を選ぶ。重み付き編集や転置を許す関数は、その費用規則で下界を証明してから加える。

### 正確な値が必要なら、最後の読み出しを終えた行を上書きする

各マスが直上・左・左上だけを読み、最後に右下の得点を返す場合、直上を上書きする直前に一つの整数を保存すれば1行で計算できる。対称な費用なら短い方の入力長を行幅に選べる。この変換は、ループの添字から最後に読む行を証明できるほかの数値処理にも応用できる。今回の1行版は作業要素を約257分の1にした一方、全表版より遅かった。速度優先の設定では元の版を残し、長い入力でヒープ上限にかかる用途を先に試す。

### 編集手順を返す場合は、復元に使う方向だけを保存する

後から最適経路をたどる呼び出しでは、各マスで選んだ「斜め・上・左」の3方向を2ビットで保存する。得点には1行を使い、4マス分の方向を1バイトにまとめて書く。入力を復元完了まで参照できれば、斜め移動が一致か置換かも決められる。同じ得点の候補が複数あると編集列は一意にならないため、元の「斜め、削除、挿入」の優先順も保存した。経路復元の2方式だけを残した小さい配布物でも、全表版 **1.53–1.54 ms/件**、方向をまとめて書く版 **1.15–1.17 ms/件** だった。

検証には、上位・下位サロゲートを2文字のアルファベットとした長さ0～4の全961組と、長さを変えた128組を使った。OpenJDK 25.0.2 と最適化済み Wasm AOT 上で、各組について距離、12通りの上限の判定、編集列の全要素が全表版と一致した。自動化では、表や行を公開する経路、途中の得点の利用、比較関数の副作用、別スレッドによる入力変更、配列長・添字・確保失敗の扱いを調べる。まず契約が分かる private メソッドの上限判定から導入し、任意の入れ子ループへの行再利用は別に検証する。実ヒープのピークと自動変換後の性能は本体への組み込み時に測る。[Java 配列の意味](https://docs.oracle.com/javase/specs/jls/se25/html/jls-10.html)

## 33. HTTP レスポンスの行読み取りで、1バイトごとのリスト参照と不要な作業配列を減らす

`BodySubscribers.fromLineSubscriber` には、ビルド時に分かる情報が二つある。同梱 HTTP クライアントが渡す `ResponseBody.Chunk` は、同じ `ByteBuffer` を一つだけ持つ。また、アプリが区切り文字をリテラルで指定する呼び出しでは、その照合規則も確定する。同梱の購読処理から比較版を作り、両者の効果を個別に測った。バッファの生成元 · 行の読み取り

本文62文字と区切り `ABAB` を一つのバッファで渡す購読を128回行った。以下は生成した Wasm Component 内で数えた操作回数である。

| 変更 | 現行 → 変更後 |
| --- | ---: |
| 1要素のバッファを購読側で保持する | バッチの `List.get` が **8,576 → 128回**、`List.size` が **8,704 → 0回** |
| 固定区切りの照合規則をコードに埋め込む | 購読ごとの接頭辞表 `int[4]` の生成が **128 → 0回** |
| 区切りの候補を行バッファに書くのを保留する | 本文・区切りの書き込みが **8,448 → 7,936回**。行バッファの拡張が **128 → 0回**、拡張に伴う文字コピーが **8,192 → 0個** |

### 同梱クライアントから来る1要素バッチは、一度だけ開く

**✅ バイトごとのリスト参照を除去済み** 現在の [購読処理](../src/wasm/bytecode/http/handled/line_subscriber.rs) は `onNext` でキューにバッファを追加し、[デコーダー](../src/wasm/bytecode/http/handled/line_subscriber/decode.rs) が先頭バッファから最大8 KiBずつ転送する。以前の試作で使った `nextByte()` はなく、内部 Chunk に限定した追加の分岐は採用しない。

### 固定の区切りでは、照合表の生成と区切り文字のコピーを省く

1. **照合表を定数化する。** 例えば `ABAB` の接頭辞表は `[0, 0, 1, 2]`。最終リンクで文字列の全 UTF-16 コード単位が確定する呼び出しに対し、照合に失敗したときに戻る位置をコードに埋め込む。表を毎回ヒープに置かずに済む。長い区切りは読み取り専用の表とコード量を比較する。動的な区切りには通常の接頭辞表、`null` には CR・LF・CRLF を扱う既存経路を使い、空文字列の例外は公開ファクトリを呼んだ時点で発生させる。ファクトリでの検査 · [Java SE 25 BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)
2. **区切りになり得る末尾は、一致した長さだけを持つ。** その文字列は区切りの先頭から復元できる。完全に一致したら行を確定し、不一致なら次の候補と重ならない部分だけを本文へ戻す。例えば区切りが `ABAB` で入力が `ABAABAB` のとき、最初の `ABA` は本文に残る。チャンク末尾では判断を保留し、入力の終了時には未確定分をすべて本文へ戻す。比較版はデコーダーの出力にこの処理を適用し、分割された UTF-8 文字や不正バイトの置換文字も同じ順で照合した。デコーダー

### 最初の本文文字を保存するまで行バッファを確保しない

現行は購読を作るたびに `char[64]` を確保する。128購読の比較では、本文が空の場合と既定の CRLF による空行だけの場合、初回確保がともに **128 → 0回**になった。固定区切り `ABAB` による空行だけの場合も、区切り候補の書き込み保留と組み合わせると **128 → 0回**。下流に渡す空行の数と順序を維持し、連続する空行には元の版と同じく別々の `String` 参照を渡した。

**AOT での採用順。** x86-64 Linux、Wasmtime 51 で `--http-client` の Component を事前コンパイルし、計数命令を外してメモリ上のバッチを配送した。8 KiB の区切りなし本文を1購読で読む時間は、現行 **1.34–1.37 ms**、バッファ保持だけで **0.89–0.91 ms**、上表の3変更を併用すると **0.81–0.82 ms** だった。本文62文字＋区切りでは現行 **33.6–36.3 µs**、3変更の併用で **20.8–21.2 µs**。各測定で4購読予熱し、7回の中央値を実行順を変えて2組取った。回線、HTTP サーバー、最初の行バッファの遅延確保を含むエンドツーエンド時間は別途測る。

**互換性と導入条件。** 公開 API を使う OpenJDK 25.0.2 と同梱版の AOT、および変更した購読処理で、11種類の入力について分割位置とバッファ配置を変えた303件と、短い2文字種の全入力・区切り設定を組み合わせた1,530件で、出力した各行の内容と順序が期待値と一致した。同梱版と比較版ではさらに、1行ずつの要求、途中キャンセル、不正な要求に対して、バッファ位置と完了・エラー通知を照合した。以上は旧版での試作値。

**✅ 区切り候補と行バッファの遅延処理を実装** 一致中の長さを保持し、照合が外れたときは次の候補に含まれない部分だけを本文に戻す。末尾に残った候補は EOF で出力する。本文がある行だけ StringBuilder を生成し、2文字以上の部分一致から戻るときに初めて接頭辞表を作る。動的な区切りにも適用でき、完全一致の繰り返しでは表を作らない。固定文字列ごとのコード生成は追加しなかった。

`bash tests/compare-runtime.sh --http-line-separator` は OpenJDK 11・17・21・25 で [8種類の入力](../tests/fixtures/HttpLineSeparatorProbe.java) の全バイト境界を照合した。Java 25 向け開発ビルドのメモリ上の比較で、購読あたりの中央値は本文62文字＋ABAB が476→462 µs、空行10行が467→363 µs、ABAABAB の9反復が587→419 µs、本文62文字＋CRLF が449→454 µs。各条件100購読を7回ずつ2組測り、各組の先頭2回を除いた。比較用 Wasm は353,362→353,734 B。ネットワークを含む応答時間への効果は未測定。

## 34. MethodHandle の呼び先と MethodType の引数列を最終リンク時に決める

**✅ 実装・比較済み**　固定した呼び出しの変換、実行時検索、コンストラクター検索のサイズ差を以下にまとめる。

`lookup.findStatic(C.class, "f", type)` で得たハンドルを直後の `invokeExact` で使い切るコードは、クラス、メソッド名、Java の引数型・戻り型、検索権限が確定すれば直接呼び出しにできる。一方、同じ呼び出し箇所に外部からハンドルが渡される場合は、実行時の型検査と呼び先の選択が要る。同梱の静的メソッド用ハンドルで両方を試した。ハンドルの名前解決 · 呼び出し命令の生成

### 呼び先が固定なら、名前検索から呼び出しまでを直接化する

**固定した呼び先への変換**　`MethodHandles.lookup().findStatic(...)` でアプリの静的メソッドを検索し、すべての利用箇所が型の一致する `invokeExact` なら、通常の静的呼び出しに変換する。呼び出し元と同じモジュール・クラスローダーで、クラスとメソッドへのアクセスを証明できる場合に限る。別クラス、インターフェースの静的メソッド、親から継承した public 静的メソッドにも対応する。引数を評価してから宣言元だけを初期化する。

`findVirtual` は呼び出し元の型を検索し、レシーバーが書き換えのない `this` で、クラスかメソッドが final の場合に通常のメソッド呼び出しへ変換する。すべてのプリミティブ型、参照型、配列型と戻り値の `void` を扱う。クラス解決で失敗し得るクラス定数の読み込みと、引数の評価位置を維持する。

[局所変数の解析](../src/wasm/bytecode/lower/direct_lookup.rs) では、引数以外のスロットに代入が 1 か所だけなら、ループや条件分岐をまたいで複数の呼び出しを変換できる。途中への分岐、例外ハンドラー、動的な型検証、分割出力、再代入、ハンドルを返す経路、型不一致などがあれば元の処理を残す。[比較テスト](../tests/fixtures/MethodHandleLookupProbe.java) に再代入・外部への受け渡し・一部の呼び出しだけ型が違うケースを含めた。

同じクラスの `private static` メソッドには、任意の引数位置に `findStatic` の結果を渡せる。すべての参照が型の一致する `invokeExact` である引数だけを省いた Wasm 関数を生成する。同じ呼び出しに複数の固定ハンドルや動的ハンドルを混在できる。引数の位置と呼び出し先の組み合わせが同じなら生成済みの関数を再利用する。対象はコード長 512 バイト以下、引数 32 個以下で、同期、例外ハンドラー、引数の再代入がない場合に限る。メソッド境界を維持して例外時のスタックトレースに名前を残す。

[対照実験](../tests/compare-direct-lookup.sh) では同じ CLI を使い、`lookup()` を別メソッドに移して検索を残した版と、直接呼び出しに変換した版をそれぞれ OpenJDK と照合した。表は生成した Wasm のバイト数。ほかにハンドルを使わない小規模アプリでの結果であり、下記の手書き版の時間はこの測定に含めない。

| 比較対象 | Java 8 対照 | Java 8 変換後 | Java 25 対照 | Java 25 変換後 |
| --- | ---: | ---: | ---: | ---: |
| [引数 0～1 個](../tests/fixtures/DirectLookupProbe.java) | 2,681,137 | 74,374 | 3,371,728 | 127,679 |
| [複数引数](../tests/fixtures/DirectLookupArgumentsProbe.java) | 2,685,065 | 77,066 | 3,377,430 | 131,118 |
| [ループと条件分岐で再利用](../tests/fixtures/DirectLookupReuseProbe.java) | 2,678,670 | 73,040 | 3,368,207 | 126,156 |
| [アプリのクラスと配列型](../tests/fixtures/DirectLookupReferenceProbe.java) | 2,690,393 | 1,906,247 | 3,377,195 | 2,352,854 |
| [引数の式と型変換](../tests/fixtures/DirectLookupExpressionProbe.java) | 2,684,220 | 76,445 | 3,375,440 | 130,833 |
| [別クラス・継承・インターフェース](../tests/fixtures/DirectLookupOwnersProbe.java) | 2,685,899 | 243,464 | 3,378,216 | 342,489 |
| [this を使う仮想呼び出し](../tests/fixtures/DirectLookupVirtualProbe.java) | 2,687,264 | 240,378 | 3,373,506 | 339,041 |
| [同じヘルパーに異なる静的メソッドを渡す](../tests/fixtures/DirectLookupForwardProbe.java) | 2,685,017 | 78,551 | 3,377,300 | 133,554 |
| [複数のハンドルと途中・末尾の引数](../tests/fixtures/DirectLookupPositionsProbe.java) | 2,679,985 | 74,488 | 3,371,113 | 128,102 |

引数の式は、検証済みの命令列でハンドルより上のオペランド数を追跡して判定する。式中のメソッド呼び出し、配列の読み取り、型変換、算術演算を元の位置に残す。ゼロ除算や null 配列による例外の前に発生した副作用と、呼び出し先を実行しないことも照合した。

[依存クラスを省いた比較](../tests/fixtures/DirectLookupMissingProbe.java) では、クラス定数の解決が失敗すると後続の引数を評価しない。一方、`invoke`・`invokeExact` 自体の記述子を解決できない場合は引数評価後、レシーバーの null 検査前に `NoClassDefFoundError` を送出する。Java 8・25 の両設定で OpenJDK と照合した。

**親クラスとインターフェースの検索**　`findStatic` と `findVirtual` はクラス階層を戻り値型まで含めて検索し、宣言元に対してアクセス権を確認する。インターフェースのデフォルトメソッドをクラス経由で検索した場合、`revealDirect` は検索対象のクラスと `REF_invokeVirtual` を返し、`reflectAs` はインターフェースの宣言を返す。[継承の比較](../tests/fixtures/InheritedLookupProbe.java) で protected・パッケージ非公開のメソッド、private へのアクセス拒否、同じ引数で戻り値が異なる親子の静的メソッド、サブインターフェース経由の検索を OpenJDK 8・11・17・21・25 と照合した。

インターフェースを指定した `findVirtual` は、その型の宣言を調べた後、親インターフェースを探す前に `Object` の公開メソッドを検索する。[比較テスト](../tests/fixtures/InterfaceObjectLookupProbe.java) で `toString`、`hashCode`、`equals`、`getClass` の宣言元と型、実装クラスへの仮想呼び出し、`clone` と戻り値型不一致の検索失敗を OpenJDK 8・11・17・21・25 と照合した。

**ブリッジメソッドの検索**　通常の検索で戻り値型が違う場合は、宣言元の候補から名前・引数型・戻り値型のすべてが一致するものを探す。`revealDirect` では実際のブリッジの型とフラグを保持し、`reflectAs` は名前と引数型で再検索する。[比較](../tests/fixtures/MethodHandleLookupProbe.java) で共変戻り値、オーバーロード、型不一致と引数評価順を確認した。

同じクラスに同型の静的メソッドを多数置き、private な `last(int)` を毎回検索して呼ぶ Java プログラムを使った。128反復で `findStatic` 内のメソッド名比較は **4,352回**。リンク時に解決できた場合に相当する手書きの直接呼び出しでは **0回** となり、1反復の AOT 時間は **0.75 µs → 0.38–0.39 µs** だった。引数に副作用を持たせ、結果と評価回数も照合した。ハンドルが外へ出ず、参照先・型・検索権限を証明できる箇所を直接呼び出しに変換する。検索が失敗する場合は元の `findStatic` の位置で例外を発生させ、後続の引数評価へ進めない。取得済みハンドルを受け取った側では、作成時に通過したアクセス検査を尊重する。[MethodHandle のアクセス検査](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandle.html)

**✅ 完了** `Lookup.findConstructor` は戻り型が void の `MethodType` で宣言済みコンストラクタを検索し、呼び出すと対象クラスのインスタンスを返す。検索時にアクセス権を確認し、呼び出し時に初期化と引数変換を行う。対象が投げた例外は直接呼び出し元に伝える。クラスが確定した呼び出しでは、検索対象をその型に限定する。[クラスを直接指定する比較](../tests/fixtures/ConstructorHandleLiteralProbe.java) は `bash tests/compare-runtime.sh --constructor-literal` で Java 8・11・17・21・25 を照合した。[ヘルパー経由の比較](../tests/fixtures/ConstructorHandleProbe.java) は Java 8・25 と照合した。

**✅ 完了** 可変長の静的メソッド、インスタンスメソッド、コンストラクタで、呼び出し側の宣言型に従って配列の引き渡しと末尾引数の収集を切り替える。`invokeWithArguments` は配列とリストの両方に対応した。`asFixedArity`、`asVarargsCollector`、Java 11 以降の設定での `withVarargs` も含め、[可変長引数の比較](../tests/fixtures/VarargsHandleProbe.java) を `bash tests/compare-runtime.sh --varargs-handle` で Java 8・11・17・21・25 と照合した。

**✅ 完了** `invoke` の引数と戻り型を呼び出し前に確認する。宣言型の不一致、参照のキャスト失敗、null のアンボックスを区別し、void の戻り値を数値や真偽値として受け取る場合はゼロ値を返す。[型変換と副作用の比較](../tests/fixtures/HandleConversionProbe.java) を `bash tests/compare-runtime.sh --handle-conversion` で Java 8・11・17・21・25 と照合した。

**✅ 完了** `Lookup.findGetter`、`findSetter`、`findStaticGetter`、`findStaticSetter` を実装した。`VarHandle` とフィールドの検索・アクセス権検査を共用し、final フィールドの書き込み用ハンドルを拒否する。Java 8 のエラー表示ではモジュールを参照しない。[継承、初期化順序、読み書きと例外の比較](../tests/fixtures/FieldHandleProbe.java) を `bash tests/compare-runtime.sh --field-handle` で Java 8・11・17・21・25 と照合した。

**✅ ConstantBootstraps の直接呼び出しを実装・比較済み** [比較用アプリ](../tests/fixtures/ConstantBootstrapsProbe.java) でプリミティブ型、enum、定数フィールド、可変長引数の呼び出し、VarHandle を検証し、[型変換](../tests/fixtures/ConstantCastProbe.java) を含む公開メソッド全10件に対応した。Java 8 ではクラスを公開せず、Java 11 では `explicitCast` を除く。OpenJDK 25.0.2 の初期化順によって生じる `primitiveClass` の初期化失敗は再現せず、比較では `ConstantDescs` を先に初期化する。

**✅ Class.accessFlags を実装・比較済み** [比較テスト](../tests/compare-class-access-flags.sh) で Java 21・25 のトップレベル型、メンバー型、ローカル型、匿名型、配列、プリミティブ、ラムダ、動的プロキシと Java 8 のクラスファイルを読み込んだ結果を確認した。Java 8・11・17 では非公開を確認した。

**✅ MethodHandles.Lookup のモード定数を実装・比較済み** [比較テスト](../tests/compare-lookup-constants.sh) で公開範囲、修飾子、整数値を Java 8・11・17・21・25 と照合した。

**✅ Lookup.revealDirect と MethodHandleInfo を実装・比較済み** [直接ハンドルの比較](../tests/fixtures/RevealDirectProbe.java) と [定数プールの比較](../tests/fixtures/HandleConstantProbe.java) で全 9 種類の参照、レシーバーを含まない型、コンストラクターの戻り値、可変長引数、公開ルックアップからのアクセス拒否を OpenJDK 8・11・17・21・25 と照合した。[Spring Boot 比較](../tests/compare-boot-descriptors.sh) の `--reveal-direct` では、入れ子のライブラリにインターフェイスを配置した fat JAR と WAR も OpenJDK 25 と一致した。

**✅ MethodHandles.reflectAs を実装・比較済み** [検索と変換](../tests/fixtures/ReflectHandlesProbe.java) と [定数プールの全 9 種類](../tests/fixtures/HandleConstantProbe.java) を OpenJDK 8・11・17・21・25 と照合した。アクセス権限の独立性、クラスの初期化時期、引数を束縛したハンドルの拒否を確認した。

**✅ 完了** `ldc` と `ldc_w` の `CONSTANT_MethodHandle` は全9種類の参照をリンク時に解決し、定数プールの各エントリでハンドルを再利用する。仮想呼び出しはオーバーライドを反映し、`REF_invokeSpecial` は参照元から親クラスや直接の親インターフェースの実装を呼ぶ。メンバーが存在しない場合やアクセス権がない場合は命令の実行時に Java のリンクエラーを投げる。[比較用 JAR](../tests/fixtures/HandleConstantProbe.java) を `bash tests/compare-runtime.sh --handle-constant` で Java 8・11・17・21・25 と照合した。共用する動的定数の処理は `bash tests/compare-runtime.sh --dynamic-handle` で Java 25 と照合した。

**実測** リンクエラーを試すケースを追加する前の同一の比較用 JAR で、定数の呼び出し先をリンク時に決めると Java 25 向けの Wasm は 3,403,673 バイトから 3,256,476 バイトになった。

**✅ 比較済み** `Lookup.findSpecial` の候補検索とメソッドハンドルの直接呼び出しを複数の Wasm 関数に分割した。[600 メソッドの比較](../tests/fixtures/SpecialPagesProbe.java) は `bash tests/compare-runtime.sh --special-pages` で全件の呼び出し結果と検索失敗を OpenJDK 8・11・17・21・25 と照合した。Spring Core 7.1.0 の `CoreProbe` では最大の Wasm 関数本体が 3,869,658 バイトから 77,351 バイトに縮小した。この時点で Wasm 全体のサイズは約 81 MiB だった。

**✅ 比較済み** `findSpecial` の呼び出し元と検索対象クラスの判定をまとめ、アクセス検査とローダー制約の解決後に呼び出し先とレシーバーを含む型が同じ場合は引数変換コードを共有する。上記の比較を 3 クラスからの計 1,800 回の呼び出しに拡張し、オーバーライドと検索失敗を含め OpenJDK 8・11・17・21・25 と照合した。同じ Spring Core 7.1.0 の実行可能 JAR を Java 25 向けに変換した結果、Wasm の定義関数数は 205,913 から 182,889、ファイルサイズは 85,096,506 バイトから 82,273,382 バイトになった。

**✅ 抽象メソッドを指定する特殊呼び出し。** [OpenJDK 21・25 との比較](../tests/fixtures/DefinedSpecialProbe.java)で、アーカイブ内と実行時に定義した祖先それぞれの抽象メソッドを指定し、途中の親クラスの実装が呼ばれることを確認した。選択したメソッド自体が抽象のままなら `IllegalAccessException` を返す。

**✅ 別々にコンパイルしたデフォルトメソッドの競合**　[比較テスト](../tests/compare-special-conflicts.sh) では、実装クラスをコンパイルした後に片方のインターフェースを差し替えた。通常の JAR と実行時定義の両方で OpenJDK 17・21・25 と一致した。競合した `findSpecial` は呼び出し時に `IncompatibleClassChangeError` を送出する。`findVirtual` はレシーバーのオーバーライドを優先する。実装がなければクラス経由は `IncompatibleClassChangeError`、インターフェース経由は 17・21 で `AbstractMethodError`、25 で `IncompatibleClassChangeError` になる。`revealDirect` は競合を表す合成ブリッジを、`reflectAs` は宣言順に従ったインターフェースのメソッドを返す。抽象宣言と唯一のデフォルト実装がある場合は後者を選択する。

**✅ 動的に定義したインターフェースのデフォルトメソッド。** [OpenJDK 21・25 との比較](../tests/fixtures/DefinedInterfaceProbe.java)で、名前付きクラスと隠しクラスからダイヤモンド継承をたどり、より具体的な宣言とアーカイブ内の宣言を選択した。戻り値型も含めて検索し、共変戻り値の実装とブリッジメソッドの呼び分け、`revealDirect` の宣言元、継承されない private・static メソッドの例外を確認した。

**✅ 動的定義クラスからアーカイブ内の親メソッドへのアクセス。** [OpenJDK 21・25 との比較](../tests/fixtures/DefinedAccessProbe.java)で、名前付きクラスと隠しクラスから同じパッケージの非公開親クラスを参照し、public、protected、パッケージ限定のメソッドが呼べることを確認した。別パッケージの [宣言元](../tests/fixtures/SpecialBase.java) では protected を許可し、パッケージ限定と private を拒否する。同名パッケージでも定義ローダーが異なる場合は、パッケージ限定のメソッドを拒否する。分割した検索関数にも元の `Lookup` と実際のレシーバー型を渡す。

**✅ 動的定義クラスからの間接的な親クラスの指定。** [OpenJDK 21・25 との比較](../tests/fixtures/DefinedSpecialProbe.java)で、指定したクラスでのメソッド解決後に直接の親からオーバーライドを選ぶこと、動的定義クラスからアーカイブ内の継承元への検索、`revealDirect` の宣言元を確認した。途中の子クラスにしかないメソッドと、直接実装していないインターフェースを指定した場合の例外も比較した。

**✅ 実行時に定義した名前付きクラスの特殊呼び出し。** [比較用 JAR](../tests/fixtures/DefinedSpecialProbe.java)のバイナリリソースから親子クラスを定義し、同じ子インスタンスに対する `Method.invoke` と `Lookup.findSpecial` の呼び分けを OpenJDK 21・25 で確認した。子の Wasm モジュール内に親の実装を直接呼ぶエントリーを用意し、レシーバーの WasmGC 型を維持する。protected メソッド、可変長引数、例外の伝播、static と存在しないメソッドの拒否も比較した。

**✅ 隠しクラスからの特殊呼び出し。** [OpenJDK 21・25 との比較](../tests/fixtures/DefinedSpecialProbe.java)で、隠しクラス自身の private メソッドとオーバーライド、直接の公開親クラスと公開インターフェースが宣言する public メソッドについて、戻り値、レシーバー型、`revealDirect` の参照種別を確認した。存在しない名前の例外も比較した。

**✅ 完了** アーカイブ内のクラスを呼び出し元とする `Lookup.findSpecial` は、親クラス、直接の親インターフェース、同じクラスの private メソッドを非仮想呼び出しで実行する。クラスやメソッド名が分かる場合はリンク時に候補を絞る。親インターフェースの静的メソッドは継承せず、`Map` の子インターフェースで `copyOf` を検索すると `NoSuchMethodException` になる。[特殊呼び出しの比較](../tests/fixtures/FindSpecialProbe.java) は `bash tests/compare-runtime.sh --find-special` で Java 8・11・17・21・25 と照合した。

**✅ 完了** `Lookup.unreflect`、`unreflectSpecial`、`unreflectConstructor`、`unreflectGetter`、`unreflectSetter` でリフレクションからハンドルを作成する。元のメンバーのアクセス設定を変更しても作成済みハンドルの権限を保つ。Java 11 以降の設定では `unreflectVarHandle` がフィールドのアクセス設定にかかわらず Lookup の権限を確認する。[メンバー](../tests/fixtures/UnreflectProbe.java) と [VarHandle](../tests/fixtures/UnreflectVarHandleProbe.java) の比較は `bash tests/compare-runtime.sh --unreflect` で Java 8・11・17・21・25 の各設定に存在する API を照合した。

**✅ 完了** `MethodHandle.bindTo`、`Lookup.bind`、`MethodHandles.insertArguments` を実装した。可変長引数の扱い、プリミティブ値の拡大変換、連続した引数固定、固定後の入力配列の変更を [引数固定の比較](../tests/fixtures/BindHandleProbe.java) で確認した。`bash tests/compare-runtime.sh --bind-handle` で Java 8・11・17・21・25 と照合した。

**✅ 比較済み** `MethodHandles.dropArguments` の配列版とリスト版を実装した。[引数の追加と固定の組み合わせ](../tests/fixtures/DropArgumentsProbe.java) と不正な引数位置・型の例外は `bash tests/compare-runtime.sh --drop-arguments` で Java 8・11・17・21・25 と一致した。

**✅ 比較済み** `bash tests/compare-runtime.sh --drop-arguments` で、Java 11・17・21・25 の [`dropArgumentsToMatch`](../tests/fixtures/DropArgumentsToMatchProbe.java) の引数位置、型の一致、リスト変更後の呼び出しと可変長引数を照合した。Java 17・21・25 では [`dropReturn`](../tests/fixtures/DropReturnProbe.java) の戻り値の破棄、副作用、例外伝播、既に void の場合の同一性も OpenJDK と一致した。

**✅ 比較済み** `MethodHandles.whileLoop` と `doWhileLoop` を Wasm のループ命令で実装した。`bash tests/compare-runtime.sh --handle-loops` で [前判定と後判定、初期化、引数の一部を受け取る条件、参照型と void、例外、不正な型、引数固定後の 12,000 回反復](../tests/fixtures/WhileLoopProbe.java) を Java 11・17・21・25 と照合した。

**✅ 比較済み** `MethodHandles.countedLoop` の両オーバーロードを Wasm のループ命令で実装した。`bash tests/compare-runtime.sh --handle-loops` で [終了値・初期値・開始値の評価順、空の範囲、負の開始値、外部引数の推論、例外、型検査、12,000 回反復](../tests/fixtures/CountedLoopProbe.java) を Java 11・17・21・25 の OpenJDK と照合した。

**✅ 比較済み** `MethodHandles.iteratedLoop` を Wasm のループ命令と Java の `Iterator` 呼び出しで実装した。`bash tests/compare-runtime.sh --handle-loops` で [暗黙の Iterable と明示的な Iterator 取得、初期化順、空の入力、要素の型変換、例外、型検査](../tests/fixtures/IteratedLoopProbe.java) を Java 11・17・21・25 の OpenJDK と照合した。

**✅ 比較済み** 汎用の `MethodHandles.loop` を実装した。`bash tests/compare-runtime.sh --general-loop` で [複数の状態変数、更新順と終了節の選択、省略された処理、入力配列変更後の呼び出し、例外、不正な節、void と int の節を混ぜた 12,000 回反復](../tests/fixtures/GeneralLoopProbe.java) を Java 11・17・21・25 の OpenJDK と照合した。

**✅ 比較済み** `MethodHandles.throwException` と `catchException` を Java の例外と同じ Wasm タグで実装した。`bash tests/compare-runtime.sh --handle-exception` で [例外の同一性、型判定、引数の引き渡し、再送出](../tests/fixtures/HandleExceptionProbe.java) を Java 8・11・17・21・25 と照合した。Java 11・17・21・25 では `tryFinally` の [正常時の戻り値、異常時の初期値、後処理が投げる例外](../tests/fixtures/HandleFinallyProbe.java) と、[単独でリンクした後処理](../tests/fixtures/HandleCleanupOnlyProbe.java) も一致した。Spring Boot の [起動テスト](../tests/fixtures/boot/BootProbe.java) ではリソースが見つからない場合に依存 JAR 内で定義した独自例外をアプリ側で捕捉し、Java 21・25 の実行可能 JAR と WAR で出力が一致した。

**✅ 比較済み** `MethodHandles.filterArguments`、`filterReturnValue`、`collectArguments`、`foldArguments` を実装した。引数フィルターは Java 8 では右から左へ、11・17・21・25 では左から右へ実行する。`bash tests/compare-runtime.sh --handle-combination` で [例外発生時の実行順、void の処理、範囲外の例外型](../tests/fixtures/HandleCombinationProbe.java) を全 5 設定、[位置指定の foldArguments](../tests/fixtures/FoldPositionProbe.java) を 11・17・21・25 で照合した。Spring Boot の [起動テスト](../tests/fixtures/boot/BootProbe.java) では選択された依存 JAR のメソッドで戻り値を変換し、Java 21・25 の JAR と WAR で一致した。

**✅ 実装・比較済み** `MethodHandles.tableSwitch` は生成時に各分岐の型を検査し、呼び出し先を WasmGC 配列に保存する。実行時は先頭の int 引数で直接選択し、範囲外なら既定のメソッドへ全引数を渡す。[分岐テスト](../tests/fixtures/HandleTableSwitchProbe.java) で整数の両端、元の配列の変更、例外伝播、引数の固定と拡大変換、`SwitchPoint` の無効化を OpenJDK 17・21・25 と比較した。

**✅ 比較済み** `MethodHandles.permuteArguments` と `guardWithTest` を実装した。[引数選択と分岐の比較](../tests/fixtures/HandleRoutingProbe.java) は引数の重複・省略、並べ替え配列の変更、判定関数の例外、入れ子の分岐、不正な引数型と添字を含む。`bash tests/compare-runtime.sh --handle-routing` で Java 8・11・17・21・25 と照合した。Spring Boot の [起動テスト](../tests/fixtures/boot/BootProbe.java) ではリソースの可視性に応じてアプリと依存 JAR のメソッドを呼び分け、Java 21・25 で実行可能 JAR と WAR の出力が一致した。

**✅ 実装・計測済み** 配備物のリンク時に到達したメソッドハンドルの生成処理を記録し、使わない引数固定・並べ替え・条件分岐・型変換・配列変換のコードを省く。後から必要な処理が増えた場合は同じ関数番号で呼び出し処理を再生成する。[リフレクション経由でのみ到達する生成メソッド](../tests/fixtures/ReflectiveHandleFactoryProbe.java) も Java 8・11・17・21・25 で比較し、引数を反転する前後の出力が 29 と 92 で一致した。Java 25 設定で同一の JAR を変更前後でコンパイルした結果、Wasm は HandleRoutingProbe が 3,335,024 → 3,332,042 B、BindHandleProbe が 3,378,905 → 3,375,644 B、ExplicitCastHandleProbe が 3,335,271 → 3,334,339 B になった。3 本とも変更後の出力が OpenJDK と一致した。

**✅ 比較済み** `MethodHandle.asType` の作成時の型検査、呼び出し時の変換、連続した変換とキャッシュを [AsTypeProbe](../tests/fixtures/AsTypeProbe.java) で確認した。`MethodHandles.explicitCastArguments` の縮小変換、真偽値、null、戻り値の破棄と例外を [ExplicitCastHandleProbe](../tests/fixtures/ExplicitCastHandleProbe.java) で確認した。`bash tests/compare-runtime.sh` の `--as-type` と `--explicit-cast` で Java 8・11・17・21・25 と照合した。

**✅ 実装・比較済み** `MethodHandles.exactInvoker` と `invoker` を `MethodType` ごとに再利用する。`spreadInvoker` は先頭の引数を保持し、残りを参照型配列から展開する。`invokeWithArguments` も `String[]` や `MethodHandle[]` を受け取れる。[比較アプリ](../tests/fixtures/MethodHandleInvokerProbe.java) で呼び出し時の型変換、引数固定、スロット数の上限、null 配列の例外を OpenJDK 8・11・17・21・25 と照合した。

**✅ 実装・比較済み** [配列要素の取得と更新](../tests/fixtures/ArrayAccessorProbe.java) は `MethodHandles.arrayElementGetter` と `arrayElementSetter` を OpenJDK 8・11・17・21・25 と照合した。[配列の生成と長さの取得](../tests/fixtures/ArrayConstructionHandleProbe.java) は `arrayConstructor` と `arrayLength` を 11・17・21・25 で確認した。`bash tests/compare-runtime.sh --array-accessors` でハンドルの同一性、型変換、引数固定、共変配列の格納検査、負の長さと範囲外アクセスの例外を比較する。配備物で使う操作だけを呼び出し先の選択処理に加える。

**✅ 比較済み** `asCollector` と `asSpreader` でプリミティブ配列と参照配列を引数列に変換し、逆方向にも変換する。`bash tests/compare-runtime.sh --array-handle` で [末尾の配列](../tests/fixtures/ArrayHandleProbe.java) は Java 8・11・17・21・25、[位置指定](../tests/fixtures/ArrayHandlePositionProbe.java) は Java 11・17・21・25 と照合した。

**✅ 比較済み** [Spring Boot の比較用アプリ](../tests/fixtures/boot/BootProbe.java) で、親クラスを指定する `findSpecial` とレシーバーを固定する `Lookup.bind` の呼び分けを検証した。Java 17・21・25 の実行可能 JAR と WAR をそれぞれ OpenJDK と javawc-cli で実行し、クラス選択、リソース列挙を含む出力が一致した。

**コンストラクター検索の切り分け**　[同じアプリ](../tests/fixtures/ConstructorHandleProbe.java) で Java 25 向けの Wasm を測り直した。変更前は、クラスリテラルをヘルパーに渡すと 44,130,617 バイト、同じリテラルを直接 `findConstructor` に渡すと 3,356,633 バイトだった。その上で `invokeWithArguments` を `invokeExact` に変えても差は 154 バイトだった。複数のコンストラクターや例外処理を残したまま、クラス情報がヘルパーの境界で失われる影響を分離できた。

同一クラスの静的メソッドが `MethodHandles.lookup().findConstructor(type, signature)` をそのまま返すとき、呼び出し元で確定したクラスごとに内部エントリーを分ける。Java 25 向けの変更後は 3,357,347 バイトで、直接検索との差は 714 バイトだった。引数の評価、呼び出し元のアクセス権、実行時の型検査は維持する。[サイズ比較](../tests/compare-direct-lookup.sh) は `ConstructorHandleProbe` を指定して実行する。[複数の検索先](../tests/fixtures/ConstructorHandleTargetsProbe.java) では同じメソッドをクラスリテラルと実行時の値の両方で呼ぶ。`tools/low-load bash tests/compare-runtime.sh --constructor-targets` で Java 25 と一致した。

[静的・仮想メソッドの検索](../tests/fixtures/MemberLookupWrapperProbe.java) も同じ条件で、クラスに加えて確定したメソッド名を渡す。入れ子クラスの解決は呼び出し元に残す。Java 25 向けでは変更前の 44,173,671 バイトから 3,380,283 バイトになり、直接指定した 3,379,072 バイトとの差は 1,211 バイトだった。Java 8 向けでも直接指定との差はコンストラクターで 131 バイト、メソッドで 649 バイトだった。どちらの版でも OpenJDK と出力が一致した。

**✅ 配列の clone**　[配列の比較](../tests/fixtures/ArrayCloneLookupProbe.java) は OpenJDK 8・11・17・21・25 と一致した。`publicLookup` で配列を検索すると配列型を受け取る。通常の `lookup` では 8・11・17 は検索元の型、21・25 は配列型を受け取る。`Object.clone` の宣言は protected native のまま保持し、配列の公開検索で得たハンドルも `publicLookup` からの `revealDirect` は拒否する。

**✅ 呼び出し側が型を指定するメソッドの検索**　`Lookup.findVirtual` で [MethodHandle の invoke と invokeExact](../tests/fixtures/PolymorphicLookupProbe.java) を検索するときは `invoker` と `exactInvoker`、[VarHandle のアクセスモード](../tests/fixtures/VarHandleLookupInvokerProbe.java) には `varHandleInvoker` を使う。OpenJDK では `revealDirect` が指定した型と仮想呼び出しの種別を返す。VarHandle の同じモード・型の検索結果は Java 11 では別のオブジェクト、17・21・25 では同一だった。　MethodHandle は OpenJDK 8・11・17・21・25、VarHandle は 11・17・21・25 と一致した。メソッドの名前またはクラスから対象外と分かるときは、対応するファクトリーをこの検索のためにリンクしない。

**✅ 互換性差を修正** [検索と初期化の比較](../tests/fixtures/MethodHandleLookupProbe.java) で、インスタンスメソッドの `findStatic` と静的メソッドの `findVirtual` は `IllegalAccessException`、戻り型の不一致は `NoSuchMethodException` になることを確認した。親の静的メソッドを子クラス経由で検索する場合、引数評価後に親だけを初期化した。Java 8・11・17・21・25 で OpenJDK と一致した。[Java SE 25 Lookup.findStatic](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandles.Lookup.html#findStatic(java.lang.Class,java.lang.String,java.lang.invoke.MethodType))

**実装済みの最適化** クラスまたはメソッド名が確定している場合は、その範囲に検索用のメタデータを絞る。Java 25 の同一の検索テスト用 JAR（親の初期化テスト追加前）で、名前の絞り込みを加えると Wasm が 30,142,259 バイトから 3,162,851 バイトに減った。

### MethodType は外部配列の変更を遮断し、内部で作った引数列は引き継ぐ

同梱の `MethodType` は、引数一つのファクトリが自分で作った `Class<?>[]` もコンストラクタで再度 clone する。専用の内部経路では、この配列の所有権をコンストラクタに渡せる。戻り型だけを変える場合は、元の不変な `MethodType` と引数列を共有できる。さらに `methodType(int.class, int.class)` のように全ての型が確定した箇所には、最初の利用時にその型を作って再利用する。キャッシュは Java の型の同一性で区別し、別のローダーが定義した同名クラスを混同しない。Java の仕様はファクトリでのキャッシュを認めている。同梱の MethodType · [Java SE 25 MethodType](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodType.html)

| 128回のファクトリ呼び出し | MethodType の生成数 | コンストラクタ内の配列 clone 数 |
| --- | ---: | ---: |
| 引数一つ。内部で作った配列を引き継ぐ | 128 → 128 | 128 → 0 |
| 同じ固定シグネチャを初回から再利用する | 128 → 1 | 128 → 0 |
| 呼び出し元が保持する配列を直接渡す | 128 → 128 | 128 → 128 |

表は共通の準備処理を差し引いた実行回数。公開入口に渡した配列と `parameterArray()` の戻り値をそれぞれ書き換えても、元の型・派生させた型の引数列は変わらなかった。null、`void` 引数、`long` と `double` が2スロットを占める255／256スロット境界も、OpenJDK と比較版で照合した。

### 実行時に選ぶハンドルは、候補数と AOT 後の差で分岐方式を選ぶ

同型の候補が37個ある `(int)int` の呼び出し箇所について、生成 Wasm のターゲット ID の比較列を `br_table` に置き換えた。Java の引数型・戻り型の検査と、表の範囲外・欠番から元の型不一致処理へ進む経路を残した。先頭と後方のハンドルを交互に128回呼ぶと、比較列は **2,240回の ID 比較**、分岐表は **128回の表分岐**。ただし AOT 時間は **182–185 ns/回** と **181–185 ns/回** で重なった。最適化済み core は135バイト縮み、ネイティブ AOT 成果物のサイズは同じだった。この分岐表の導入優先度は、固定呼び出しの直接化と型のコピー削減より低い。

34個のハンドルをそれぞれ7入力で呼んだ238件で、比較列・分岐表・OpenJDK が同じ結果を返した。別の試験で null レシーバーや戻り型不一致でも引数の副作用が残ること、private メソッドを `publicLookup()` で取得できないことも確認した。実行時間は x86-64 Linux、Binaryen `-O3`、Wasmtime 51 の事前コンパイル済み core で、計数命令を外して測った7回の中央値を実行順を変えて2組取った。比較試作の対象は同梱の固定引数の静的ハンドル。差し替え可能な `CallSite` や別モジュールから来るハンドルには汎用入口を残し、自動変換後に実アプリの呼び出し頻度とヒープ使用量を測る。既存のハンドルと CallSite の試験

## 35. 環境変数の値を使う箇所と、存在だけを調べる箇所をリンク時に識別する

現在の [アーカイブランタイム](../src/runtime_cli/archive/language.rs) はインスタンスごとの Rust の表から `System.getenv(String)` が要求した値だけを取り出し、一覧を要求されたときに別途スナップショットを作る。全件を Java にコピーしてから名前を選別する処理はすでに不要になった。以下の Preview 1 の結果は旧方式との比較用に残す。

**✅ 環境変数の存在確認** [変換処理](../src/wasm/bytecode/lower.rs) は同じ基本ブロック内でリテラル名の `System.getenv` の直後に `ifnull` または `ifnonnull` がある場合だけ `system-environment-present` を呼ぶ。名前の公開可否を通常と同じ条件で判定し、設定済みなら値が空でも入力の配列を非 null の印として返す。実際の値は読み取らず、名前を動的に指定する箇所、値を保存・返却する箇所、一覧取得は従来の処理を使う。生成した Wasm にはこの import を提供するランタイムが必要になる。

[環境変数の比較](../tests/compare-environment-presence.sh) は同一の Wasm に設定を渡す場合と渡さない場合、空、非 ASCII、内部設定、null 名、一覧の同一性と不変性を確認した。OpenJDK 8・11・17・21・25 と各2件が一致した。Java 25 向けの `environment-present` で1 KiB の値の存在を繰り返し調べると、デバッグ版の中央値は39,808→4,031 ns/回、Wasm は115,463→115,532 B、検算値はともに998,000だった。

旧方式の `System.getenv(String)` は、最初の呼び出しで環境変数の名前と値をすべて Java の `byte[]` にコピーし、すべてを文字列に変換する。以降の呼び出しも名前を先頭から探す。例えば `System.getenv("TRACE_ON") != null` の結果に必要なのは、実行時にその名前があるかどうかの1ビットだけで、空の値でも結果は真になる。リンク時に呼び出し箇所を調べ、名前と値の用途を記録できる。値は各 Wasm インスタンスで最初に環境を使ったときに取得する。同梱の ProcessEnvironment・[Java SE の getenv(String)](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#getenv(java.lang.String))

### 既知の名前は WASI と Java ヒープの境界で選別する

最初の対象は、到達可能な呼び出しが有限個の ASCII 名を使うアプリとする。名前ごとに用途を集約し、存在確認だけならフラグを、値を返す箇所が一つでもあれば初回に変換した文字列を保持する。Preview 1 では受け取ったレコード上で名前を照合し、Component ではアダプターから名前の長さと照合に必要なバイトを読む。実行時に組み立てる名前、一覧取得、別モジュール、リフレクションからのアクセスを除外できない場合は全件を扱える経路を残す。OpenJDK 用の非公開 `environ()` を直接呼ぶコードには生の全件を返す。Preview 1 の読み取り・[Component のアダプター](../src/wasm/environment/component.rs)・[WASI の環境インターフェース](https://github.com/WebAssembly/wasi-cli/blob/main/wit/environment.wit)

合成した128変数で試作を比較した。先頭126個は3バイトの名前と256バイトの値、末尾2個は `APP_NAME=μ=青🙂` と256バイトの値を持つ `TRACE_ON`。アプリは `APP_NAME` の値と、`TRACE_ON` および未設定の `OPT_MISS` の有無を1回ずつ調べる。

| 初回の3呼び出しで発生した処理 | 現行 | 値を初回の名前検索時に変換 | Java 側で既知の3名を選別 | Preview 1 の読み取り時に選別 |
| --- | ---: | ---: | ---: | ---: |
| 文字列に変換した名前／値の数 | 128／128 | 128／2 | 0／1 | 0／1 |
| 呼び出し時の `String.equals` 回数 | 383 | 383 | 0 | 0 |
| 境界で作成した名前・値用の `byte[]` 数 | 256 | 256 | 256 | 2 |
| その配列にコピーした合計バイト数 | 32,916 | 32,916 | 32,916 | 10 |

選別版も初回に名前の生バイトを照合する。最後の列の配列2個は、採用した値の10バイトと、試作で存在を示すために共有した長さ0の配列。Component でも同じ入力で、アダプター内部の長さ取得が256回から129回、最大8バイトの取得が4,194回から4回になった。ホストから環境一覧を受け取る `get-environment` はどちらも1回で、ホスト側の転送とアダプターの一時メモリには全件分が残る。

### 適用する規模と互換性を確かめる

Preview 1 の AOT 試作では、初回の3呼び出しは **573–630 µs から 89–111 µs** になった。一方、環境変数が2個のときは現行 **18–19 µs**、選別版 **18–20 µs** だった。動的な名前で128個すべての値を読む例では、値の変換を初回検索まで遅らせると **659–726 µs から 825–837 µs** に延びた。実装の優先順位は、多数の設定のうち少数の既知名だけを読むアプリが先。各時間は x86-64 Linux、Binaryen `-O3`、Wasmtime 51 の事前コンパイル済み core を使い、新しい Store 上でゲスト内から測った。起動・インスタンス生成を除き、実行順を変えた2組の各7回の中央値を示す。Java と生成 Wasm を手で置き換えた結果であり、自動変換の導入時には実アプリの割り当て量とピーク RSS も測る。

互換性試験には欠落、空文字、重複名、大小文字、非 ASCII の値、値に含まれる `=` を含めた。13組で現行と選別版の結果が一致し、重複がない11組は Linux の OpenJDK 25 とも一致した。Preview 1 では重複時に先頭を採用する挙動と、必要な名前がすべて見つかった後でも NUL 終端の欠落を検出する挙動を保つ。null 名の例外、初回アクセスのタイミング、インスタンス間での値の分離も変換の条件とする。

名前の文字コードには既存の互換性差がある。Preview 1 に名前が1バイトの `FF`、値が `A` のレコードを渡すと、現行は名前を置換文字に変換し、`System.getenv("\uFFFD")` が `"A"` を返す。同じ生バイトを渡した Linux の OpenJDK 25（`LC_ALL=C.UTF-8`）では `null` だった。汎用検索を Unix と互換にする際は、問い合わせ名を対象の文字コードで符号化し、受け取った元の名前とバイト単位で照合する。これを、照合後に値を Java 文字列へ変換する処理と分けて試験する。[OpenJDK の Unix 版 ProcessEnvironment](https://github.com/openjdk/jdk25u/blob/master/src/java.base/unix/classes/java/lang/ProcessEnvironment.java)

## 36. ランタイムと一緒に最適化する機能と外部 Wasm に分ける機能

**最初に結合を強める対象は、Servlet・HTTP クライアント・NIO が受け渡す本文バッファと、そのバッファを消費する処理である。** 大きなデータを誰が所有し、1要求で何回境界を越えるかで配置を決める。小さな Java オブジェクトやコールバックを頻繁に往復させる処理は、アプリと同じ WasmGC ヒープに置く。バイト列、行のまとまり、画像などを一度渡して仕事を完結できる処理は、独立した AOT 済み Wasm として配布できる。Java 実装か Rust 実装か、また JDK の `native` 宣言の有無は、配置とは独立に選べる。

### 別モジュール化の費用を AOT で比較した結果

2個の Wasm core が同じリニアメモリを参照し、入力の各8バイトを順に読んで同じ64ビットのハッシュを求める試作を作った。別 core の呼び出しだけを変え、3方式ともコピー量はゼロとした。

| 64 KiB を処理する場所 | モジュール間の計算呼び出し数 | 1件当たりの時間 |
| --- | ---: | ---: |
| 呼び出し側の core で全体を走査 | 0 | 7.45–7.47 µs |
| 別 core から8バイトずつ取得し、呼び出し側で集計 | 8,192 | 20.49–21.23 µs |
| 別 core に全体の集計を依頼し、結果だけ返す | 1 | 7.36–7.51 µs |

x86-64 Linux、Wasmtime 51。2個の core を個別にネイティブ AOT コンパイルした。入力生成・インスタンス化を除き、ゲストの単調時計で768件をまとめて測定した。実行順を変えた2組の各7回の中央値で、入力を変えた各回で3方式の結果も照合した。これは共有リニアメモリでの計算時間であり、実際の Servlet の応答時間や、独立した Component 間でバイト列を転送する費用は別途測る。

### 配置する機能と優先順位

| 優先する用途 | ランタイムやアプリと一緒に最適化する部分 | 任意で配布する部分と確認事項 |
| --- | --- | --- |
| **1. Servlet・HTTP クライアント・NIO の本文転送** | 転送中のチャンクの所有者、利用範囲、読み書きの再開を共通化する。対応する入力から出力への中継はチャンクのまま渡す。アプリが `byte[]` を要求したときは、その配列へまとめてコピーする。 | コンテナのハンドラーは HTTP を使う配備でリンクする。同期・非同期、遅い送信先、途中切断、トレーラー、`flush` による応答確定を試す。ラッパーやフィルターが読み書きを変更する場合はそれを通す。[Servlet 6.1](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1) |
| **2. Web API の JSON 入出力** | Jackson を使う WAR では、既知の型・設定に限り、UTF-8 の本文からフィールド名を照合して Java の値を組み立てる。出力は同じバッファに直接 UTF-8 を書く。オブジェクトや各トークンをホストへ渡す呼び出しと、途中の全文字列を省ける。 | Jackson の API・版・登録モジュールはアプリが選ぶ。まずストリーム API の対応箇所を置き換え、型と設定が閉じる場合に型別コードを生成する。独自シリアライザー、setter の副作用、数値精度、エラー位置は元の実装と比較し、実行時の設定変更には通常の Jackson を使う。[Jackson Core](https://github.com/FasterXML/jackson-core) · [Jackson Databind](https://github.com/FasterXML/jackson-databind) |
| **3. ZIP・gzip・チェックサム** | 入出力をブロック単位で渡し、ストリームが出力領域を再利用できるようにする。現行のホスト版 ZIP は、直接バッファへの出力でも各 `step` で作業用 `Vec` を確保してコピーしている。所有権が確定した経路からこの確保を減らす。 | 圧縮・展開は共通ランタイムで提供する。小さな配列のチェックサムはゲスト内、既にホストが所有する大きな本文はホスト側で連続処理する案を比較する。残り入力、辞書、途中 flush、重なるバッファ、異常終了後の解放を照合する。[ZIP のホスト実装](../src/runtime_cli/zip_stream.rs) |
| **4. ヘッドレス画像・フォント** | `BufferedImage` の画素、合成、字形キャッシュを同じ所有元に置き、デコード → 描画 → エンコードの途中で全面コピーが繰り返されるのを防ぐ。公開した可変画素配列と部分画像の共有を保つ。 | 画像を使うアプリ向けに描画を追加し、PNG/JPEG、フォント、追加の ImageIO provider を個別に選ぶ。第20節の Pixman 比較を出発点に、小さい矩形から帳票1枚までを転送込みで測る。 |
| **DB 集計が多いアプリの JDBC** | ドライバーが対応する場合は、カーソルと I/O 待機をランタイムにつなぎ、要求した行をバッチでゲストへ渡す。`ResultSet` の列読み取りはゲスト内で行い、セルごとのホスト呼び出しを省く。 | JDBC ドライバー、DB 固有型、プールは配備単位で選ぶ。前方読み取りのカーソルから始め、`wasNull()`、LOB のストリーム、キャンセル、トランザクション、先頭1行だけで close した場合の過剰読取を試す。[JDBC ResultSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/ResultSet.html) |
| **接続待ちが多いアプリの非同期 I/O** | HTTP と NIO の待機・期限・キャンセルをスケジューラーの待機に接続し、準備ができた操作をまとめて再開する。Future やユーザーの例外・コールバックは Java ヒープ上で扱う。 | イベントループを持つフレームワークはアプリ側に置く。選択された Executor、コールバック順序、再入、キャンセルと完了の競合を保てるアダプターだけを用いる。同時接続数を増やして起床回数と p95 を測る。スケジューラー · [バイナリ HTTP の非同期処理](../src/runtime_cli/archive/http/asynchronous.rs) |
| **HTTPS の中継と大容量転送** | ホストが接続と TLS を既に所有する構成では、その接続上の受信・送信バッファを HTTP の本文処理と連携させる。暗号化済みレコードを Java ヒープへ往復させる設計を避けられる。 | アプリが選んだ JSSE provider、鍵・信頼マネージャー、独自の `SSLEngine` はその構成で使う。ホストへ委ねる範囲は API から観測できるセッション、ハンドシェイク、バッファ位置、委譲タスクを保てる場合に限定する。[SSLContext](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLContext.html) · [SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html) |

第1候補には現行コードから確認できる根拠がある。ソース版の Servlet は受信チャンクを `chunkWord` で8バイトずつ Java の内部配列に移し、`read(byte[], off, len)` で呼び出し側の配列に再コピーする。満杯の 8 KiB なら、本文を取り出すだけでアダプターを1,024回呼ぶ。バイナリ WAR の応答側は既に配列範囲を1回で Rust に渡せるが、Rust が WasmGC 配列から各バイトを個別に読む。前者はチャンク一括転送、後者は GC 配列からの取り出しと中継時の配列生成を測る。WasmGC 配列をリニアメモリのアドレスとして渡すことは前提にしない。ソース版の受信 · [受信アダプター](../src/wasm/http/servlet/request.rs) · [バイナリ WAR の送信](../src/runtime_cli/binary_servlet/response_output.rs)

### Applet と Swing および AWT の対象範囲

**✅ ヘッドレス Applet**　`java.beans.AppletInitializer` と `java.applet` のインターフェイスを維持し、ヘッドレス時の `Applet` 生成は `HeadlessException` とする。[HeadlessAppletProbe](../tests/fixtures/HeadlessAppletProbe.java) で直接生成、サブクラス、リフレクション、`Beans.instantiate` の例外と初期化コールバックの有無をOpenJDK 8・11・17・21・25 と比較した。

**Applet と AWT のブラウザー表示**　WebSocket 経由のブラウザー表示モードとして、`java.awt` の完全実装および `java.applet`（`AccessibleApplet` を含む）を対象とする。通常の JAR の変換時に起動クラスを固定し、同じ Wasm を `run` と `serve` で使う。明示指定時はマニフェストの `Main-Class` を省略できる。`run` は当面ヘッドレスとして起動し（OS ネイティブ GUI は当面実装しない）、`serve` はブラウザー表示を配信する。既存の Servlet と HTTP コンポーネントも従来どおり `serve xxx.wasm` で配信し、待ち受け先は `--listen HOST:PORT` に統一する。

| 変換 | `run xxx.wasm` | `serve xxx.wasm` |
| --- | --- | --- |
| `compile --applet-class=example.Clock app.jar -o xxx.wasm` | ヘッドレスのため生成時に `HeadlessException` | 接続時に生成し、初期化と開始、切断時に停止と破棄 |
| `compile --main-class=example.Editor app.jar -o xxx.wasm` | ヘッドレスで `main` に引数を渡す | `main` が表示したフレームをブラウザーに送る |

JavaWC のコンパイラで[表示用のクラス](../src/wasm/bytecode/link/browser/View.java)を組み込む。アクセシビリティを重視し、標準部品は HTML、独自描画は PNG を Canvas に表示するハイブリッド方式とする。[Applet の例](../tests/fixtures/BrowserApplet.java)では `AccessibleApplet` の役割と状態、子部品の追加・削除を検査し、名前と説明を HTML の領域に反映する。[表示設定の例](../tests/fixtures/BrowserStyles.java)では、カーソル、文字色、背景色、フォントを `AccessibleComponent` から設定し、ブラウザーで計測した文字幅を HTML の表示幅と比較する。[操作の例](../tests/fixtures/BrowserActions.java)では、Java Accessibility API を通したボタンの実行、リストの選択、スクロールバーの値変更、チェック状態の通知を検査する。[テキストの例](../tests/fixtures/BrowserText.java)では、`AccessibleText` からの文字・単語・文の取得と、HTML の入力欄と Java の間での選択範囲・キャレット位置の同期を検査する。[メニュー・ウィンドウのアクセシビリティの例](../tests/fixtures/BrowserMenuAccess.java)では、`Frame`・`Dialog`・`ScrollPane`・`Canvas`・`Label`・`Choice` と `MenuBar`・`Menu`・`PopupMenu`・`MenuItem`・`CheckboxMenuItem` の `AccessibleContext`（役割・状態・親子関係・`MenuItem` の `AccessibleAction`）を検査する。[差分描画とホイールの例](../tests/fixtures/BrowserPaintWheel.java)では、`Canvas` の部分再描画（`repaint(x, y, w, h)` およびピクセル差分矩形の `patch` PNG 転送・無変化フレーム省略）と `MouseWheelListener` / `MouseWheelEvent` を検査する。ブラウザーとの間では WebSocket で部品の状態と操作を交換する。[ブラウザー用のテスト](../tests/compare-browser.sh)では、ボタン、テキスト入力、チェックボックス、ラジオボタン、選択リスト、スクロールバー、アクセシブルな名前、再描画とライフサイクルを検査する。配置には FlowLayout、BorderLayout、GridLayout、CardLayout、GridBagLayout と座標指定を使える。[フォームの例](../tests/fixtures/BrowserGridBag.java)では制約と余白のコピー、セルの結合、重みによる余剰幅の分配、配置の変更を扱う。[表示方向の例](../tests/fixtures/BrowserDirection.java)では、右から左への切り替え、最小サイズを使った縮小、ベースライン揃えを扱う。ブラウザーが配置を終えると、次の操作時に Java から列幅・行高、重み、原点、指定座標のセルを取得できる。表示中の子部品についても親を基準とした座標と寸法を取得でき、`findComponentAt` で入れ子の部品を検索できる。[画面切り替えの例](../tests/fixtures/BrowserCards.java)では ScrollPane の位置を Java から設定し、ブラウザーでのスクロールを AdjustmentListener で受け取る。

`EventQueue.invokeLater` は起動処理やコールバックが戻った時点で保留中の処理を順に実行する。マウス、キー、フォーカスの基本イベントとウィンドウの開始・終了通知を扱う。[部品のイベントの例](../tests/fixtures/BrowserComponentEvents.java)では、Java の指定とブラウザーの配置結果から移動・サイズ変更を通知し、表示・非表示の切り替えとリスナーの解除も検査する。[フォーカスの例](../tests/fixtures/BrowserFocus.java)では、Tab キーによる移動と、親の変更に伴う削除・追加の通知順を検査する。移動後は独自の `FocusTraversalPolicy` を設定し、Tab と Shift+Tab での移動、Java からの前後移動、ポリシーの解除を検査する。[メニューとダイアログの例](../tests/fixtures/BrowserMenus.java)では、サブメニュー、チェック付き項目、ショートカット、モーダルとモードレスの両方を扱う。モーダル時はダイアログを閉じるまで呼び出し元を待たせる。[複数フレームの例](../tests/fixtures/BrowserFrames.java)では同じページ内のフレームごとに入力先を切り替え、右クリックでポップアップメニューを開く。独立したイベント配送スレッド、OS ウィンドウ、ファイルダイアログ、完全なフォーカス制御は未実装。詳細は[対応表](COMPATIBILITY.md#browser-display)を参照。

**✅ ヘッドレス向けの API 集計** ブラウザー表示用の実装はヘッドレス向け集計には含めない。ヘッドレス集計では `java.awt.datatransfer`、`java.awt.desktop`、`java.awt.dnd`、`java.awt.event`、`java.awt.im` とその配下（`java.awt.im.spi` を含む）、およびウィンドウ、GUI 部品とレイアウト、キーボード・ポインター操作、画面操作の自動化、画面表示用のバッファ戦略を除外する。ヘッドレス対象に残す判定、色、画像処理は `bash tests/compare-runtime.sh --headless-awt` で OpenJDK 8・11・17・21・25 と比較し、全 15 件が一致した。

**✅ ImageIO のプラグイン登録と形式一覧** [比較テスト](../tests/compare-image-plugins.sh)で OpenJDK 8・11・17・21・25 と手動登録、`META-INF/services` からの検出、登録解除、`scanForPlugins()` による再検出を照合した。読込用・書込用の形式名、MIME 型、拡張子の重複を除き、拡張子一覧が null のときの Java 8 の例外も再現する。明示的に生成した独自 `ImageReader` の `read(int)` と、独自 `ImageWriter` に画像を渡す両オーバーロードも確認した。形式名、拡張子、MIME 型によるリーダー・ライター検索では、組み込みのライターと登録済みの独自プロバイダーを照合する。独自リーダー・ライターの生成はイテレーターの `next()` まで遅らせる。登録処理への到達が後から判明した場合は該当する ImageIO の関数を再生成する。独自プロバイダーを使わない `ImageIoGifProbe` の Java 25 向け Wasm は変更前240,765 B、無条件に組み込むと248,959 B、到達判定後240,883 B。

**✅ 独自形式の自動選択**　[プラグイン比較](../tests/compare-image-plugins.sh)で手動登録とサービス登録の両方を OpenJDK 8・11・17・21・25 と照合した。入力は `canDecodeInput` の後に位置を復元する。出力は `ImageTypeSpecifier` と `canEncodeImage` で選び、対象外の画像は出力を開く前に拒否する。標準画像型 13 種と形式名の大文字・小文字の組み合わせも比較した。バイトストリームと ImageIO 専用ストリームで独自形式を往復し、入力のクローズと出力のフラッシュも確認した。

**✅ RGB PNG の透過色を比較済み**　8 ビット RGB の `tRNS` は Java 8 では無視し、Java 11 以降は一致する画素がない場合も既定の出力を `TYPE_4BYTE_ABGR` にする。RGBA は全画素が不透明でもアルファを保持する。明示した出力型と既存画像のバンド数を別々に検査する。Java 8 の明示的な ImageReader 用に入力を開く際の import を追加した。旧 Wasm の import は従来のまま利用でき、Java 8 の透過色の動作を反映するには再変換する。[領域と型の比較](../tests/fixtures/ImageReaderRegionProbe.java) と [Adam7 の比較](../tests/fixtures/ImagePngPassProbe.java) を OpenJDK 8・11・17・21・25 で確認した。

**✅ PNG・BMP の独自パレット**　新規画像でも、PNG の 1・2・4・8 ビット、BMP の 1・4・8 ビットの色番号を保持する。標準パレットは従来どおり計算で求め、独自の色表は画像ごとに一度だけ転送して部分画像と共有する。PNG は透過・半透明、BMP は不透明な色表として扱う。[比較テスト](../tests/compare-image-indexed.sh) で、短い色表や同色の複数登録を含む 25 ファイルの全体・部分読込、間引き、色の変更、部分画像の書込と相互読込、PNG の Adam7 の最初の 5 パスとバンド 0 を指定したインターレース出力を OpenJDK 8・11・17・21・25 と照合した。[OpenJDK 8 の BMP 再読込時の差異](ISSUES_OpenJDK.md#bmp-repeat)も記録した。

**✅ 標準パレット PNG の色番号を保持**　`TYPE_BYTE_INDEXED` の既定の 256 色は、ランタイムで 216 色の RGB と 40 階調のグレーから生成する。PNG の書込では `getRGB` による全画素分の中間配列を省き、元のラスターから最大 4,096 サンプルずつ取得する。読込ではパレット全体と透過情報を検査し、標準パレットまたは不透明な黒から白までの等間隔の 256 階調と一致すれば色番号をそのまま保持する。既存の単一バンド出力先には独自パレットの画像からも色番号を転送できる。

[PNG の相互読込](../tests/fixtures/GrayPngWriterProbe.java) で全 256 色と全画素の色番号、部分画像、間引き、Adam7 の部分パスを照合した。等間隔のグレー256階調の通常画像と Adam7 画像でも全パレット項目と復号後の画素を OpenJDK 8・11・17・21・25 と照合した。[出力先の比較](../tests/fixtures/ImageReaderRegionProbe.java) は透過・半透明の独自パレットを持つ 2・8 ビット画像から型 10・11・12・13 への転送も対象とする。`tools/low-load bash tests/compare-image-io.sh --gray`、同じスクリプトの `--passes`、`tools/low-load bash tests/compare-image-readers.sh` の計 15 件が Java 8・11・17・21・25 で一致した。

**✅ グレースケール PNG の階調保持**　透過色指定のない静止画で、1・2・4・8・16 ビットのサンプルを `png` から直接読み取る。`ImageIO.read` と `ImageReader.read` は1・2・4 ビットで `TYPE_BYTE_BINARY`（2・4・16 色のグレーパレット）、8 ビットで `TYPE_BYTE_GRAY`、16 ビットで `TYPE_USHORT_GRAY` を生成する。元のサンプルを 8 ビット RGBA に展開する中間バッファーを省く。既存の 1 バンド画像には出力先の深度に換算して直接転送する。[比較テスト](../tests/fixtures/ImageReaderRegionProbe.java)で OpenJDK 8・11・17・21・25 の画像型、サンプル値、RGB 変換、パレット、部分画像からの書込、間引き、転送位置と例外を照合した。

**✅ グレースケール PNG の透過色とアルファ**　グレーの `tRNS` を Java 8 では無視し、Java 11 以降の既定の読込ではグレーとアルファの 2 バンドを持つ `TYPE_CUSTOM` を返す。透過色は出力深度に換算したグレー値と比較し、不透明時のアルファは入力深度に従う。明示的なアルファを持つ PNG は全対象版で各バンドの 8・16 ビット精度を保つ。両バンドを既存の 1 画素 32 ビットの領域に収め、PNG への再出力では元の値を直接転送する。[比較テスト](../tests/fixtures/ImageGrayKeyProbe.java)（`tests/compare-image-readers.sh --gray-key`）で OpenJDK 8・11・17・21・25 と、5 種類の入力深度、Adam7 の部分読込、深度が異なる既存画像への転送、画素の変更、部分画像の書込と再読込を照合した。

**✅ グレースケール PNG の書込**　[比較テスト](../tests/compare-image-io.sh) の `--gray` で同じ 5 版と [5 種類の深度](../tests/fixtures/GrayPngWriterProbe.java) の画像を交換し、PNG ヘッダーの色種別・深度と復号した全サンプルを照合した。元のラスターから開始位置と行間隔を取り、最大 4,096 サンプルずつ読み取って 1 行分をエンコーダーへ渡す。全画面の `getRGB` と RGBA への変換を省き、16 ビットの下位桁も保持する。

**グレースケール PNG の計測**　Linux の開発ビルドで Java 25 向けに同じ JAR を変換した。2,048×2,048 の `TYPE_BYTE_GRAY` に `(x + y) & 255` を設定し、キャッシュを無効にした ImageIO から `ByteArrayOutputStream` へ出力した。各版 1 回の予熱後、別プロセスで旧・新・新・旧・旧・新の順に実行した。書込時間は `System.nanoTime()` で `ImageIO.write` のみを、最大常駐メモリは `/usr/bin/time -f %M` でプロセス全体を測った。各 3 回の中央値で、書込時間は 1,567 ms から 338 ms、最大常駐メモリは 194,592 KiB から 135,840 KiB になった。出力は 125,503 B から 8,605 B、アプリ Wasm は 181,968 B から 182,413 B になった。規則的な入力を使い、PNG の色種別とエンコーダーも変わっているため、圧縮率や速度差は画像一般には適用できない。

**✅ 独自 RenderedImage の型判定と入出力**　[比較テスト](../tests/compare-image-readers.sh) の `--rendered` で、[独自画像](../tests/fixtures/ImageRenderedProbe.java) に組み込みのサンプルモデルとカラーモデルを使った。OpenJDK 8・11・17・21・25 の型判定と読込は計 432 行、書込側は計 1,089 行の出力が一致した。後者には型情報と領域指定の結果も含む。

- `ImageTypeSpecifier` のコンストラクターと `createFromRenderedImage` は画素を要求せず、標準 13 型の型番号、バンド数と成分数を返す。`readAsRenderedImage` は読込条件を渡し、TIFF では全体から完全な間引き周期の範囲を選ぶ。TIFF は圧縮入力をメモリ上に保持し、`getTile`・`getData(Rectangle)`・`readTile` で要求範囲にかかるタイルやストリップだけを復号する。間引き率とバンド指定はビュー作成時に保存する。出力オフセットはラスタに反映し、表示寸法には加えない。[比較テスト](../tests/fixtures/ImageTiffLazyProbe.java)では先頭タイルだけを破損させ、色モデル取得と末尾タイルの復号に影響しないことも確認した。OpenJDK 11・17・21・25 と各 53 行を照合し、端のタイルの原点・画素、間引き時の表示寸法とラスタ寸法、破損タイル取得時の例外と原因が一致した。
- `ImageIO.write` と `ImageWriter.write` は画像に一致する単一タイルなら画素配列・先頭位置・行間隔をそのまま参照する。複数タイルなどは `getData()` のラスターを使う。領域の原点を補正してから間引き、呼び出し元の `ImageWriteParam` は変更しない。
- JPEG・GIF・PNG・BMP・WBMP と Java 11 以降の TIFF で原点 (0, 0)、(3, -3)、(-2, 2) を比較した。[OpenJDK の差異](ISSUES_OpenJDK.md#rendered-origin) を踏まえて参照画像は可視領域を原点ゼロにコピーし、可逆形式では元画像の全画素も照合した。

**✅ 標準 13 型を指定した画像読込**　[比較テスト](../tests/compare-image-readers.sh) の `--destination-types` で、同じ入力に対する `ImageIO.read`、`ImageReader.read` の既定値と `setDestinationType` の全標準型を比較した。JPEG・GIF・BMP・WBMP・PNG と Java 11 以降の TIFF が対象。OpenJDK 8 で 360 件、11・17・21・25 で各 465 件（計 2,220 件）の型、全画素の RGB ハッシュ、成分ごとのオフセット、例外クラスが一致した。[入力と照合項目](../tests/fixtures/ImageDestinationProbe.java)。

- YCbCr JPEG のグレー指定は Y を直接取り出す。RGB 直接符号化の JPEG では同じ指定に対して `IllegalArgumentException` を返す。Adobe APP14 の色変換指定が成分名と異なる場合、APP14 を優先する。グレー JPEG の BGR 指定も受け付け、未対応の標準型には `IIOException` を返す。
- GIF・PNG の不透明な独自パレットで同じ深度の標準型を指定した場合、Java 8 は標準パレットを使い、11 以降は異なるパレットを拒否する。透明色を含む 2 色パレットも全版で比較した。指定なしでは元の色を保つ。
- 8 ビット RGB・RGBA・乗算済み RGBA の TIFF は内部の画素格納を維持し、公開型を `TYPE_CUSTOM`、バンドのオフセットを RGB 順または RGBA 順にする。旧 Wasm は従来の読込口と既定型を使う。未対応型の拒否は旧 Wasm にも適用する。

**✅ ImageReader の先頭画像と領域指定**　[比較テスト](../tests/compare-image-readers.sh)で PNG・BMP・GIF と Java 11 以降の TIFF を OpenJDK 8・11・17・21・25 と照合した。領域、間引きと開始位置、正負の転送先座標、既存画像への書き込み、再読込、入力の差し替えを検証した。OpenJDK が生成した 8 ビット RGB・RGBA の PNG では、出力型 1〜6 を指定し、復号画像の型・画素と非対応の組み合わせの例外を照合した。Java 8 の BMP は再読込前にストリームを巻き戻し、入力を設定し直す。圧縮データは入力の変更・リセット・破棄まで保持する。PNG のバンド指定、Adam7 と GIF の部分パス読込を除き、領域を指定しても復号時の中間画像は全体分を確保する。[残課題「画像コーデック」](#todo-images)。

**✅ ImageReader の複数画像の探索と読み出し**　[比較テスト](../tests/compare-image-sequences.sh)で OpenJDK 8・11・17・21・25 の GIF・連結 JPEG と、11 以降の複数ページ TIFF を照合した。先頭だけなら索引を作らず、画像数の探索または 2 枚目以降の指定時に各画像の位置を記録する。別の画像を復号せず、指定した画像の幅・高さと画素を取得する。3 枚の画像の順不同の読み出し、前方向の制限、範囲外の例外、入力の再設定を比較した。コメント内に画像マーカーを含む JPEG は OpenJDK 8 が読み出しに失敗するため、追加比較は 11 以降で行った。GIF は各フレームの画像を返し、アニメーションの合成は行わない。

**✅ GIF のインターレース指定の継承**　`ImageWriter.write` の書込パラメーターが `null` または `MODE_COPY_FROM_METADATA` のとき、`IIOImage` の画像メタデータからインターレース指定を取得する。ネイティブ形式と追加形式にある `javax_imageio_gif_image_1.0` の `ImageDescriptor.interlaceFlag` を優先し、標準形式では `Compression/NumProgressiveScans` が 1 を超える場合に有効にする。明示した `MODE_DISABLED` と `MODE_DEFAULT` はメタデータに優先する。[GIF の比較](../tests/fixtures/ImageIoGifProbe.java)では OpenJDK 8・11・17・21・25 ごとに、不正な走査回数・範囲外の幅・メタデータなしを含む 36 通りで出力ファイルのフラグと書込パラメーターが変更されないことを確認した。ほかのメタデータとパレットの保持は[残課題](#todo-images)。

**✅ GIF・TIFF の独自パレット**　GIF はフレームの局所色表を全体色表より優先し、透明色の番号も保持する。8 色の表は 16 色、32・64・128 色の表は 256 色に拡張し、余った項目を黒で埋める。保存時は色番号を直接 LZW に渡す。TIFF は 1・2・4・8 ビットの色番号を保持し、色表の各成分を 16 ビットから 8 ビットへ変換する。書込では各値を 257 倍して RGB 別に並べる。[比較テスト](../tests/compare-image-indexed.sh) の `--gif` は OpenJDK 8・11・17・21・25 で 16 ファイル、`--tiff` は 11・17・21・25 で 4 ファイルを使い、部分画像を相互に読み書きして色表と色番号の一致を確認した。両形式でバンド 0 を指定した間引き出力も比較した。Java 25 では [TIFF の比較](../tests/compare-image-tiff.sh) で 1・2・4・8 ビットの独自パレットを持つストリップとタイルも照合した。

**✅ GIF の単一画像の読み書き** [相互比較](../tests/compare-image-gif.sh)で OpenJDK 8・11・17・21・25 と全透明画像、半透明を含む部分画像、256色、多色画像、単色画像を交換し、復号結果を照合した。白黒2色、等間隔のグレー4・16・256階調、標準256色の画像と8ビットグレーの画像では、元の色番号または階調を行の出力順に取得し、全画素分の RGBA 配列と再量子化を省く。読み込み時は不透明な白黒2色と等間隔のグレー4・16階調を `TYPE_BYTE_BINARY`、標準256色と等間隔のグレー256階調を `TYPE_BYTE_INDEXED` として保持する。[パレットの比較](../tests/fixtures/ImageGifPaletteProbe.java)では部分画像の間引き、パス指定、既存画像への転送、再保存の結果が OpenJDK 8・11・17・21・25 と一致した。その他の画像の書き込みはアルファ値が255未満の画素を透明色にまとめ、逆順走査と八分木でパレットを作る。GIF の書き込みパラメーターは LZW（Java 8 では lzw も可）に対応し、MODE_DISABLED で順次、MODE_DEFAULT でインターレース出力する。メタデータなしの既定出力は高さ 2〜4 のみ順次とする。再量子化する場合の行の並べ替えには量子化後の RGBA バッファーの空き領域を使う。読み込みは1画素1バイトのインデックスから WasmGC の画素配列へ変換し、ホストの全面 RGBA バッファーを省く。先頭から 1〜4 パスの読み込みでは必要な行まで LZW を復号する。新規画像の未読行にはパレットの先頭色を使い、既存画像では間引きと領域指定を反映して未読行を保持する。開始パスが 1 以上の場合、OpenJDK は全行を未読とする。javawc は現状全行を読み込む。[高さ別の比較](../tests/fixtures/ImageInterlacedGifProbe.java)では、OpenJDK で生成した同一のインターレース GIF を両側で復号した。各行に 1 から順に色を付けると、OpenJDK 8・11・17・21・25 では高さ 2・3・4 の出力がそれぞれ 11・112・1421 となり、javawc は元の 12・123・1234 を保持する。高さ 1・5・6 は一致した。行の欠落を再現するかは確認中。[残課題「画像コーデック」](#todo-images)。

**✅ TIFF の相互読み書きを確認済み** [比較テスト](../tests/compare-image-tiff.sh)で OpenJDK 11・17・21・25 と RGB・RGBA の画像を交換して画素を照合した。追加の11種類でストリップと端に余白があるタイル、非圧縮・PackBits・Deflate・LZW、1・2・4・8ビットのパレットから展開した画素を比較した。オフセット表、サイズ表、差分復元を伴わない非圧縮ブロックは入力を直接参照し、PackBits と LZW は各ブロックの展開サイズを制限する。既定の出力は非圧縮の単一ストリップ。明示的な [ImageWriter](../tests/fixtures/ImageTiffWriterProbe.java) では、非圧縮・LZW・PackBits・ZLib・Deflate の 5 方式をストリップとタイルの両方で書ける。タイル寸法を 16 の倍数へ丸め、端の余白をゼロで埋める。[OpenJDK での検査](../tests/fixtures/TiffOutputCheck.java) で圧縮タグ、タイル寸法、復号画素を照合する。JPEG 圧縮は既定で不透明な RGB の各ストリップ・タイルを独立した JPEG として格納し、YCbCr と 4:2:0 のタグを付ける。OpenJDK 11・17・21・25 で双方の JPEG 圧縮 TIFF を復号し、グラデーション画像の各色成分の平均絶対誤差が 5 以下であることを比較した。共有 JPEG テーブル（タグ 347）付きのストリップとタイルも読み込む。テーブルを一度検査し、各ブロックを復号するときだけ作業バッファーを再利用して結合する。書き込みでは `IIOImage` に `TIFFDirectory.getAsMetadata()` でタグ 347 を渡すと、量子化・ハフマンテーブルを一度だけ格納する。各ブロックのテーブルが一致することを確認して重複を除く。空のタグでは出力品質に応じたテーブルを作り、8ビットの量子化表 0・1 が揃っていればその値を使う。DC・AC の表 0・1 が揃い、標準のハフマン表と異なる場合は、量子化した係数を維持して符号を書き換える。BigTIFF は有効な1×1の入力に対しても4版の OpenJDK が `null` を返したため、拡張対応の要否を確認中。[残課題「画像コーデック」](#todo-images)。

**✅ TIFF の共有 JPEG テーブル**　OpenJDK 11・17・21・25 とストリップ・タイルを相互に復号し、[出力検査](../tests/fixtures/TiffOutputCheck.java)でタグ 347 の有無と各ブロックからのテーブル除去を確認した。[試験画像](../tests/fixtures/ImageTiffWriterProbe.java)の 151×41 画素、品質 0.75 固定、Java 25 向け javawc 出力で、ストリップは 1,937 から 1,384 バイト、48×32 タイルは 6,193 から 2,220 バイトに減った。比較時は非共有側の品質も 0.75 にそろえた。削減量はブロック数に依存する。

**✅ TIFF の CCITT 圧縮**　1ビット白黒画像で RLE・T.4・T.6 の読み書きに対応した。T.4 出力では1次元符号化と2次元符号化を交互に使い、各ストリップ・タイルの先頭で参照行を初期化する。[比較テスト](../tests/compare-image-tiff.sh)で OpenJDK 11・17・21・25 と幅 2,701 の複数ストリップ、端数のある 48×32 タイルを交換し、全画素と各圧縮ブロックの SHA-256 を照合した。RGB 画像の圧縮指定は `IIOException` で拒否する。1画素ごとに白黒が交替する行は OpenJDK 11 が自身の RLE 出力の復号時に例外を返したため、Rust の往復テストで確認した。任意拡張の非圧縮モードには対応しない。

**✅ JPEG テーブルを比較済み** [比較テスト](../tests/compare-jpeg-tables.sh)で OpenJDK 8・11・17・21・25 の量子化・ハフマンテーブル、標準定数、スケーリング、入力検証と配列のコピーを確認した。

**✅ ImageIO の読込・書込パラメーターを Java 8・11・17・21・25 で比較済み** [比較テスト](../tests/compare-image-params.sh)で `IIOParam` の領域、間引き、バンド、座標、コントローラーと `ImageReadParam` のパス指定、出力先を確認した。`ImageWriteParam` と BMP・JPEG の設定では圧縮モード、品質の初期化、プログレッシブ出力、BMP の上下方向、JPEG の量子化表・ハフマン表のコピーを照合した。品質の範囲外を示すメッセージは Java 8 と 11 以降で異なる。

**✅ 順次読込のパス指定**　[ImageReader の比較](../tests/fixtures/ImageReaderRegionProbe.java)で、非インターレース PNG・BMP・WBMP は OpenJDK 8・11・17・21・25、TIFF は 11・17・21・25 と照合した。`setSourceProgressivePasses` で開始パスを 0・1・7、パス数を 1 とした場合も、指定なしと同じ全画素を返す。JPEG と GIF の開始パスの扱いは別途確認中。

**✅ PNG の Adam7 出力と読込パスの選択**　[相互比較](../tests/compare-image-io.sh) の `--passes` で OpenJDK 8・11・17・21・25 と [RGB・RGBA・グレースケール・白黒の画像](../tests/fixtures/ImagePngPassProbe.java) を交換した。書込は `MODE_DEFAULT` で 7 パスを 1 本の zlib ストリームに順次格納する。`MODE_DISABLED` とメタデータを指定しない `MODE_COPY_FROM_METADATA` は通常出力。Java 11 以降は Deflate の圧縮設定を受け付ける。`--gray` では 1・2・4・8・16 ビットの部分画像に領域と間引きを指定し、空のパスが生じる幅 5・高さ 1 の画像も確認した。

`setSourceProgressivePasses` の単独・複数パスと最終パスを超える指定を比較した。部分パス読込では、共通の圧縮ストリームを先頭から指定の最終パスまで行単位で復号する。開始パスより前の行は読み捨て、指定領域と間引きに合う画素を最大 4,096 個ずつ Wasm の出力配列に転送する。ホスト側に全画面の中間画像は確保しない。最終パスだけに不正なフィルターがある画像で、先頭パスの成功、最終パスの IIOException、同じリーダーでの再読込を確認した。既存画像では書込対象を示す 8 個の整数を画素配列の末尾に渡し、指定外の画素を維持する。幅 4,105 の画像で転送境界の前後も照合した。非インターレース画像にはパス指定を適用しない。

**JPEG の開始パスは方針確認待ち**　OpenJDK 21・25 の標準 JPEG リーダーで、37×29 画素のプログレッシブ JPEG に対して開始パスを 0・1・3・6・9・12、パス数を 1・2・4・7・10 に設定した。各パス数について開始パスを変えても全画素が一致し、パス数を変えると出力が変わった。例えば開始 3・パス数 1 の結果は開始 0・パス数 1 と一致し、開始 0・パス数 4 とは異なった。javawc は現在 JPEG を最終パスまで復号している。

OpenJDK 25 で生成した 2,048 × 2,048 の RGB 画像（各成分は x、y、x+y の下位 8 ビット、Adam7、1,502,801 バイト）で先頭パスを比較した。両方にファイルの一括読込を適用し、同一の Java 25 向け Wasm、開発ビルドの CLI、AOT キャッシュを使用した。各 1 回の予備実行後、各 3 回の中央値で、`setInput` 後の `read(0, param)` は全画面の復号後に画素を選ぶ方式の 1,143 ms から行単位の復号で 819 ms に短縮した。プロセス全体の最大 RSS の中央値は 149,504 KiB から 137,352 KiB に減った。選択画素のハッシュと選択外の 1 画素は OpenJDK と一致した。この測定には入力処理と出力画像の確保を含む。

**✅ JPEG の CMYK と YCCK のバンド指定**　[4成分画像の比較](../tests/fixtures/ImageJpegCmykProbe.java)では ICC プロファイルを含まない Adobe CMYK、YCCK、APP14 なしの入力を使う。復号した C・M・Y・K を保持し、既定の画像はアルファなしの `TYPE_CUSTOM` として扱う。領域の間引き、部分画像への転送、成分の並べ替え、要素数や添字のエラーを各70件、計210件確認した。通常読込と色モデルの確認を含む231行が OpenJDK 11・17・21・25 と一致した。OpenJDK 8u514 は4成分入力を拒否するため、Java 8 設定でも受け入れる方針に従い、OpenJDK 25 を比較先にした。ICC プロファイルによる色補正と4成分の書き込みはこの確認に含まない。

**JPEG の埋め込み ICC プロファイル**　[`--icc` 比較](../tests/compare-image-jpeg.sh)では同一の 3 成分 JPEG に JDK 標準プロファイルを埋め込む。OpenJDK 8・11・17・21・25 では sRGB の 16・64・128・192 はそのまま、リニア RGB では 71・137・188・225 に変換される。グレーのプロファイルを付けると 8・11 は `IllegalArgumentException`、17 以降は `IIOException` になる。javawc は現状いずれも元の値を返す。

**✅ JPEG のグレーと RGB のバンド指定**　[相互比較](../tests/compare-image-jpeg.sh)の `ImageJpegBandsProbe` で OpenJDK 8・11・17・21・25 と各 672 ケースを照合した。書込元と読込先には標準 13 型の部分画像を使った。グレー画像の既定の読込型は `TYPE_BYTE_GRAY`。既存の同型画像への読込では、バンド指定がなくても間引きと転送先のオフセットを反映して濃度を直接格納する。同型の書込時には切り出した画像でも行幅と開始位置を使って濃度を直接読み取る。RGB・ARGB からの 1 成分抽出、RGB の並べ替え、ARGB から選んだ 3 成分の YCbCr としての出力、読込時の成分順序と転送先の検査、間引き、部分画像への転送、例外の種類を確認した。標準型 1〜10 の JPEG 書込では画像全体の getRGB 用配列を省略した。565・555 は元の画素から直接取り出し、1 成分なら元の幅、3 成分なら出力位置の幅で 8 ビットに変換する。緑が 0・1・15・23・31 のときに全 6 順列と既定順、緑の単独抽出を確認した。緑が 5 ビットの移動先に収まらない画素では従来の元の幅による変換を維持する。乗算済みアルファの部分抽出は INT_ARGB_PRE と 4BYTE_ABGR_PRE で異なる例外・値に対応した。バンド指定で 565・555・2 値画像に転送する場合は下位ビットを格納する。565 の緑が 32 のとき、バンド順 [1,2,0] の出力は OpenJDK 25 で同一入力を繰り返しても復号後の赤が 46 と 116 に変動したため、この組み合わせは比較から除いた。[OpenJDK 8・11・17・21・25 の 2 成分出力](ISSUES_OpenJDK.md#jpeg-のバンド指定)は同じ JDK で読込時に `IIOException` になる。現行のエンコーダーでは書込時点で失敗するため、このケースは比較の対象外とした。

**✅ JPEG のプログレッシブ出力とハフマン表の最適化**　[相互比較](../tests/compare-image-jpeg.sh)で OpenJDK 8・11・17・21・25 と通常出力、プログレッシブ出力、ハフマン表の最適化の有無を組み合わせ、双方のファイルを復号した。フレーム種別、スキャン数、寸法、各色成分の平均絶対誤差が 5 以下であることを確認した。既に依存していた `jpeg-encoder` に RGBA を直接渡し、RGB 配列への全画面コピーを省く。[外部テーブルの比較](../tests/fixtures/JpegExternalTablesProbe.java)では同じ 5 版と `setEncodeTables`・`setDecodeTables` で量子化表を省いた RGB JPEG を交換した。既定では指定の量子化表 0・1 を使い、品質を明示した場合は品質を優先する。JPEG 単体では 8・16 ビットの表を受け取り、255 を超える量子化値を使う逐次出力は SOF1 にする。外部表の読込・書込とも 1〜32767 に対応する。8 ビット画像でエンコーダーの上限 2048 とそれより大きな量子化値との差が出るのは、成分値がすべて 0 のブロックの直流係数だけである。該当時は既存の画素バッファー内でその成分を中立値に置く。OpenJDK 5 版と 63×41 の画像を交換し、2048・2049・32767 で復号画素を全件照合した。通常の逐次出力では独自の DC・AC 表に従って符号化し、ハフマン表も省く。最適化・プログレッシブ出力では生成したハフマン表を画像内に残す。[残課題「画像コーデック」](#todo-images)。

**✅ 24 ビット BMP の読込バンド選択**　非圧縮の 24 ビット BMP では入力と出力のバンドを両方指定したときに選択が有効になる。新規画像では入力バンドの順に色成分を並べ、既存の `TYPE_3BYTE_BGR` では画像全体を埋める場合は元の並びを保ち、部分読込では BGR のバイト順で指定成分を更新する。[比較テスト](../tests/fixtures/ImageBmpBandsProbe.java)（`tests/compare-image-readers.sh --bmp-bands`）で OpenJDK 8・11・17・21・25 と各 55 ケースの画像型、バンド位置、行幅、部分画像、画素値、例外の型を照合した。入力バンド 3 本の全 6 通りを含む。標準の BGR 配置以外は `TYPE_CUSTOM` とし、元のレイアウトは `PixelInterleavedSampleModel` に保持する。通常の非圧縮 BGR はバンド指定時も対象座標を直接読み、全画面の RGBA 中間バッファを作らない。

**✅ 24 ビット BMP の異なる画像型への転送**　非圧縮の 24 ビット BMP では、既存画像の型に合わせて色を変換し、部分読込の転送範囲外は変更しない。[OpenJDK で発生する例外・色ずれ](ISSUES_OpenJDK.md#bmp-destination)は再現しない。[比較テスト](../tests/fixtures/ImageBmpDestinationProbe.java)（`tests/compare-image-readers.sh --bmp-destination`）で、OpenJDK 8・11・17・21・25 の通常の復号後に `setRGB` で転送した結果と、各版の javawc の読込結果が標準 13 型の全体・部分読込で一致した。

**✅ 標準画像のサンプルモデル**　[比較テスト](../tests/fixtures/ImageSampleModelProbe.java)（`tests/compare-image-readers.sh --sample-model`）は `BufferedImage` の標準 13 型を対象に、バンドごとのビット数、マスク、バイト位置、部分画像・座標移動・コピーとのモデル共有を検査する。OpenJDK 8・11・17・21・25 と全型で一致し、バンド番号の境界値も照合した。通常の新規画像ではモデルを遅延生成し、ラスターに参照を 1 つ保持する。独自のサンプルモデルを直接構築する処理や任意の `DataBuffer` へのアクセスはこの比較に含めない。

**✅ BMP のパレットとパック形式の読込バンド指定**　[ラスター比較](../tests/fixtures/ImageBmpRasterProbe.java)で 1・4・8・16・32 ビットの新規画像、同じ型への全体転送・部分転送を OpenJDK 8・11・17・21・25 と各 612 ケース照合した。RLE4・RLE8 とアルファ付き 32 ビットも含む。両方のバンド配列を指定して新規画像を作る場合は、元の色モデルと選択したサンプルモデルの整合性を検査する。1・4 ビットでは選択数のみ、8 ビットでは番号、16・32 ビットではマスクの順序も検査し、例外の型を区別する。既存の同型画像には元の画素を転送する。

**BMP の互換性確認**　上記の比較用クラスに `diagnostic` を渡して OpenJDK 5 版で追加調査した。書込では `TYPE_INT_RGB`、`TYPE_INT_BGR`、`TYPE_3BYTE_BGR` に `[0,1,2]` を指定した場合も `IllegalArgumentException` が発生した。[独自パレット画像](../tests/compare-image-indexed.sh) の `--bmp-band` でも、1・4・8 ビットの画像に `[0]` を指定すると OpenJDK は同じ例外を返し、javawc は色を保って保存できた。既存画像への部分読込では範囲外の番号 3 が隣の画素に影響する場合がある。この 2 点は[方針確認待ち](#todo-images)。

**✅ GIF・WBMP のバンド指定と TIFF の RGB・RGBA 読込**　[形式別の比較](../tests/fixtures/ImageCodecBandsProbe.java)（`tests/compare-image-readers.sh --codec-bands`）で、OpenJDK 8・11・17・21・25 と GIF・WBMP の読込および書込を照合した。GIF の書込では未指定と `[0]` を受け付け、それ以外は `IllegalArgumentException` を返す。GIF の読込と WBMP の読み書きではバンド指定による画素の変化はなかった。TIFF は OpenJDK 11・17・21・25 と 8 ビット RGB・RGBA の一部成分の抽出、並べ替え、範囲外の指定、部分画像への転送を比較した。RGB を既存の RGBA に読み込むときはバンド指定がなくてもアルファを保持する。既存画像は復号済みのデータから直接更新し、転送用の画像配列を省く。

**✅ TIFF の RGB・RGBA 書込順と乗算済みアルファの保持**　[バンド比較](../tests/fixtures/ImageTiffBandsProbe.java)で OpenJDK 11・17・21・25 と各 50 ケースを相互に読み書きした。標準型 1〜7 の部分画像から 8 ビットの全成分を並べ替え、非圧縮ストリップと間引き付き Deflate タイルで、寸法、両端の成分値、全画素の RGB 配列のハッシュ、アルファの乗算状態を照合した。書込時は元画像の配列を直接参照し、乗算済みの場合は ExtraSamples（タグ 338）に 1 を記録する。既定の読込ではこのタグに従って値を保持する。OpenJDK の独自画像型は内部の標準型で表現している。

**✅ TIFF のグレースケール・2 値・標準インデックスカラー**　[単一バンド画像の比較](../tests/fixtures/ImageTiffGrayProbe.java)で OpenJDK 11・17・21・25 と各 196 ケースを照合した。標準の 2 値画像は行ごとに 1 ビットずつ詰め、標準の 256 色画像は 8 ビットのインデックスと 16 ビットの色表（タグ 320）を保存する。読み戻し時に画素の色とインデックスの両方を照合した。符号なし 8・16 ビットの濃度を直接読み書きし、可逆圧縮では元の値を保持する。切り出した画像の既定出力と `setSourceBands([0])`、非圧縮・LZW・Deflate・PackBits のストリップとタイル、間引き、転送先のビット幅への換算を確認した。単一バンドの JPEG 圧縮は 8 ビットグレーに対応し、16 ビットグレー・2 値・標準インデックスカラーの書込は `IIOException`。JPEG 圧縮の TIFF を既存の 16 ビット画像に転送する場合は、OpenJDK と同様に 8 ビットの値をそのまま格納する。

**✅ TIFF の既存画像への転送**　[転送先の比較](../tests/fixtures/ImageTiffDestinationProbe.java)で OpenJDK 11・17・21・25 と各 480 ケースを照合した。RGBA の転送では乗算済みの値も元のまま指定バンドにコピーする。1・2・4・8 ビットのパレット画像ではインデックスを転送先のビット幅に換算し、未指定の成分を保持する。2 ビット以上のパレットから標準の 1 ビット画像への転送は `IllegalArgumentException`。大きな既存画像には選択したタイルの端の余白も転送されるため、間引きと転送先の範囲から必要な復号寸法を算出する。新規画像では標準の 256 色パレットと、等間隔のグレー 4・16・256 階調の色番号を保持する。その他の独自パレットは色に展開する。[TIFF パレットの比較](../tests/fixtures/ImageTiffPaletteProbe.java)では、LZW のストリップとタイルを読み、部分画像を非圧縮で再保存する場合と、間引いて Deflate でタイル出力する場合を OpenJDK 11・17・21・25 と照合した。

**TIFF 書込時のバンド数と再読込**　OpenJDK 11・17・21・25 の既定の TIFF ライターで 9×7 の 8 ビット RGB 画像に `setSourceBands` を指定した。順序を `[2,1,0]` にすると 189 バイトの画素を正しく読み戻せた。`[0]` と `[2,0]` の場合、`SamplesPerPixel`（タグ 277）は 3 のまま、`StripByteCounts`（タグ 279）は 63 と 126 になり、同じ JDK での再読込が `EOFException` で失敗した。RGBA から 3 成分を選んだ場合も同様。成分数が減る場合の出力形式は[方針確認待ち](#todo-images)。

**PNG の読込バンド選択**　`ImageReadParam.setSourceBands` と `setDestinationBands` で成分の順序を指定できる。順次読込と Adam7 のいずれも行単位で復号し、既存の画像では部分画像の開始位置と行間隔に従って選択した成分だけを更新する。未選択の成分や未読パスの画素を保持し、全画面分の中間配列を省く。[バンド指定の比較](../tests/fixtures/ImagePngReadBandsProbe.java)（`tests/compare-image-readers.sh --bands`）で OpenJDK 8・11・17・21・25 と各 2,116 ケースの画像型、画素値のハッシュ、例外の型を照合した。RGB から赤だけを選ぶ場合は OpenJDK 8 が成功し、11・17・21・25 は内部の配列範囲エラーを `IIOException` に包む。現状は対象版の例外の型に合わせた暫定実装で、原因例外は未再現。[互換性の方針を確認中](#todo-images)。

**✅ PNG の書込バンド選択**　`ImageWriteParam.setSourceBands` の順序で元のラスターから成分を取り出し、指定された領域と間引きに従って順次または Adam7 で出力する。画像全体の `getRGB` と RGBA 中間配列を省く。RGB・RGBA などから 1 成分を選ぶとグレー、2 成分を選ぶとグレーとアルファになる。グレーとアルファが各 16 ビットの画像でも精度を保つ。[バンド指定の比較](../tests/fixtures/ImagePngBandsProbe.java)（`tests/compare-image-io.sh --bands`）は標準 13 型とグレー・アルファ 2 型を使い、部分画像の出力深度、色種別、インターレース、復号した全成分、無効な指定での例外を OpenJDK 8・11・17・21・25 と各 195 ケース照合した。

**書き込み設定の反映**　[領域指定の比較](../tests/fixtures/ImageWriterRegionProbe.java) では、画像外まで広がる指定領域と元画像の交差を求め、開始位置をずらして間引く。PNG・BMP および Java 11 以降の TIFF の復号結果を元画像の該当画素と比較し、JPEG は品質 0.1 と 0.95 で出力サイズの大小を確認する。BMP は `setTopDown(true)` の場合に転送する行を逆順にして高さを負にする。ヘッダーの高さの符号と間引き後の画素を比較した。PNG・BMP・GIF・TIFF のパレット画像はラスターの色番号を直接取得する。色変換のためにゲストの `getRGB` を使う場合は元画像全体を取得し、ホストの RGBA バッファーには選択された画素のみを転送する。[残課題「画像コーデック」](#todo-images)。

**✅ TIFF タグとフィールドを Java 11・17・21・25 で比較済み** [比較テスト](../tests/compare-tiff.sh)で標準の 7 タグセット、全 176 タグ、値の名前、独自タグの登録、`TIFFField` 全 13 型の数値変換と文字列表現を照合した。OpenJDK 25 の [タグ定義](../src/runtime_data/tiff-tags.tsv) から、アプリが参照するタグセットを WasmGC に展開する。Java 8 ではこのパッケージを公開しない。

**✅ TIFFField と DOM の相互変換**　[`--node` の比較](../tests/fixtures/TiffNodeProbe.java)で `getAsNativeNode` と `createFromMetadataNode` を OpenJDK 11・17・21・25 と照合した。13 型の値、未知タグ、符号なし整数、分数、未定義バイト列、列挙値の説明、複数値と子ディレクトリの出力を検証した。変換した DOM は取得時に構築する。

**✅ TIFF 標準ツリーのタグの照合**　OpenJDK 21・25 の `TIFFImageMetadata` で標準ツリーの出力と取込が参照する 29 タグを照合した。内訳はテキスト 10、画像の色・サンプル構成・圧縮 9、向き・寸法・位置 6、日時・サブファイル種別 2、ビット深度の推定に使う Exif と JPEG のポインター 2。[TiffNodeProbe](../tests/fixtures/TiffNodeProbe.java) を OpenJDK 11・17・21・25 と比較し、複数文字列の先頭値、圧縮コード 11 通りと格納順・アルファの組合せ、Exif ポインターがある場合の既定値と明示したビット深度の優先を確認した。標準ツリーで表せない TIFF 固有情報の保持や、画像ファイルとの入出力はこの比較に含まない。

**✅ TIFF の透明マスクの復元**　標準の `IIOMetadataNode` ツリーで `GRAY` と単独の `TransparencyMask` を指定した場合に、タグ 254 の LONG 値 4 とともにタグ 262 の値 4 を復元する。`BlackIsZero=FALSE` を優先し、RGB と通常のグレーは区別する。[TiffNodeProbe](../tests/fixtures/TiffNodeProbe.java) で Java 11・17・21・25 の各設定について、Chroma と Document の順序を入れ替えた 8 通りと、以前のマスク指定が残るディレクトリーへのグレーの統合を確認した。OpenJDK のタグ 254 の復元時に例外になるケースは元の型付きフィールドを期待値にした。

**TIFFDirectory と IIOMetadata の相互変換**　[`--node` の比較](../tests/compare-tiff.sh)で OpenJDK 11・17・21・25 と、変換時のフィールド参照、元のディレクトリからの削除、リセット、TIFF 固有のツリーからの再構築、独自 `IIOMetadata` の入力を照合した。ネイティブツリーはディレクトリごとに 7 種の標準タグセットを解決し、入れ子の Exif ディレクトリを復元する。親タグの指定は名前を優先し、名前がない場合は番号を使う。末尾の不正ノードで失敗した場合に既存のフィールド・タグセットが変化しないことも確認した。誤ったルートや子要素では `getOffendingNode()` から元の DOM ノードを取得できる。未登録クラス、タグセット以外の型、取得メソッドを持たない基底クラスを区別する。標準ツリーでは色・圧縮・画素配置・向き・テキスト・透明度・寸法に加え、パレットと作成日時を変換する。TIFF の 16 ビットの色成分を標準の 8 ビットに変換するため、往復時に下位の精度は失われる。欠番・重複のあるパレット、日時のゼロ埋め、JPEG のビット深度の既定値、複数の追加サンプル中のアルファ値、テキストの別名と明示タグの優先順位を照合した。標準ツリーの比較に 71 ケースを追加した。圧縮番号 6 は `Old JPEG` として双方向に変換し、向き 0 は値が null の属性を出力する。位置の出力は単位がインチまたはセンチメートルの場合に限り、単位省略時はインチを使う。未知の色空間名が明示されている場合、`BlackIsZero=FALSE` だけでは白を 0 とするグレーに変換しない。標準ツリーの `HorizontalPosition` と `VerticalPosition` では、OpenJDK 11・17・21・25 に合わせてインチ単位の位置に 254 を掛ける。0.5 インチは実寸が 12.7 mm であっても 127 mm と出力する。この互換処理は画素寸法には適用しない。`NewSubfileType` のフラグは標準ツリーに出力する。逆変換では [OpenJDK の SHORT 型による例外](ISSUES_OpenJDK.md#newsubfiletype-を標準ツリー経由で復元できない)を避け、タグ 254 のみ LONG 型の配列で復元する。Java 11・17・21・25 設定で値 1・2・4 のそれぞれについて型、要素数、値が元のフィールドと一致した。アプリ独自のタグセットを指定すると、OpenJDK 4 版はすべて標準クラスのローダーから参照できず、`ClassNotFoundException` を原因とする `RuntimeException` を返した。アプリのタグセットまで復元対象を広げるかは確認中。コーデックへの接続は未完了。[残課題「画像コーデック」](#todo-images)。

**✅ TIFF 読込設定とディレクトリを Java 11・17・21・25 で比較済み** [`--directory` の比較](../tests/fixtures/TiffDirectoryProbe.java)で `TIFFImageReadParam` の既定のタグセット、追加・削除、未知タグの読込設定を確認した。`TIFFDirectory` ではフィールドの置換・番号順の取得・削除と、子ディレクトリを持つフィールドの複製を照合した。[残課題「画像コーデック」](#todo-images)。

**✅ ImageIO のキャッシュ設定を Java 8・11・17・21・25 で比較済み** [`--cache` の比較](../tests/fixtures/ImageIoCacheProbe.java)で、`getUseCache`・`setUseCache`・`getCacheDirectory`・`setCacheDirectory`、無効なディレクトリの拒否、設定後に削除された場合の例外を確認した。ストリームの読み書き中に一時ファイルが存在し、処理後に削除されることも確認した。ゲストに公開されたディレクトリが明示された場合にファイルを使用する。未指定時とキャッシュ無効時はメモリ内で処理し、ゲスト外の一時ディレクトリは使用しない。

**✅ BMP・WBMP の相互読み込みを Java 8・11・17・21・25 で比較済み** [`--bitmap` の比較](../tests/fixtures/ImageIoBitmapProbe.java)で 24 ビット BMP の行末パディング、幅 131 の WBMP の複数バイト寸法とビット順、提供するファイル形式名・拡張子・MIME 型を確認した。既存ファイルへの書き込みでは未知の形式で元の内容を維持し、短い画像で上書きすると末尾に古いデータが残らないことも比較した。

**✅ BMP の画像型とパレット**　[ラスター比較](../tests/fixtures/ImageBmpRasterProbe.java)（`tests/compare-image-readers.sh --bmp-raster`）では 40 バイトの Windows ヘッダーで、1 ビット白黒、4 ビットのグレー16階調、8 ビットグレーと標準256色、16 ビット RGB555・565、24 ビット BGR、32 ビット RGB・BGR を扱う。上下の行順と行末の余白を考慮し、指定範囲の画素を入力バイト列から直接読む。1・4 ビットの既存画像に部分転送する場合は OpenJDK と同じく既存値とビット OR を取る。書込は部分画像の基点と行幅を使って最大 4096 サンプルずつ取得し、BMP の行へ直接格納する。RGB565 はビットマスク付き、32 ビットの不透明な RGB・BGR は 24 ビットで出力する。OpenJDK 8・11・17・21・25 とファイルを交換し、画素、パレット、ビットマスク、行順を照合した。12・108・124 バイトのヘッダーの読込も5版で照合し、52・56 バイトのヘッダーは OpenJDK 8u514 が拒否するため、Java 8 設定でも 11 以降と同じく受理する。

**BMP V5 の色空間指定**　[比較テスト](../tests/fixtures/ImageBmpRasterProbe.java)で OpenJDK 8・11・17・21・25 と 21 種の入力について全体・部分・既存画像への読込を比較した。Windows の `LINK` と `MBED` は OpenJDK と同じく sRGB として扱い、外部パスを開かない。数値指定 3 でも既定の sRGB を使う。数値指定 3・4 の参照範囲はパレットを消費した位置から検査し、入力を超えた場合は `EOFException` を返す。数値指定 4 の直接色画像で `getRGB` に ICC 変換を反映する処理は未対応。

**✅ 圧縮 BMP の読み込み**　RLE4・RLE8 はファイル順にコマンドを読み、出力対象の行に限って1行分の色番号を展開する。反復列、非圧縮列、ワード境界の余白、水平・垂直移動、行末と画像終端を扱う。OpenJDK 8u514 が一部の入力で例外を送出するため、Java 8 設定では正常に読めるケースを 8u514 と比較し、全12ケースを OpenJDK 25 と照合した。Java 11・17・21・25 設定ではそれぞれ同じ版の OpenJDK と照合した。[再現条件](ISSUES_OpenJDK.md)を参照。BI_PNG・BI_JPEG は埋め込み領域、形式と寸法を確認して既存のデコーダーで読み込む。埋め込みグレー JPEG を既存の `TYPE_BYTE_GRAY` に転送する場合は濃度の二重変換を防ぐため、復号したサンプルを直接格納する。PNG 4種・JPEG 2種の全体読込、部分読込、既存画像への転送を5版で照合した。[RLE の単体テスト](../src/runtime_cli/archive/image_io/bmp/rle.rs)では途中で切れたデータ、行幅を超える反復列、移動で飛ばした行、奇数長の非圧縮列も確認した。

**✅ 独自の画像ストリームと入力の所有権**　[ImageCustomStreamProbe](../tests/fixtures/ImageCustomStreamProbe.java) の `ImageOutputStreamImpl` 派生クラスを使って OpenJDK 8・11・17・21・25 と比較した。1 回に最大 7 バイトを返す入力から PNG を読み、出力はフラッシュ後も呼び出し元が使用できる。組み込み形式の判定では `getImageReaders` と同じ処理で最大 12 バイトを調べる。未対応形式では入力を開いたままバイト位置、ビット位置、以前のマークを維持する。対応形式では正常終了、PNG の破損、読込途中の IOException のいずれでも入力を閉じる。 形式判定中の IOException は未対応として扱い、非検査例外は呼び出し元に返す。PNG の書込失敗時も出力をフラッシュし、ストリームを開いたままにする。書込だけ失敗した場合は IIOException、フラッシュも失敗した場合はフラッシュの例外を確認した。

**✅ 独自ストリームの部分書込**　[比較テスト](../tests/fixtures/ImagePartialWriteProbe.java) を `tools/low-load bash tests/compare-image-apis.sh --partial-write` で実行した。OpenJDK 8・11・17・21・25 で `ImageIO.write` と `ImageWriter.write` の例外、原因、位置、フラッシュを計 1,156 件確認した。PNG・BMP・JPEG・WBMP と透過あり・なしの GIF を各版で、TIFF を 11 以降で比較した。GIF はヘッダー、透過制御拡張、画像記述子の失敗をそれぞれ別のメッセージで包み、画像データの例外はそのまま返す。TIFF は一括転送を維持する。OpenJDK はタグ値の書込時にシークするため、失敗時の位置と途中のバイト列は一致しない。32×32 の RGB で位置 54 以降を拒否すると、OpenJDK 11・17・21・25 は先頭 46 バイトを書いた後に位置 160 へ移動して失敗する。javawc は先頭 54 バイトを書き、位置 54 で同じ `IOException` を返す。テストでは失敗位置と書込済み範囲の末尾を別々に検証し、javawc の配列転送が 1 回であることも確認する。

**✅ 画像ファイルへの配列書込**　`FileImageOutputStream.write(byte[], off, len)` は書きかけのビットを確定してから指定範囲を `RandomAccessFile` に一括で渡す。直接ファイルに書くため、`flushBefore` はフラッシュ済み位置を更新するだけでよい。[ImageFileProbe](../tests/fixtures/ImageFileProbe.java) で上書き、長さゼロ、範囲外、null、ビット境界、`flush` 後の位置を OpenJDK 8・11・17・21・25 と照合した。

Java 25 用の生成コードを変更前後で切り替え、同一の開発ビルドの CLI でローカルファイルへの 16 KiB の配列書込を測定した。各 1 回の予備実行後、各 3 回の中央値は 3,136 ms から 0.50 ms に短縮した。書き込んだ全ファイルの SHA-256、末尾の読み戻し、書込後の位置は一致した。測定区間は `write` の呼び出しだけで、起動・ファイルの開閉・永続化の時間を含まない。

**✅ 画像ファイルからの配列読込**　`FileImageInputStream` と `FileImageOutputStream` の `read(byte[], off, len)` は `RandomAccessFile` に指定範囲を一括で渡す。ビット位置を読込前にリセットし、ストリーム位置は実際に読み込んだバイト数だけ進める。[ImageFileProbe](../tests/fixtures/ImageFileProbe.java) で末尾の短い読込、長さゼロ、EOF、範囲外の例外後の位置を OpenJDK 8・11・17・21・25 と照合した。 同じ開発ビルドの CLI で Java 25 向け Wasm の生成コードを切り替え、2,048 × 2,048 の単色 RGB 画像（Adam7、約 21 KiB）をファイルから読み込んだ。どちらも部分復号を使用し、先頭パスの `read(0, param)` は各 3 回の中央値で 3,960 ms から 783 ms に短縮した。既存 Wasm への適用には再コンパイルが必要。

**✅ ImageIO のストリーム、ファイル、JAR リソースを Java 8・11・17・21・25 で比較済み** [入出力の比較](../tests/compare-image-io.sh)で PNG のアルファ値と部分画像、9,301 画素の一括転送、JPEG の色誤差、GIF の先頭画像、未知の書式と破損入力、呼び出し元のストリームを閉じない動作を確認した。OpenJDK と javawc で互いの出力 PNG を読み、全画素を比較した。`--resource` では [JAR 内の GIF](../tests/fixtures/ImageIoResourceProbe.java) を URL 経由で読み、存在しないファイルの診断も比較した。アルファ付き JPEG の書き込みは参照した Java 8 で `IIOException`、11 以降で `false` となる。[残課題「画像コーデック」](#todo-images)。

**引き続き対象** オフスクリーン描画、色・図形、フォント、画像処理、ImageIO、サーバーでの帳票出力、JavaBeans を対象とする。[集計対象の定義](../tests/JavaSeDeclarations.java) では `Toolkit` の画像・フォント関連を残し、ドラッグ操作や入力メソッドなどを除外する。`GraphicsDevice` と `GraphicsConfiguration` の全画面表示、画面モード変更、ウィンドウ透過、画面用バッファの機能も除外する。

過去の依存調査では OpenJDK 25.0.2 のヘッドレス環境で、PNG の読み書きでは Swing 型のロードは 0 件、JavaBeans のプロパティ検索では注釈 `javax.swing.SwingContainer` の 1 件、EDT 上のボタン描画では 80 件だった。モジュール名 `java.desktop` だけでは各アプリの依存範囲を区別できない。

### 外部 Wasm の解決時期と採用判定

1. **ビルド時に選び、配備時にリンクする方式を先行する。** JAR/WAR の到達型、反射対象、サービス宣言、設定で選ぶ実装、関連リソースを配備目録に収める。Servlet だけの WAR と PNG を返す WAR を別々に生成する。フル構成では対象リリースで提供すると決めた標準型・リソースを名前からも解決できるようにする。縮小構成は利用可能な機能を目録に明示する。JPMS のモジュール解決・可読性・パッケージの所有者と、物理的な Wasm ファイル分割を独立に管理する。[JVMS のロードとリンク](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html)
2. **既存の共有ヒープリンクを足場にする。** 現行のソース入力の `--shared-component` と明示バインディングで、別々にコンパイルした2個の Wasm 成果物の間で Java の `Object` を往復させ、`==` と null の保持を確認した。このリンクは配備構成の起動時に provider をインスタンス化する。バイナリ WAR の自動依存抽出、別モジュールへのリスナー再入は次の実装・試験項目。型レイアウトや例外タグなどを共有する ABI と AOT 対象を照合し、外向きの独立 Component には値・ストリーム・リソースハンドルによるまとまった操作を公開する。[共有リンカー](../src/wasm/shared.rs) · 既存の呼び出し規約
3. **初回利用時のロードは、初期化を遅らせる価値がある機能から追加する。** 配備済みの AOT 成果物と provider の索引を用意し、利用要求を受けたホストが実体化する。既存 core に必須 import があれば起動時に解決する必要があるため、遅延対象には安定した呼び出し入口を先にリンクする。クラスの発見・解決と `<clinit>` の時期を区別し、並行初回利用、初期化失敗、`Class.forName`、`ServiceLoader` の列挙順と遅延生成を確認する。コードの AOT キャッシュは共有し、クラス初期化状態、リスナー、データバッファは配備単位で所有する。[ServiceLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html) · [Wasmtime の AOT](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html)
4. **標準化の判定はアプリ全体で行う。** 同じ入力・同じ意味の実装で、同一 core、別 core の一括呼び出し、独立 Component またはホストの3構成を比較する。未使用時の配布サイズ・ロード済みコード・起動 RSS、最初の1要求、定常時の p50/p95、コピー量、GC 割り当て、ホストを含むピーク RSS を記録する。最初の比較は本文を中継する WAR と JSON を読み書きする WAR で行い、画像は PNG の読み書きで依存と初回利用の費用を独立に測る。

## 37. Jackson の JSON 処理に sonic-rs を選べるようにする

**sonic-rs と Jackson 用の薄い Java アダプターをランタイムに同梱し、利用する WAR にリンクする。** アプリが使う版の `ObjectMapper`、アノテーション、登録モジュール、シリアライザーは同じ Java ヒープに置く。sonic-rs の担当は、UTF-8 の構文解析、文字列のエスケープ、バイト列への出力から始める。第36節の本文バッファを読み書きできれば、全文を Java の `String` にしたり、Rust に作ったオブジェクトツリーを Java の `JsonNode` に丸ごと複製したりする費用を省ける。[sonic-rs 0.5.12](https://docs.rs/crate/sonic-rs/0.5.12) · [Jackson Core](https://github.com/FasterXML/jackson-core) · [Jackson Databind](https://github.com/FasterXML/jackson-databind)

### ラッパーの入口と適用範囲

- **明示的に選ぶ入口。** ランタイム固有のパッケージに `SonicJsonFactory`（仮称）を置く。Jackson 2 用は `com.fasterxml.jackson.core.JsonFactory`、3 用は `tools.jackson.core.json.JsonFactory` に合わせて別成果物にする。既存の mapper に組み込む例は `new ObjectMapper(new SonicJsonFactory())`。OpenJDK 上で 2.19.2 と 3.2.3 のそれぞれに自作の factory サブクラスを渡し、通常の databind が動くことを確認した。これは入口の確認で、sonic-rs を呼ぶ parser と generator の実装はこれからである。WAR とランタイムで Jackson の同名クラスを二重に定義せず、対応する core・databind の版を組にしてリンクする。[Jackson 3 の移行情報](https://github.com/FasterXML/jackson/wiki/Jackson-Release-3.0)
- **最初は全体が手元にある UTF-8。** `readValue(byte[], 型)` と `writeValueAsBytes` に使われる JSON parser／generator を対象にする。Rust と Java の間は、元バイト列の範囲、トークン種別、位置を複数件まとめて渡す。Java 側の `nextToken()` はその範囲から順に返す。数値の原文と出現順を保持し、Java の文字列・数値は getter の要求時に作る。出力も複数トークンをまとめ、`flush`、`close`、書き込み例外が観測される位置を保つ。Rust 側の入力を借用する期間は parser またはチャンクが所有権を持ち、閉じた後も残る Java オブジェクトには独立した値を渡す。
- **既存コードへの自動適用。** ビルド時に標準の factory、JSON 形式、対応する版・設定を特定できる呼び出しから、内部の処理だけを置き換える。これなら既存 WAR の `new ObjectMapper()` や `getFactory().getClass()` も元の型を保てる。独自 factory、入力デコレーター、非同期 parser、未対応の構文・制限・出力設定は、読み取りや出力を始める前に元の Jackson を選ぶ。チャンクを先読みした場合も構文例外は Jackson が観測するトークン位置で返し、setter の実行後や出力済みのストリームを先頭から再試行しない。設定と対象型が固定され、Java のコンストラクターや setter の挙動まで保てる DTO で、次に型別の AOT コードを比較する。

### 同じ入力を Jackson と sonic-rs に渡した結果

OpenJDK 25 上の Jackson 2.19.2／3.2.3 と、Wasmtime 51 で AOT 実行した sonic-rs 0.5.12 を比較した。各ライブラリの既定設定を使い、数値については sonic-rs の原文保持設定も試した。

| 入力・操作 | 観測した結果 | アダプターに必要な動作 |
| --- | --- | --- |
| `{"id":1,"id":2}` | sonic-rs の `get` は最初の `1`。Jackson の `readTree` は両版とも `2`、Java の `setId` は `1`、`2` の順で2回呼ばれた。 | 同名キーの出現をすべて渡し、重複検出の設定と databind の処理に従う。 |
| `{"id":7,"tail":]}` | sonic-rs の `get` は `7` を返した。sonic-rs の全文解析と両版の Jackson の `readTree` はエラー。 | フィールドを取得できた位置以降も、呼び出し元が消費する範囲の構文検査を行う。 |
| `{"id":3} {"id":4}` を `readTree(byte[])` に渡す | Jackson 2 は先頭のオブジェクトを返し、3 は既定で後続トークンを拒否した。sonic-rs の `from_slice::<Value>` は後続データを拒否した。 | 版・設定・読み取り API ごとに終端の検査範囲を決める。 |
| `1.2300e+02` と40桁の整数 | Jackson の parser は前者の原文と十進値 `123.00` を返し、両版のツリーは整数を全桁保持した。sonic-rs の既定の `Value` を再出力すると `123.0` および丸めた指数表記になった。`use_rawnumber()` を使うと両方の原文を保持できた。 | 数値トークンの元バイトを残し、`BigInteger`・`BigDecimal` の値、scale、桁数制限、オーバーフローを Jackson の設定に合わせる。 |
| JSON の文字列 `"\uD800"` | Jackson の `readValue(bytes, String.class)` は両版で単独の UTF-16 コード単位 `D800` を返した。sonic-rs の `String` への変換はエラー。 | このエスケープを扱う文字列は Java と互換な UTF-16 のデコード経路を通す。置換文字への変換は観測できる差になる。 |

### Wasm AOT で確認できた性能と採用条件

sonic-rs 0.5.12／sonic-simd 0.1.4 を Rust 1.99.1 の `wasm32-wasip1` に対してビルドし、`+simd128` と `-simd128` の両成果物を Wasmtime 51 で事前コンパイルして動作を確認した。sonic-simd には Wasm SIMD 用の実装がある。x86-64 Linux で、ASCII の繰り返しからなる `text` と整数の `id` を持つ合成 JSON を `Value` に読み、ID を文字列にして長さを集計した。74バイトでは SIMD 無効 **386–405 ns/件**、有効 **211–221 ns/件**、65,026バイトでは無効 **115–117 µs/件**、有効 **5.63–5.69 µs/件**。入力生成と起動を除き、実行順を交替した2組の各7回の中央値。長い未エスケープ文字列の走査に有利な入力であり、Java オブジェクト生成、境界コピー、Servlet I/O の費用は別途測る。[sonic-simd の実装選択](https://raw.githubusercontent.com/cloudwego/sonic-rs/main/sonic-simd/src/lib.rs)

1. **元の Jackson が動く WAR を比較の起点にする。** Jackson 2.19.2 の core、databind、annotations を同梱し、`new ObjectMapper().readTree(bytes)` で整数を読む最小 WAR を現行のバイナリコンパイラに渡した。`ObjectMapper.<clinit>` が使う `java.text.DateFormat` に標準ランタイム実装を要求してコンパイルが停止した。この依存から順に解決し、同じ WAR で元の Jackson 経路とアダプター経路の両方を動かす。
2. **互換性を先に固定する。** 上表に加え、範囲付き `byte[]`、UTF-8 BOM、エスケープと分割入力、深さ・文字列長・数値長の制限、例外の型・行列・byte offset、独自 serializer／deserializer と注釈、出力の空白・エスケープ・途中 flush を比較する。Servlet のストリーム入力は第2段階とし、短い読み取り、入力失敗、早期 close、読み残しを含めて検証する。設定と入力型の対応を広げるたびに、通常経路も同じ試験に通す。
3. **採用は既存 WAR の要求単位で判断する。** 元の Jackson、ゲスト内の sonic-rs、本文をホストが既に所有する場合のホスト版を比較する。短い REST 応答、大きな配列、和文・エスケープ・長い数値、独自モジュールを含む WAR で p50/p95、GC 割り当て、境界呼び出し数、コピー量、Rust の作業領域を含むピーク RSS、AOT 増分サイズを記録する。未使用 WAR の成果物から外れることも確認する。今回の計測で確認したのは sonic-rs 内の SIMD の効果であり、Jackson を使う WAR の高速化率はこの比較で決める。

## 38. アプリのコンパイルで生成される定型コードをランタイムで共有する

対象は、アプリのクラス定義や構文から各 Wasm に生成される命令列とする。標準 SDK をランタイムから呼ぶ構成を基準に、そこからさらに削減できたアプリ側のコード量を測る。

実際の JAR に現れる命令列の頻度と、アプリとランタイムを別々に AOT コンパイルして比較した結果は第43節に記す。

| Java でよく現れる形 | ランタイムに1本置ける処理 | 呼び出し元に残すもの |
| --- | --- | --- |
| record の `equals/hashCode/toString` | 成分の型列が同じ record 間で比較・ハッシュ・整形の手順を共有する。 | クラス同一性、成分名、型付きフィールド読み出し、独自実装。成分ごとにモジュールを往復する費用も測る。[record の命令生成](../src/wasm/bytecode/record.rs) |
| ラムダ、メソッド参照、ジェネリクスのブリッジ | 同一の引数変換・boxing・戻り値変換の並びを1関数にまとめる。 | 実際のターゲット、捕捉フィールド、アクセス権、キャスト例外の発生位置。転送だけの短いブリッジは直接呼び出しと比較する。[ラムダのリンク](../src/wasm/bytecode/lambda.rs) |
| `try-with-resources` の例外時の後始末 | リソースと元の例外を受け取り、`close()` が投げた例外を `addSuppressed` する関数をランタイムに置く。 | 対象のリソース、逆順に閉じる順序、元の再送出位置。仮想呼び出し、例外タグ、スタックトレースの ABI が揃った段階で、外部ランタイムへの移動によるサイズ差を測る。[JLS の変換規則](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.20.3) |

## 39. アプリ全体を1個の Wasm にする際の NULL 解析とメソッド間最適化

最終リンク時には、別々にコンパイルした Java クラスについても「この呼び出し箇所にどの値が届き、呼び先が何を読み書きするか」を突き合わせられる。アプリのエントリー、Servlet のコールバック、export、反射で呼べるメンバーを起点に解析する。SDK・外部 Wasm の import には、その版の ABI が保証する性質だけを使う。追加のクラスローダー、プロキシ、native binding 等で実装が変わり得る呼び出しには汎用入口を残す。同じメソッドでも、アプリ内で `new` した値だけが届く経路は個別に最適化できる。

### NULL 検査、getter／setter、書いた値の再利用を順に試す

`c.setValue(rhs(x)); return c.getValue() + c.getValue();` を例に、データクラスを別の JAR としてコンパイルし、それを参照してコンパイルしたアプリと合わせて1個の core Wasm にした。通常の `Cell` は単純な `int` フィールドの読み書きだけを行う。サブクラスは setter で7を加え、getter を呼ぶたびにフィールドを1増やす。呼び出し元は処理後のフィールドも読むため、最後の書き込みは観測される。

| `new Cell()` が届く経路にだけ適用した比較版 | 対象の処理 | `wasm-opt -O2` 後 | x86-64 の AOT ファイル |
| --- | --- | ---: | ---: |
| 現行の出力 | setter を1回、getter を2回呼ぶ | 10,809 B | 86,456 B |
| アクセサーを展開 | フィールドに1回書き、2回読む。最適化前の専用メソッドには明示的な null 検査が3か所 | 10,798 B | 82,336 B |
| 書き込んだ値を再利用 | `v = rhs(x); c.value = v; return v + v;`。再読み出しは0回、明示的な null 検査は1か所 | 10,798 B | 82,336 B |
| レシーバーの非 null を伝播 | 上の専用メソッドの明示的な null 検査を除去。値と引数の評価は維持 | 10,798 B | 82,336 B |

既知の `Cell`、同じ型を汎用入口へ渡す場合、override、null の4経路に、ゼロ・負数・整数の上下限を含む7入力を渡した。フィールドの最終値、例外の種類、副作用の回数を返り値に反映し、4版 × 28入力すべてで OpenJDK 25.0.2 と一致した。`rhs(x)` はカウンターを増やしてから割り算をする。null レシーバーでも、引数の計算が失敗すれば `ArithmeticException` が先に届き、成功すれば `NullPointerException` が届いた。[JLS のメソッド呼び出し評価順](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.4)

比較版は手書きで、最後の1検査は生成 Wasm から取り除いた。Binaryen 130 の `-O2` 後、最後の2版はバイト単位でも同一だった。この例で最終成果物に差が出たのは、既知のレシーバーに対してアクセサーを展開した段階だった。Wasmtime 51 の Cranelift `Speed` による AOT サイズは配置・メタデータ込みで、実行時間は未測定である。

実装では次の3点を先に扱う。

1. **参照の値ごとに `null`、非 null、不明を区別する。** `new` の正常終了、`x != null` の成立側、同じ `x` の参照外しが成功した後が証拠になる。合流時には全到達経路で成り立つ事実だけを使い、呼び先が正常に戻ったときの戻り値・引数の性質を呼び元へ伝える。catch に入る辺には正常終了の事実を持ち込まない。`p.field` の再読み出しに同じ事実を使うには、別名やコールバックからの書き換えも調べる。コンストラクターからの `this` の公開や初期化途中に見える既定値も考慮する。残る null 経路は Java の例外を生成する。[現行のメソッド入口とフィールド操作の生成](../src/wasm/bytecode/lower.rs)
2. **アクセス先と実装本体でアクセサーを判定する。** 解決済みのメソッド本体、フィールド、修飾子を確認し、単純な読み書きだけを展開する。検証・通知・遅延初期化・override があればその効果を実行し、`synchronized`・`volatile` の同期効果を保つ。反射から使うメソッドの入口と可視性、例外時に観測される Java フレームを維持する。メソッド名や `@NonNull` 注釈だけでは省略を決めない。[JLS のメモリモデル](https://docs.oracle.com/javase/specs/jls/se25/html/jls-17.html#jls-17.4.5)
3. **同じ値を再利用できる範囲をメソッド越しに求める。** `a.set(v); f(b); return a.get();` なら、`a` と `b` が同じ可能性、`f` がそのフィールドを変更する経路、他スレッドへの公開を調べる。未公開のローカルオブジェクトなどで値が一定と証明できるときだけ `v` を返す。逆に、連続する2回の setter の間の状態を catch・コールバック・他スレッドからも観測できなければ、最初の書き込みだけを消せる。各引数の副作用は元の位置に残す。

**不採用（this を返す setter の追加展開）** 代入後にレシーバーを返すだけのメソッドも展開する試作は、Java 25 で `object.put(i).x` を20万回繰り返したとき1回1,240→1,238 ns。CPU を固定し、4プロセス各8組の先頭2組を除いた中央値。固定前は1,222→1,264 ns で改善が再現せず、Wasm は7 B増えた。別オブジェクトを返す実装、同期付き、null での引数評価を含む比較テストは残した。

### 呼び先が複数ある場合も、返す値が同じなら呼び出しを省ける

符号付き・符号なしの2種類の8ビット形式が、それぞれ独自の `read(x)` と `width()` を実装する例を作った。どちらの `width()` も副作用・例外なく8を返す。この2型のどちらかを生成する経路では、型を判定せずに8を使い、読み取りだけを元の `read(x)` に任せられる。アプリの別経路からも使う16ビット形式、呼ぶたびにカウンターを増やす形式、null に対しては元の呼び出しを通した。

5経路 × 5入力で、元の版と手書きの専用版はいずれも OpenJDK と一致した。モジュール全体は `-O2` 後で **5,543 → 5,530 B**、同じ条件の AOT ファイルは **33,184 → 29,088 B**。実装では、各呼び先の「戻り値」「副作用」「例外」を別々に要約する。戻り値だけが一致し、カウンター更新などが残るメソッドは実行する。

**✅ 実装・比較済み** [最終リンク時の解析](../src/wasm/bytecode/link/simple_methods.rs) は、検証とフィールド解決を終えたインスタンスメソッドの命令列全体から、単純な読み書き、定数、引数の返却、空の処理を識別する。仮想呼び出しの入口で null を検査し、選択した実装の処理を直接出力する。候補が閉じており全実装の処理が同じ場合は分岐を統合する。インターフェースの適合性検査は残し、同期処理、リンク時の検査、追加の副作用がある本体は通常どおり呼び出す。呼び出し元での引数評価も維持する。

[比較スクリプト](../tests/compare-dispatch.sh) は別コンパイルしたライブラリとアプリを通常 JAR、WAR、Spring Boot 形式に格納し、同じ `--entry` を実行する。OpenJDK 8・11・17・21・25 の各 7 入力、計 105 件が一致した。Java 25 の通常 JAR で生成した Wasm は 25,189 → 25,132 B、`ref.test` は 64 → 55 命令、`call` は 620 → 607 命令になった。Binaryen 130 の `wasm-opt --all-features --disable-custom-descriptors -O2` 後は 22,425 → 22,085 B で、両方とも Wasmtime で全 7 入力を再確認した。

**✅ 戻り値のあるセッターの展開を実装・比較済み** [最終リンク時の解析](../src/wasm/bytecode/link/simple_methods.rs) で、引数をフィールドに書き込んでからレシーバーまたは変更のない引数を返す処理を認識する。書き込み元と戻り値の両方の引数位置を照合し、同じフィールドに代入しても戻り値の異なる実装は区別する。[比較テスト](../tests/compare-dispatch.sh) で null 受信時の引数評価、参照の同一性、long 引数、byte への変換、同期処理を含む 7 入力を OpenJDK 8・11・17・21・25 と照合した。通常 JAR、WAR、Spring Boot 形式の `--entry` で 105 件、数値演算の 35 件が一致した。

Java 25 の同一の通常 JAR で、生成 Wasm は 48,518 → 48,516 B、`call` は 1,179 → 1,171、`ref.test` は 102 → 98 命令。Binaryen 130 の `wasm-opt --all-features --disable-custom-descriptors -O2` 後は 40,606 → 40,392 B で、変更前後の両方で 7 入力が一致した。[計測スクリプト](../tests/measure-dispatch.sh) に戻り値の異なる実装の反復呼び出しを加え、通常起動時の合計値と副作用の回数を確認した。実行速度の改善率は未計測。

**✅ 短い数値式の展開と仮想呼び出しの統合を実装・比較済み** [最終リンク時の解析](../src/wasm/bytecode/link/simple_methods.rs) は、レシーバーの検査と return を除いて最大 8 命令の式を対象とする。引数位置、レシーバーのフィールド、定数のビット列、型変換、演算順が一致する場合に親クラスの分岐を再利用する。呼び出しの Wasm 型、対象クラスと各処理、例外・動的ロード時の処理も一致すれば、別のメソッド名でもディスパッチャーを共有する。整数の除算・剰余、追加の書き込み、同期処理は通常の呼び出しを残す。

[比較アプリ](../tests/fixtures/dispatch/DispatchProbe.java) に同じ計算と異なる計算を行うオーバーライド、符号拡張、マスク、長整数のシフト、副作用を加えた。通常 JAR・WAR・Spring Boot 形式の `--entry` で OpenJDK 8・11・17・21・25 の各 7 入力、計 105 件が一致した。この入力で Java 25 の通常 JAR を比較すると、生成 Wasm は 36,857 → 36,725 B、`call` は 817 → 800、`ref.test` は 100 → 93。Binaryen 130 の `wasm-opt --all-features --disable-custom-descriptors -O2` 後は 31,660 → 31,435 B、変更前後とも全 7 入力で一致した。[数値演算の比較](../tests/fixtures/dispatch/NumericDispatchProbe.java) では正負のゼロ、無限大・NaN の整数変換、整数除算のオーバーフローとゼロ除算を検証し、同じ 5 版の各 7 入力で一致した。Java 25 では通常 JAR の `main` から起動する経路も別途 7 入力で比較した。

**✅ 仮想呼び出しの実行時間を比較済み** [計測スクリプト](../tests/measure-dispatch.sh) で同一の `DispatchProbe` を別コンパイルした Cell と組み合わせ、Java 25 向けに変換した。検証用コンパイラでは `Summaries::collect` に空の入力を渡した版、`Summary::recognize` で複数項の式を除外した版、全変換を有効にした通常版を比較した。タイマーを含む JAR の `main` を使うため、上記の `--entry` 版と生成サイズは異なる。

| 変換 | Wasm (B) | フィールド更新 `update` | インターフェース呼び出し `decode` | 例外を含む `run` |
| --- | ---: | ---: | ---: | ---: |
| メソッドの要約なし | 1,860,166 | 23.95 µs | 6.92 µs | 2.93 ms |
| 単純な読み書き・定数など | 1,860,182 | 23.00 µs | 7.38 µs | 3.01 ms |
| 短い数値式を含む通常版 | 1,860,138 | 23.51 µs | 7.00 µs | 3.04 ms |

同じ開発ビルドのランタイムを CPU 1 個に固定し、順方向と逆方向に各 10 回、先頭 2 回を除いた 16 標本の中央値を 3 組比較した。表は各組の中央値の中央。計算結果と副作用の回数は OpenJDK と一致した。通常版は要約なしと比べて 28 B 小さい。実行時間の差は組ごとに符号が変わり、一貫した高速化は確認できなかった。この結果を根拠とする数値式の展開範囲の拡大は見送る。

<a id="scope-nonnull"></a>

**✅ 基本ブロック内の非 null 情報を実装・比較済み** [バイトコード変換](../src/wasm/bytecode/lower.rs) は、入口で検査した `this`、生成に成功したオブジェクト・配列、フィールド・配列アクセスやレシーバーを検査する仮想呼び出しが正常終了したローカル変数を追跡する。同じ参照へのフィールドアクセス、配列長取得、配列の読み書きでは重複した null 検査を省く。ローカルの上書き時はスタック上に残っている旧参照との対応を切る。

上記と同一の変更前の比較アプリで Java 25 の通常 JAR は 25,132 → 24,981 B、`ref.is_null` は 244 → 235 命令、同じ Binaryen 設定で 22,085 → 22,046 B。最適化後も7入力で一致した。さらに[比較アプリ](../tests/fixtures/dispatch/DispatchProbe.java) に右辺のゼロ除算と null 例外の順序、代入途中の参照変更、ループ、例外ハンドラー、配列境界の検証を加え、5版 × 3形式 × 7入力で一致した。

**✅ 前方分岐をまたぐ非 null 情報を実装・比較済み** [非 null の判定](../src/wasm/bytecode/lower/non_null.rs) は `ifnull`・`ifnonnull` の非 null 側、`instanceof` の成功側、1 引数の `Objects.requireNonNull` の正常終了を利用する。キャストとオペランドの複製でも参照元を追跡する。合流時には全経路で成立する情報だけを残し、ループ入口と例外ハンドラーでは引き継がない。

[比較アプリ](../tests/fixtures/dispatch/DispatchProbe.java) に分岐、代入、型検査、例外順序のケースを追加した。同じ入力の Java 25 通常 JAR で Wasm は 35,987 → 34,753 B、`ref.is_null` は 310 → 290 命令。Binaryen 130 の `wasm-opt --all-features --disable-custom-descriptors -O2` 後は 31,444 → 30,239 B で前後とも 7 入力が OpenJDK と一致した。`bash tests/compare-dispatch.sh` では対象 5 版 × 3 形式 × 7 入力で一致した。WAR と Spring Boot 形式は `--entry` で比較した。

**✅ Objects の判定と参照比較から非 null を伝播** [変換処理](../src/wasm/bytecode/lower/non_null.rs) は `Objects.nonNull` の真側、`Objects.isNull` の偽側、既に非 null と分かっている参照と等しい側で後続の検査を省く。`requireNonNull` のメッセージ付き・Supplier 付きの呼び出しが正常終了した場合は第1引数と戻り値を非 null とする。`requireNonNullElse` と `requireNonNullElseGet` では戻り値だけが対象。メッセージの評価、Supplier の呼び出し、例外処理は維持する。

[比較テスト](../tests/compare-null-guards.sh) で OpenJDK 25 の出力と JavaWC の対象 8・11・17・21・25 を照合した。代替値の API は 11 以降の4版で比較した。別途、両テストを `javac --release 11` でビルドし、同じ JAR を Java 25 向けに変換して計測した。NullGuardProbe の `ref.is_null` は 972 → 965 命令、NullFallbackProbe は 946 → 942 命令。Binaryen 130 の `wasm-opt --all-features --disable-custom-descriptors -O2` 後のサイズはそれぞれ 227,944 → 227,623 B、225,107 → 224,457 B で、最適化後も出力が一致した。

**✅ ループ入口で変化しない条件を引き継ぐ。** [制御フロー解析](../src/wasm/bytecode/lower/non_null.rs) は後方分岐の元から入口まで先行ブロックを逆にたどる。入口に到達する全前方経路で成立する非 null と除数の条件のうち、反復中に書き換えられないローカルの情報だけを残す。オペランドスタックの条件は破棄する。途中から入る分岐、例外ハンドラー、旧式のサブルーチン、解析上限を超えた場合は検査を残す。逆方向の探索は1メソッドで命令数の8倍までとし、命令数と先行辺の本数で数える。

[LoopGuardProbe](../tests/fixtures/LoopGuardProbe.java) は入れ子のループ、複数の戻り先、参照の再代入、除数の変更、例外ハンドラーを検証する。Java 25 向けの同一 JAR で Wasm は 123,390 → 123,273 B。[loop-guard 計測](../tests/measure-lowering.sh) は同じ実行系と CPU で変換前後の実行順を入れ替えた。256反復あたりの中央値は 1,231.23 → 1,163.81 ns、Wasm は 116,541 → 115,735 B。アプリ全体での改善率は未測定。

**✅ 呼び出し先の引数への伝播とフィールド値の再利用。** [専用入口の解析](../src/wasm/bytecode/lower/internal.rs) は同じクラスから直接呼ぶ `private static` メソッドのうち、本体が48バイト以下で例外ハンドラーがなく、同期・native・分割配布・実行時の参照検証を必要としないものを調べる。引数のロード直後に配列長やインスタンスフィールドを読む場合、対象の全引数が非 null と分かる呼び出しでだけ、専用入口の初期条件に反映する。引数の組み合わせごとの関数増加を避けるため、同じ引数・戻り値の削減条件につき追加の入口は最大1個とする。ローカルへの代入で条件を破棄し、通常入口の検査は維持する。

同じ基本ブロックで `a.values.length` の直後に同じローカルから同じ `final` 配列フィールドを読み直す場合、[配列長の検査で保存した参照](../src/wasm/bytecode/lower/non_null.rs) を再利用する。初回の null 検査と配列境界の検査は残す。途中の代入や呼び出し、volatile フィールド、分割配布は対象外。

[NullParameterProbe](../tests/fixtures/NullParameterProbe.java) で通常入口との混在、2スロット引数、未使用引数の副作用、再代入、null 例外を確認した。`bash tests/compare-null-guards.sh` の対象 Java 8・11・17・21・25 計19件と `--internal-signature` の1件が OpenJDK 25 の出力と一致した。Java 25 向け比較アプリで `ref.is_null` は967→961命令、`struct.get` は470→469命令、Wasm は315,636→315,177 B、Binaryen 130 の `-O2` 後は300,942→300,424 B。最適化後も出力が一致した。同時期の作業ツリーのビルド間比較であり、速度差は未計測。

### 整数の除算・剰余で検査を省ける条件

**実装・比較済み。** [変換処理](../src/wasm/bytecode/lower.rs) は定数の除数がゼロなら通常の例外処理を保つ。±1 の剰余でも左辺を必ず評価し、−1 による除算は乗算に置換して最小値でのオーバーフローを Java に合わせる。[条件分岐の解析](../src/wasm/bytecode/lower/non_null.rs) は `int`・`long` のローカル変数とゼロの比較から、正なら除算・剰余、ゼロ以外とだけ分かるなら剰余を Wasm 命令で直接処理する。代入・増減で証明を破棄し、前方合流では全経路で成立する条件だけを残す。呼び先への伝播は別途検討する。

[比較テスト](../tests/fixtures/ConstantDivisionProbe.java) は `bash tests/compare-runtime.sh --constant-division` で Java 8・11・17・21・25 と一致した。Java 25 向けの20万反復の小規模な試験で、定数版は113,746 → 112,844 B、正の除数を確認する版は113,773 → 113,042 B になった。各1反復の中央値は4.09 → 3.99 ns、8.23 → 7.83 ns で、速度差は小さい。

**✅ 呼び出し元で確認した除数の条件を利用。** [変換処理](../src/wasm/bytecode/lower/non_null.rs) は `int`・`long` と整数定数の比較を左右どちらの順でも調べる。0 と −1 を条件に代入し、その分岐に進めない値を個別に除外する。連続する条件は情報を追加し、経路の合流では全経路で成立する情報だけを残す。剰余は 0 を、除算は 0 と −1 の両方を除外できれば直接 Wasm の符号付き命令を発行する。

呼び出しの解決後、別クラスを含む静的な `(II)I`・`(JJ)J` ヘルパーにも同じ条件を適用する。引数の評価後に宣言クラスを初期化する順序を保つ。同期、例外ハンドラー、動的定義、分割配布、引数の逆転、その他の副作用がある場合は通常の呼び出しを残す。

[GuardedDivisionProbe](../tests/fixtures/GuardedDivisionProbe.java) と定数除算の比較を `bash tests/compare-runtime.sh --constant-division` で OpenJDK 8・11・17・21・25 に対して実行し、結果・例外・クラス初期化の順序が一致した。Java 25 向けの [guard-helper 計測](../tests/measure-lowering.sh) は同じ実行系で CPU を固定し、各200万回、予熱2回・計測6回を実行順を入れ替えて3組比較した。1回あたりの中央値は 12.98〜13.33 → 11.57〜11.88 ns、Wasm は 116,594 → 116,596 B。各組ともチェックサムが一致した。

**✅ 複数の演算を含む呼び先に除数の条件を伝える。** 本体が24バイト以内、返却を除く12命令以内で、引数、同じ型の定数、二項演算からなる式に適用する。各除算・剰余の被除数と除数がどちらも引数そのものであることを確かめる。`x / n` と `x % n` を両方使う式は、商を1度求め、`x - (x / n) * n` で余りを得る。剰余だけを使う式では `MIN_VALUE % -1` に対しても剰余命令を保つ。`x / (n - 1)` のような別の除数、検査のない直接呼び出し、公開入口には元の処理を残す。

[同じ比較アプリ](../tests/fixtures/GuardedDivisionProbe.java) に符号、最小値・最大値、除数の変更、副作用と引数の逆転を追加し、OpenJDK 8・11・17・21・25 と照合した。Java 25 向けの `guard-combined` と `guard-wide` を各200万回、上記と同じ設定で3組ずつ再測定した。各組の中央値は int が 12.79 → 9.69、10.94 → 9.82、12.30 → 10.18 ns、long が 11.35 → 13.65、12.48 → 9.85、19.00 → 16.29 ns。long は1組で遅く、安定した改善は確認できていない。Wasm はそれぞれ 26 B、23 B 増えた。

**✅ プリミティブ配列を読む静的メソッドに添字の範囲を伝える。** [変換処理](../src/wasm/bytecode/lower/indexed_helper.rs) は、0から始まり `i < a.length` を満たす間だけ1ずつ進むループで、配列と添字が変わらず、呼び先が `return a[i]` だけのときに適用する。8種類の要素型に対応し、符号拡張・ゼロ拡張を区別する。クラス初期化を呼び出し位置に保ち、Java の重複した null・添字検査を除いて WasmGC の読み出しを生成する。0反復時の初期化は増やさない。同期メソッド、分割出力、動的に定義した呼び先には適用せず、直接呼べる元の入口は検査を保つ。

[IndexedHelperProbe](../tests/fixtures/IndexedHelperProbe.java) を OpenJDK 8・11・17・21・25 と照合した。Java 25 の生成コードで配列読み出しが8か所増えたことを確認した。[indexed-helper 計測](../tests/measure-lowering.sh) で int 1,024要素の合計を各1,000回、CPU を固定し、実行順を入れ替えて3組比較した。各組の中央値は 5.77〜5.83 → 4.00〜4.24 µs、Wasm は 120,457 → 120,467 B。チェックサムはすべて一致した。

**✅ 参照配列への代入で不要な型検査を省く。** [Wasm 生成時](../src/wasm/bytecode/lower.rs) に、格納値が null の場合、または実際の要素型に格納値を代入できると証明できた場合に限り、`aastore` の型検査を省く。直接解決できた `anewarray` の実型をローカル変数や配列リテラルの参照複製に引き継ぎ、合流点では全経路で一致した情報だけを使う。生成元が不明でも、要素型が配列でない final クラスならそれ以上狭まらない。非 null 値については、要素型が配列・インターフェースの場合や分割出力、実行時検証が必要な場合は検査を残す。配列の null 検査、添字検査、右辺の評価順、WasmGC の書き込みは変えない。

[ArrayStoreProofProbe](../tests/fixtures/ArrayStoreProofProbe.java) で共変配列、再代入、分岐の合流、多次元配列、例外の優先順位と右辺の副作用を OpenJDK 8・11・17・21・25 と照合した。Java 25 の検証アプリでは `array.set` が11か所のまま型検査呼び出しが11 → 5か所、Wasm が 1,473,014 → 1,472,970 B になった。

[reference-store 計測](../tests/measure-lowering.sh) では Java 25 向けに String 配列256要素の書き換えを各4,096回実行した。CPU を固定し実行順を入れ替えた3組で、1配列あたりの中央値は 22.12 → 19.08、19.80 → 21.62、21.82 → 21.68 µs。単発の書き込みでも結果がばらつき、速度の改善は安定しなかった。計測アプリでは型検査用の共通関数が不要になり Wasm は 120,234 → 119,505 B に縮小した。他の代入箇所に検査が残る場合はこの関数も残る。

**✅ 分岐や副作用がある配列ヘルパーへ添字の範囲を伝える。** [リンク処理](../src/wasm/bytecode/link.rs) は、呼び出し側で上記のループ条件を証明できたとき、同じメソッドの検査済みの入口を全該当箇所で共有する。[命令の判定](../src/wasm/bytecode/lower/indexed_helper.rs) は、配列・添字の引数を一度も変更しないこと、同じ基本ブロック内でその2引数を連続してロードした直後の読み出しであることを要求する。分岐、フィールド更新、例外ハンドラー、クラス初期化、スタックトレースを通常のメソッドと同様に生成する。参照配列にも適用するが、取り出した要素の null 検査や `a[i+1]` の添字検査は残す。通常の入口は独立に検査する。

**✅ 参照配列の実型から証明した代入可否を呼び先に伝える。** `put(Object[] a, int i, Object v)` などへの呼び出しで、実配列の要素型と値の型の関係から格納できると証明したときだけ、代入の型検査を省く入口を使う。引数3個が不変で、同じ基本ブロックで順にロードした直後の `aastore` だけが対象。配列が null の場合や添字が範囲外の場合の例外、他の値の代入時の型検査は維持する。生成する入口には呼び出し元固有のクラス番号を埋め込まないため、型の組み合わせが増えても入口は増えない。

いずれも直接解決した静的メソッドのうち本体96バイト以内に限定する。同期メソッド、ネイティブメソッド、旧式サブルーチン、動的に定義した呼び先、分割出力は対象外。96バイトは複製量を抑える暫定上限。通常入口は未検査の呼び出しや反射などから要求されたときだけ生成する。両方の入口を出力する場合はコード量が増える。

Java 25 向けに [IndexedHelperProbe](../tests/fixtures/IndexedHelperProbe.java) の Wasm を比較した。分岐後の2回の読み出しに対する配列長取得は 2 → 0 回、例外ハンドラーを含む3回の読み出しでは 3 → 1 回になり、後者には `i+1` の検査が残った。アプリ全体は 135,453 → 135,320 B。[ArrayStoreProofProbe](../tests/fixtures/ArrayStoreProofProbe.java) では通常入口と検査済み入口を両方使い、1,480,474 → 1,480,676 B。1メソッド内に引数の代入と別の値の代入がある例では、書き込み2か所と添字検査2か所を残して型検査だけが 2 → 1 か所になった。

[ArrayHelperReflectionProbe](../tests/fixtures/ArrayHelperReflectionProbe.java) では通常の直接呼び出しがなくても、反射で呼ぶと添字・型の例外が発生し、書き込みに失敗した配列の内容も変わらないことを確認した。`bash tests/compare-runtime.sh --array-update` の7ケースを OpenJDK 8・11・17・21・25 と照合した。

[計測スクリプト](../tests/measure-lowering.sh) の `JAVAWC_MEASURE_CASES="indexed-branch store-helper"` で Java 25 向けの変更前後を同じ実行系で比較した。CPU を固定し、実行順を入れ替え、予熱2回・計測6回の中央値を3組記録した。チェックサムは全組で一致した。

| 計測内容 | 1配列あたりの中央値（変更前 → 変更後、µs） | Wasm の大きさ（B） |
| --- | --- | --- |
| `indexed-branch` は int 1,024要素に対し偶奇で計算を切り替え、各1,000回実行 | 6.61 → 5.83、6.38 → 5.31、6.30 → 5.35 | 120,582 → 120,316 |
| `store-helper` は String 256要素を Object[] 経由で書き換え、各4,096回実行 | 23.23 → 20.86、26.78 → 20.48、22.14 → 20.11 | 120,508 → 119,780 |

**✅ 内部メソッドの未使用引数と戻り値を Wasm の関数型から外す。** [引数と戻り値の解析](../src/wasm/bytecode/lower/internal.rs) を、同じクラスから直接呼ぶ `private static` メソッドに適用する。引数の読み書きと `iinc` を確認し、long・double の2枠目を含めて触れない引数だけを除く。引数の評価順を保ち、不要な局所変数の読み出しや定数は省く。呼び出しや例外を伴う式は評価した後で値を捨てる。途中の引数を除くときは後続の必要な値を一時変数に退避できる。

同じクラス内の直接呼び出しがすべて結果を捨て、その呼び出しの直後に同じ基本ブロックで適切な幅の `pop` または `pop2` がある場合に限り、内部の戻り値をなくす。結果を求める式の副作用や例外は保つ。Java の検証には元の記述子を使い、反射・メソッド参照などからは通常の入口を使う。現状は本体512バイト、引数32個までとし、同期・ネイティブ・旧式サブルーチン・実行時検証が必要なクラス・分割出力は除外する。

[InternalSignatureProbe](../tests/fixtures/InternalSignatureProbe.java) を `bash tests/compare-runtime.sh --internal-signature` で OpenJDK 8・11・17・21・25 と比較した。Java 25 の Wasm では `mixed` の引数が5個から3個になり、`dropped` は引数1個・戻り値なしとなった。通常入口も必要な検証アプリ全体は 1,787,515 → 1,787,599 B。[計測](../tests/measure-lowering.sh) の `unused-args` は 115,517 → 115,498 B、`unused-result` は 115,626 → 115,622 B。CPU を固定し実行順を入れ替えた3組でチェックサムが一致した。速度には一貫した改善がなく、サイズへの効果も通常入口の要否に左右される。

**✅ 例外を送出しない保護区間の catch を簡略化する。** [リンク処理](../src/wasm/bytecode/link/batches.rs) で空のクラス初期化を確定した後、[各区間の命令と呼び先](../src/wasm/bytecode/body/catches.rs) を調べる。算術・ローカル変数操作など送出しない命令だけからなる短いメソッドの情報を最大4回伝播する。パッケージ名の登録だけを行う初期化は呼び出し元で同じ初期化が成功済みの場合だけ安全とする。初回のホスト登録を省かない。未確定の呼び先・再帰・間接呼び出し・ループ先頭へのスケジューラ処理挿入などを除外する。

Java の例外ハンドラーの型・スタック検証はそのまま行う。送出し得る例外がない基本ブロックでだけ `try_table`、捕捉した例外の型判定、ハンドラーへの分岐を省き、通常の分岐深度・行番号・ループ位置を再計算する。`finally` の通常経路や他の区間から到達するハンドラー本体を消さない。分割出力には適用しない。リンク時のメモリ増加を抑えるため判定を保留する本体を Wasm 512命令以下に限定した。

[CatchEdgesProbe](../tests/fixtures/CatchEdgesProbe.java) を `bash tests/compare-runtime.sh --catch-edges` で OpenJDK 8・11・17・21・25 と比較した。Java 25 の Wasm は 258,094 → 257,899 B、`try_table` は39 → 33か所。計算だけの2段の呼び出しでは1 → 0か所になり、ゼロ除算、クラス初期化の失敗、配列の暗黙例外、コールバックを捕捉する区間は残った。再送出と `finally` の実行回数も一致した。

[catch-edges 計測](../tests/measure-lowering.sh) では2段の計算を各100万回実行した。Java 25 向けに CPU を固定し実行順を入れ替えた3組の中央値は 17.73 → 16.81、13.67 → 13.42、13.41 → 13.50 ns。速度の差は小さく、1組では遅かった。チェックサムは全組で一致し、Wasm は 115,705 → 115,669 B になった。

**✅ ループ中の不変な設定値を最初の反復で読む。** [フィールド解析](../src/wasm/bytecode/lower/loop_field.rs) は、0から始まる配列ループで、ローカル変数の参照先が変わらず、直接解決した非 volatile の final プリミティブフィールドを読む場合に適用する。元の読み出し位置で添字が0のときだけ null 検査と読み出しを行い、Wasm ローカルに値を保持する。0反復時は設定に触れず、外側のループから再び入ると値を取り直す。読み出しより先に投げる例外の順序も保つ。

対象は分岐のない本体で1か所のフィールドを読む場合。配列の読み出し・算術と、同一クラス内で演算だけを行う64バイト以内の静的ヘルパーなどに限定する。受け手の再代入、フィールドへの書き込み、任意のコールバック、同期、動的解決、分割出力などは元の処理を保つ。

[LoopFieldProbe](../tests/fixtures/LoopFieldProbe.java) を `bash tests/compare-runtime.sh --loop-field` で OpenJDK 8・11・17・21・25 と比較した。例外の順序・null 例外のメッセージ・設定の差し替え・long・volatile・再入を確認した。Java 25 向けの [loop-field 計測](../tests/measure-lowering.sh) は、1,024要素を各2,000回、CPU を固定して単独で5組測定した。1配列あたりの各組の中央値は 6.59 → 5.81、6.73 → 5.87、6.59 → 5.95、6.56 → 6.04、9.47 → 5.83 µs。チェックサムは全組で一致し、Wasm は 254,307 → 254,317 B。別の計測を同じ CPU 上で同時実行した組は比較から除外した。

**✅ 送出し得る例外が1種類のときに最初に一致する catch を選ぶ。** [例外経路の解析](../src/wasm/bytecode/body/catches.rs) は、生成直後に送出する例外の型と、直接呼び出し先が送出する型を照合する。全経路で同じ型に限られるとき、例外表の順序と継承関係に従って、捕捉したオブジェクトを対応するハンドラーに渡す。例外の生成、メッセージ、スタックトレースの採取、finally は残す。文字列リテラルの intern とトレース採取のホスト実装は Java コードを呼び戻さず、Java 例外タグを送出しない。複数の型、未解決の呼び出し、既存オブジェクトの再送出、分割されたアプリ、型判定に任意のクラス解決が必要な場合は通常の処理を使う。

[CatchTypesProbe](../tests/fixtures/CatchTypesProbe.java) と既存の CatchEdgesProbe を `bash tests/compare-runtime.sh --catch-edges` で OpenJDK 8・11・17・21・25 と照合した。前者の Java 25 向け Wasm は 119,660 → 119,567 バイト。[catch-types 計測](../tests/measure-lowering.sh) では10万回の整数除算で256回に1回ゼロ除算を発生させ、3つの catch の2番目で捕捉した。CPU を固定し実行順を交替した5組の中央値は 806.27 → 608.72 ns/回、Wasm は 116,309 → 116,256 バイト。例外の発生頻度や判定の数に依存するため、通常の除算全体の改善率には使わない。

優先順位は、まず既知レシーバーのアクセサーと非 null 情報をつなぎ、次に同じ要約を配列ヘルパーや複数実装の定数戻り値へ広げる。最終リンクが閉じている範囲と、汎用入口が必要な理由を生成箇所ごとに記録する。実アプリでは変換の有無を同じ Wasm 最適化・AOT 条件で比較し、実際に通った呼び出し・検査の数、処理時間、AOT ファイルの大きさを測って既定の適用範囲を決める。

## 40. unkernel の最適化から javawc に取り込む候補

2026-12-11 に `pithings/unkernel` で著者が `mizchi` の PR を公開・終了の両方から調べた。19件のうち16件がマージ済み、#290 は公開中、#190 と #282 は未マージで終了していた。**最初に試すのは CRC32 の1バイト更新、次がヘッドレス画像の行変換**。どちらも javawc の現行 Wasm に対象の処理があり、同じ Java プログラムを OpenJDK で実行して結果を照合できる。標準 SDK の実装・表はランタイムが1個持ち、アプリの最終リンクでは、入力の表現と呼び出し単位に合う入口を選ぶ。[対象 PR の一覧](https://github.com/pithings/unkernel/pulls?q=is%3Apr+author%3Amizchi)

### 1. CRC は、1バイト・GC 配列・直接バッファで経路を変える

unkernel の #277 は CRC32 と CRC32C を8バイトずつ処理する *slicing-by-8* にした。1バイトごとに直前の計算結果を待つ依存を短くし、8本の表で引いた値を XOR で合成する。通常の整数命令で動き、SIMD は必須ではない。上流の Apple M5・Node 24・非整列の 4 MiB バッファでの **CRC32C** は 449 → 2,139 MB/s。両多項式の表は計16 KiBで、短い入力には従来経路を使っている。この倍率は Wasmtime や javawc の測定値ではない。[unkernel #277](https://github.com/pithings/unkernel/pull/277)

| javawc の入口 | 確認できた現状 | 試す変更 |
| --- | --- | --- |
| **✅ 完了** `CRC32.update(int)` | 下位8ビットから計算した寄与を Wasm 側で XOR し、CRC の状態を更新する。 | 1要素の配列を確保してホストに渡す従来版と、スカラーをホストに渡す試作を比較し、共有のゲスト関数を採用した。生成された更新関数では配列の確保、ホスト呼び出し、CRC 表のいずれも不要になる。[公開 API のコード生成](../src/wasm/bytecode/zip_reader/checksum.rs) · [OpenJDK との比較用フィクスチャ](../tests/fixtures/Crc32ByteUpdateProbe.java) |
| **✅ 完了** `update(byte[], off, len)`、ZIP エントリ | CRC32・Adler32・CRC32C は WasmGC の配列の型と範囲を検査し、ストアを排他的に借用している間だけ直接読む。16 KiB の作業配列と分割コピーを廃止した。 | CRC32 と Adler32 は `zlib-rs`、CRC32C は Castagnoli 多項式の8表版を使う。末尾の7バイト以下は1表で処理する。[ZIP のホスト実装](../src/runtime_cli/archive/zip_input.rs) |
| **✅ 確認済み** 直接バッファ | 直接メモリのチャンクを `zlib-rs` に渡す CRC32 経路は維持する。 | `bash tests/compare-runtime.sh --checksums` でチェックサムを OpenJDK 8・11・17・21・25 と比較した。Java 11 以降ではヒープ・読み取り専用・直接バッファの値と position、limit も一致した。[直接バッファの実装](../src/runtime_cli/checksum.rs) |

CRC32C の計算単体を `rustc -O` で比較した。先頭を1バイトずらした同一の 1 MiB を16回連続更新し、7組の中央値を1回あたりに換算すると、1表版は 1.82 ms、8表版は 0.40 ms だった。静的な表は 1 KiB から 8 KiB に増える。1バイトと7バイトの入力では差が 0.1 ns 未満だった。この測定には Wasm とホスト間の受け渡しや ZIP の展開を含まない。ZIP 全体の所要時間は別途測定する。

ZIP の追加フィールドも配列を直接参照し、日時や ZIP64 サイズを読むたびにヘッダーと値をコピーする処理を省いた。ストリームとファイルの日時解析を共通化し、途中で切れたフィールドより前に取得した値は保持する。

CRC32 の1バイト更新を、AMD Ryzen AI 9 465 上の開発ビルドの CLI に組み込んだ Wasmtime 51.0.1 で比較した。各版で30万回のウォームアップ後に、`(i * 33) ^ (i >>> 5)` を渡す200万回の更新を7回測った。中央値は配列経由が6,403 ms、スカラーのホスト経由が569 ms、Wasm の整数演算が13.4 ms。7回とも CRC 値は `680311677` だった。Wasm の整数演算版はこの JAR の生成 Wasm を79バイト増やした。計測対象は更新ループで、CLI の起動・コンパイル時間と大きな ZIP の処理時間は含まない。

### 2. ヘッドレス画像は、画素形式を行の外で決める

#188 は XRGB8888 → RGBA の固定変換を128ビット SIMD で4画素ずつ処理した。Apple M5・Node 24 の 960×540、出力再利用、境界のコピー込みで 0.285 → 0.149 ms/frame。[unkernel #188](https://github.com/pithings/unkernel/pull/188)

**✅ 完了** `TYPE_INT_RGB` の矩形 `BufferedImage.getRGB`／`setRGB` は、画素形式をループの外で一度判定する。読み取りは不透明アルファを補い、書き込みは RGB の下位24ビットを格納する。Java 8・11・17・21・25 の OpenJDK と、部分画像、正負の走査幅、短い配列で例外が発生するまでの書き込みを照合した。[javawc の矩形処理](../src/wasm/bytecode/desktop/image.rs) · [比較用フィクスチャ](../tests/fixtures/HeadlessRgbRegionProbe.java)

CRC32 と同じ開発環境で、160×160の画像と入出力配列を再利用し、3組のウォームアップ後に矩形の書き込みと読み取りを20組ずつ7回測った。中央値は9.24 msから5.21 msになった。各回のチェックサムは OpenJDK と一致し、この JAR の生成 Wasm は496バイト増えた。

次に、リニアメモリ上に既にある画像・エンコーダー入力で SIMD シャッフルを試す。GC 配列を SIMD 用に転送する版は往復コピー込みで比較する。

現行版で透明・半透明を含む幅5の1行をオフセット付きの出力配列へ返すと、整数 RGB・ARGB・ARGB_PRE とバイト BGR・ABGR・ABGR_PRE の6形式で結果のハッシュが OpenJDK と一致した。試作では4画素未満と端数、負の走査幅、部分画像、重なる入出力、乗算済みアルファの丸め、範囲外で例外が出るまでに書いた画素も照合する。第20節の Pixman 合成とは測定範囲を分け、画素変換だけの時間と、帳票を描画して画像を出力するまでの時間を取る。

### 3. 起動・ビルド・I/O への適用条件

| 上流の変更 | javawc で試す場所と判断基準 |
| --- | --- |
| **#185 と #314。中間コピーと不要な依存を減らす** | 現行の WAR は LZ4 ブロックを使い、非圧縮 payload の連結は旧形式に限られるため、旧形式の事前予約は見送った。圧縮対象のファイルは索引の順に消費する。4 KiB 以下の通常ファイルは元のバッファをまとめ処理に渡し、大きなファイルは圧縮後に解放する。索引先頭のキー領域も先に確保する。[入口の回帰試験](../tests/check-entry-imports.sh) は最小の CLI と Servlet を Java 25 向けに変換し、[ホスト import の一覧](../tests/fixtures/entry-imports.txt) にない追加と CLI への Servlet 呼び出しの混入を検出する。[unkernel #185](https://github.com/pithings/unkernel/pull/185) · [#314](https://github.com/pithings/unkernel/pull/314) · [WAR のリソース出力](../src/wasm/archive_runtime/web.rs) |
| **#186・#222・#223。待ち時間を重ね、必要な初期化を先に済ませる** | #186 はメモリ入力で起動時間がほぼ同じだったが、両入力に各80 msの遅延を入れると 180.0 → 96.9 ms。core の起動判定で読み込んだ `--module` のバイト列は、組み込み実行が確定した時点からローダーに引き渡す。判定が完了すれば残りのモジュールは実際のロード時だけ開く。分割モジュールの SHA-256 は従来通りロード対象のバイト列で検証する。外部実行が候補に残る間は全モジュールをメモリに保持しない。クラス登録、リンク、Java の初期化と失敗の順序は保つ。現行 core の preload 処理を起点に、キャッシュ命中・不命中、初回応答、RSS を測る。#222・#223 の worker 先行準備・遅延起動は実際に複数 worker が必要な配備でだけ比べる。[unkernel #186](https://github.com/pithings/unkernel/pull/186) · [#222](https://github.com/pithings/unkernel/pull/222) · [#223](https://github.com/pithings/unkernel/pull/223) · [core のロード順](../src/runtime_cli/core_host.rs) |
| **#311・#312。準備完了を通知する** | `poll_sources` は準備状態を確認し、未準備なら WASI の `Host::poll` とタイムアウトで待つ。準備済みの記述子があれば待ち時間を0にする。定期的な再試行はなく、別の通知経路を足しても短縮できる待ち時間がないため見送った。[unkernel #311](https://github.com/pithings/unkernel/pull/311) · [#312](https://github.com/pithings/unkernel/pull/312) · [既存の selector](../src/runtime_cli/datagrams/selector.rs) |
| **#313。独立した I/O の同時実行数を制限する** | 候補はアプリが既に非同期に開始した独立な HTTP 読み取り。ホスト側の直列待ちが見つかった場合に限り、並行数・未消費バイトを制限して重ねる。順序を要求する送信先では順序を保ち、キャンセル・切断・遅い先頭応答でのメモリを試す。同期 Java 呼び出しや副作用を持つ Servlet ハンドラーの実行順は保つ。[unkernel #313](https://github.com/pithings/unkernel/pull/313) |
| **#280・#281・#282。並列度と配置を実負荷で比較する** | #280 の測定法を先に採る。1・2・4並列で短い要求と長い要求を混ぜ、スループット、p95、CPU 時間、RSS を同じ仕事量でも測る。#281 の条件付き配置は将来 worker 間の受け渡しが支配的な場合の候補。#282 の移動延期は未マージで、4 CPU の一部負荷は悪化した。Java スケジューラーへの既定導入を支持する結果は得られていない。[unkernel #280](https://github.com/pithings/unkernel/pull/280) · [#281](https://github.com/pithings/unkernel/pull/281) · [#282](https://github.com/pithings/unkernel/pull/282) |

**依存 Wasm の二重読み込み。** Linux で `bash tests/check-entry-imports.sh` を実行し、空の依存モジュールを指定した CLI で起動プロパティのマーカーの有無を変えた。ファイルを開く回数はどちらも2回から1回になった。16 MiB のカスタムセクションを持つ依存モジュールでも1回だった。`bash tests/compare-split-jar.sh` で分割先の移動、欠落と SHA-256 不一致の拒否、分割 JAR・WAR を確認した。複数ファイルの並列ロードは未実施。

**WAR のビルド時メモリ。** 各ファイルに異なる8桁の番号を512回繰り返した 4 KiB のテキストを16,384件と web.xml を格納し、同じ WAR を Java 25 向けに各3回変換した。開発ビルドで `/usr/bin/time` のピーク RSS の中央値は 317,284 → 275,832 KiB（約13%減）。6回すべてで Wasm 全体の SHA-256 が一致した。ビルド時間は 3.35～3.78 秒と 2.41～3.55 秒で重なり、速度改善は判定しない。

### AOT 配備で優先度が低い変更

- **kwemu の JIT キャッシュ。** #290 は Mayuki Sawatari 氏の Nunkernel 由来の2変更を mizchi 氏がまとめた公開中の PR。デコード済みブロックのキャッシュ拡大と JIT しきい値変更を合わせて Chromium の Speedometer は 13.8% 上昇したが、ゲスト RAM は vCPU あたり 9 → 32 MiB。#193 は JIT が既存領域を置き換える回数を減らす。Java バイトコードをビルド時に1個の Wasm にして AOT 配布する通常経路では、実行時に命令ブロックをデコードしてキャッシュしたり、JIT 領域を作り直したりする費用は発生しない。動的クラス定義が支配的な配備でだけ、別途そのコンパイル回数を測る。[unkernel #290](https://github.com/pithings/unkernel/pull/290) · [#193](https://github.com/pithings/unkernel/pull/193) · [動的クラスのコンパイル](../src/runtime_cli/archive/dynamic_classes.rs)
- **ゼロ走査・パケット・音声の SIMD。** #187 のゼロブロック判定は、疎な初期メモリ像を扱い、ゼロと分かると転送や書き込みを実際に省ける場合に有効。通常の WAR リソースはゼロバイトも内容に含む。#189 の Internet checksum は OS や WASI が TCP/IP を担当する構成では対象のループがアプリに現れない。#190 の PCM 変換と無音判定の融合は未マージで、Java Sound に同じ2走査があると確認できた段階で再検討する。[unkernel #187](https://github.com/pithings/unkernel/pull/187) · [#189](https://github.com/pithings/unkernel/pull/189) · [#190](https://github.com/pithings/unkernel/pull/190)
- **ツールチェーンの更新漏れ。** #230 はパッチ変更時のビルド無効化。javawc の Linux AOT キャッシュは既に Wasm 本体、成果物の種類、パッケージ版、Wasmtime の互換性ハッシュをキーに含める。同一入力 Wasm のネイティブ出力が変わるバックエンドパッチを適用した場合にもキャッシュが無効になるかをテストし、足りない入力が確認された場合にその識別子を加える。[unkernel #230](https://github.com/pithings/unkernel/pull/230) · [現在の AOT キャッシュキー](../src/runtime_cli/aot_cache/linux.rs)

採用判断では同じ入力・同じ AOT 設定で現行版と候補を交互に実行する。CRC は ZIP 読み取り、画像は出力完了、起動は最初の正常応答までを含める。今回 javawc で確認したのは現行のコード経路と結果の一致であり、候補の実装・速度測定は次段階とする。

## 41. 8種類のラッパーと1文字の String を、参照が不要な区間で値として扱う

**採用候補は、アプリの最終リンクで値しか使わない区間を証明し、そこではオブジェクトを作らずに計算する方式とする。** 型名、公開メソッドの記述子、参照比較、例外は対象リリースの Java と揃える。キャッシュと実際のオブジェクトを作る処理はランタイムが提供する。第13節の寿命解析と第39節の呼び出し先・null 解析を組み合わせれば、キャッシュ範囲外や実行時に決まる値にも適用できる。

2026-12-12 時点で JEP 401 は JDK 28 にプレビューとして統合され、JDK 29 の早期アクセス仕様にも掲載されている。プレビューを有効にすると8種類のラッパーは値クラスになり、`String` は引き続き同一性を持つ。javawc が現在対象とする Java 8・11・17・21・25 では、同じ値を持つ別々の参照を区別できる。ここでは JEP 401 の実装技法であるスカラー化と配列要素の平坦化を先行して試す。[JEP 401](https://openjdk.org/jeps/401) · [JDK 29 早期アクセスの JLS 差分](https://download.java.net/java/early_access/jdk29/docs/specs/value-objects-jls.html)

### 参照を共有できる条件と、既存アプリとの互換性

| 式・処理 | 仕様と採用する規則 |
| --- | --- |
| 自動 boxing と `valueOf` | Java SE 25 の JLS は、定数式の `boolean`、`char` の U+0000～U+007F、`byte/short/int/long` の −128～127 を同じ型へ boxing したときに同一参照を保証する。さらに `Integer.valueOf(int)` は実行時の引数でも −128～127 を必ずキャッシュし、範囲外の共有も許す。対象リリースごとに言語と API の両方の契約を満たす。[JLS 5.1.7](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html#jls-5.1.7) · [Integer.valueOf](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Integer.html#valueOf(int)) · [Character.valueOf](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Character.html#valueOf(char)) |
| `Integer a = 1000, b = 1000;` | この2回の boxing で `a == b` が true になる実装も仕様に適合する。一方、今回の OpenJDK と javawc は false を返した。キャッシュ拡大で既存の比較結果や `IdentityHashMap` の要素数が変わり得るため、互換性を保つ既定の最適化では、参照が観測される場合に現行の生成規則を使う。`Integer c = a` なら `a == c` は必ず true。両辺が参照型の `==` と、`a == 1000` の数値比較を区別する。[参照の等価演算](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.21.3) · [value-based class の契約](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/doc-files/ValueBased.html) |
| `new Integer(x)`、`new String(s)`、実行時の文字列連結 | 対象リリースの `new` は評価ごとに新しい参照を返す。定数式でない `"" + c` にも新しい文字列が必要になる。一方、文字列リテラル、文字列の定数式、`intern()` は正規化された参照を使う。生成元と別名を追い、値が同じという情報だけで参照をまとめない。[JLS 15.9.4](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.4) · [JLS 15.18.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1) · [String.intern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#intern()) |

### コンパイラが選ぶ内部表現

1. **局所値と内部メソッド。** `Boolean/Byte/Short/Character/Integer` は `i32`、`Long` は `i64`、`Float/Double` は `f32/f64` で運ぶ。狭い型は符号拡張・ゼロ拡張の規則を保つ。null を取り得る場合は値に存在フラグを添え、元の unboxing 位置で `NullPointerException` を発生させる。型が混在する場合、`Integer(1)` と `Long(1)` の区別も必要になる。浮動小数点の `equals` とハッシュは NaN を正規化し、正負のゼロを区別する。生ビットを読む経路では元のビットを保つ。[ラッパーの比較・ハッシュ](../src/wasm/bytecode/boxing.rs)
2. **1文字の String。** 判定は `length() == 1`、すなわち UTF-16 コード単位が1個。NUL、和文、単独サロゲートを含む。補助文字のサロゲートペアは長さ2である。`String.valueOf(c)` の結果が内容だけに使われる場合は、`c` を符号なし16ビット値で運び、`length()` は1、`charAt(0)` と `hashCode()` は `c` に置き換える。可変添字の範囲外例外、引数の評価順、null と空文字の区別を保つ。参照が外へ出る文字列は生成元の契約に従う。全65,536通りの文字列を常駐させる費用を避けられる。[String.valueOf(char)](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#valueOf(char)) · [文字列の生成](../src/wasm/bytecode/standard.rs) · [intern の管理](../src/runtime_cli/archive/string_intern.rs)
3. **外部へ出ない配列・フィールド。** 要素の実型とすべての読み書きを追える `Integer[]` は `int[]`、非 null 要素がすべて1文字の `String[]` は `char[]` にし、null がある列には1要素1ビットの存在表を付ける。既定値は全要素 null とし、上書き・消去時にビットも更新する。参照配列としての公開、共変な別名、未解析の書き込み、複数スレッドへの公開がある場合は通常の表現を使う。短い列では配列ヘッダーの増分も比較する。
4. **参照が必要になる境界。** 初版は同一性が観測され得る生成箇所を通常の GC 表現に残す。対象は参照比較、`identityHashCode`、モニター、弱参照、シリアライズ、反射や未知の呼び出しへの引き渡しなど。次段階で、特定の分岐だけが参照を必要とする場合に、その分岐で一度だけ実体化して全別名に同じ参照を渡す。外部から受け取った参照を返す場合は元の参照を返す。クラス初期化、引数評価、コンストラクターの副作用・例外を元の位置に保てることを条件にする。[共有先との参照比較試験](../tests/fixtures/SharedConstantsProbe.java)

### 実装した局所変換

[リンク時の判定](../src/wasm/bytecode/link/immediate.rs)で組み込みの呼び出し先を確認し、同じ基本ブロック内で値だけを取り出す箇所を変換する。8種類の `valueOf(基本型)` と対応する値取得では、引数の評価を残して基本型の変換だけを行う。`String.valueOf(char)` と `Character.toString(char)` に続く `length()`・`isEmpty()` は定数に、`hashCode()`・`charAt(0)`・`codePointAt(0)` は符号なし16ビット値にする。可変添字、明示的なコンストラクター、参照比較、`intern()`、外部への保存、制御フローの合流、解決時の検査が残る経路は従来どおり処理する。間に同じローカルへの格納と読み出しが1組だけある場合も、例外ハンドラーを含むメソッド全体でそのスロットを参照として1回しか読まなければ変換する。配列とフィールドの平坦化は別途検討する。

Java 25 向けの小規模な試験で、キャッシュ外の整数を20万回処理したときの1反復は直接取り出す場合が90.9 → 3.94 ns、ローカル変数経由が94.1 → 4.05 ns。1文字のハッシュ・長さ・先頭文字を合算する2万回の試験は512.5 → 4.09 ns。各版を交互に2回起動し、各8回の冒頭2回を除いた中央値で、結果の合計も一致した。

[比較テスト](../tests/fixtures/ImmediateUnboxingProbe.java)は `bash tests/compare-runtime.sh --immediate-unboxing` で実行できる。Java 8・11・17・21・25 で、キャッシュ境界、異なる数値型への変換、NaN、負のゼロ、単独サロゲート、例外、引数の副作用を比較した。

### ✅ 実装済み。ローカル配列に基本型と存在ビットを格納する

[配列の変換](../src/wasm/bytecode/lower/value_array.rs) は8種類のラッパーと1文字の String に対応した。引数以外のローカル変数へ直接格納し、その変数への参照の代入が1か所で、全利用箇所を列挙できる配列を対象にする。通常のバイトコード検証を行い、[リンク時の判定](../src/wasm/bytecode/link/immediate.rs) で組み込みの生成・取得処理を確認した後に配列単位で変換する。添字は定数または整数のローカル変数。例外ハンドラー、旧式のサブルーチン、分割モジュール、別名、配列の外部公開、参照比較、型や呼び出し先が確定しない使い方があれば従来通りの参照配列を使う。解析量は1メソッド2,048命令以内、候補16か所以内に制限した。

- ラッパーは対応する基本型で格納し、同じ型への unboxing と null 判定を扱う。1文字の String は UTF-16 の1単位として保持し、`length()`、`hashCode()`、`charAt(0)`、`codePointAt(0)` と null 判定を扱う。
- 初期状態と null の書き込みは存在ビット0、ゼロや NUL を含む値の書き込みは1。長さが定数で32以下なら Wasm の i32 ローカルを確保ごとに0に戻す。それ以外では32要素ごとに1ワードの存在表を使う。負の配列長、範囲外の添字、null へのメソッド呼び出しでは元の Java 例外経路を保つ。
- 配列自体は Wasm GC で管理する。`--lifetime-report` の `wasm_gc` に付く理由で格納方法を区別できる。オブジェクトの確保と GC 参照スロットは減る。値がほぼすべて null やキャッシュ済みで、Long や Double のように値が参照より大きい場合は使用量が増える可能性がある。

[ValueArrayProbe](../tests/fixtures/ValueArrayProbe.java) を `bash tests/compare-runtime.sh --value-array` で OpenJDK 8・11・17・21・25 と比較した。32要素の境界、上書き、消去、再確保、符号、NaN、負のゼロ、単独サロゲート、例外メッセージ、キャッシュ境界、別名と参照の公開を確認した。

[計測](../tests/measure-lowering.sh) は Java 25、CPU 固定、順序を交替した3組の中央値。4,096要素を条件付きで格納して逆順に集計する。整数はキャッシュ範囲外、1文字の文字列は文字を取り出す。測定値はこの入出力に限る。

| 計測名 | 1配列あたりの時間 | Wasm サイズ |
| --- | ---: | ---: |
| `integer-array` | 1,305 → 111 µs | 117,851 → 118,344 B |
| `character-array` | 1,642 → 147 µs | 117,030 → 117,524 B |

32要素の `fixed-integer-array` では、基本型配列への変換後に存在表だけをローカルへ移した。3組の中央値は 836 → 757 ns、Wasm は 118,325 → 118,226 B。元の参照配列からの差とは分けて測った。[格納方法の回帰テスト](../tests/check-value-arrays.sh) では、8型の格納方法、1文字の String、次節の enum、参照のまま残す条件を `--lifetime-report` で照合する。

### 手書きの比較版で確認した効果

OpenJDK 25.0.2 の `javac --release 17` で元の版と上記の値表現を使った版を作った。各メソッドを `javawc-cli compile --entry` で変換し、Binaryen 130 の `-O2` 後に実行した。要素数8通り、初期値12通りの各96入力で、元の版と比較版の結果がいずれも OpenJDK と一致した。初期値には整数の上下限、キャッシュ境界、和文、単独サロゲートを含めた。

| 4,096反復・初期値1,000での処理 | 現行版で実行した対象の確保命令 | 値表現を使った版 |
| --- | --- | --- |
| 各反復で整数を boxing し、1文字の文字列の長さ・ハッシュ・先頭文字と合わせて集計 | `Integer` 4,096個、文字配列4,096個。`String` 本体は `-O2` で既に消えていた | 対象の確保 **0回** |
| `Integer[]` の1/4、`String[]` の1/8を null のまま残し、格納後に逆順で集計 | 参照配列2個、`Integer` 3,072個、`String` 3,584個、文字配列3,584個。計 **10,242回** | 値配列2個、存在ビット列2個。計 **4回** |

計数用に最適化済み Wasm の対象ループへカウンターを挿入した。別途、8種類の boxing、キャッシュ内外の `==`、別名、明示的な `new`、null の unboxing、NaN・符号付きゼロ、文字列連結と `intern()` を含む現行版の41入力を OpenJDK と照合した。自動変換の導入時はこれらを回帰試験に使い、非公開の局所値、内部メソッド、長い配列の順に広げる。実アプリでの GC 回数、ピーク RSS、処理時間、AOT 後のサイズは未測定である。

## 42. enum 定数の同一性を保ち、配列と内部フィールドを小さな整数で表す

**最初の対象は、同じ enum 型の値を大量に保持する非公開の配列とする。** Java では、同じ定義ローダーの同じ列挙型で、各定数に対応するインスタンスは一つに決まる。代入のたびにオブジェクトが増えることはない。削減できるのは、各要素が持つ参照の幅と GC が調べる参照スロットの数である。JEP 401 のプレビュー仕様でも enum 宣言に `value` は指定できない。定数のインスタンスを保ったまま、第41節の配列の平坦化を応用する。[JLS 8.9](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.9) · [Value Objects の JLS 差分](https://download.java.net/java/early_access/jdk28/docs/specs/value-objects-jls.html)

### 定数の検索と一時配列の削減

**実装・比較済み。** [名前による検索](../src/wasm/bytecode/enums/name_index.rs) では、16定数以上のとき、全定数名の先頭から最大32コード単位について、同じグループに入る候補数の二乗和が最小になる位置を探す。最大グループが全体の半分以下なら、その位置の UTF-16 値で分岐する。最後に名前全体を照合して元の定数フィールドを返す。短すぎる入力は範囲外を読む前に不一致とする。名前に共通の位置がない場合や候補が偏る場合は順次比較を使う。

[名前・同一性の比較](../tests/fixtures/EnumNameIndexProbe.java) は `bash tests/compare-runtime.sh --enum-name-index` で Java 8・11・17・21・25 と一致した。Java 25 向けに名前から定数を引いて参照を比較する試験を CPU 固定で行った。2万反復を8回ずつ3起動、各起動の冒頭2回を除くと、1反復の中央値はアプリの64定数で3.15 → 2.02 µs、組み込みの `ChronoField` で322 → 301 ns。後者はばらつきが大きく、`ordinal()` も呼ぶ別の試験で速度差は確認できなかった。

[組み込み列挙型の一時配列](../src/wasm/bytecode/link/immediate.rs) は、`values().length` や範囲内の定数添字による1回の読み出しを、クラス初期化と定数の個数またはフィールドの読み出しに置き換える。`Month.values().length + Month.values()[11].ordinal()` の生成コードでは、2回の配列生成を省き、長さ12と12月の定数を直接使う。可変添字・範囲外の添字・配列を受け渡す経路は従来どおり処理する。[比較テスト](../tests/fixtures/EnumValuesProbe.java) は `bash tests/compare-runtime.sh --enum-values` で5世代と照合した。

**アプリ内の列挙型も実装・比較済み。** [専用の読み出し経路](../src/wasm/bytecode/link/enum_view.rs) は `javac` が生成する `values()` の本体が非公開の合成フィールドの取得、配列の複製、型検査、返却の4命令だけであることを確認する。同じ基本ブロックで直ちに長さか1要素を読む箇所だけ、配列を複製せずに参照する。添字は整数リテラルかローカルに限定し、元の範囲検査を残す。初期化中に元の配列が null の場合、スレッドが競合し得る場合、分割ビルド、動的クラス、外部へ配列を返す場合は元の複製処理を使う。

`--enum-values` で初期化中の再入、範囲外、配列の独立性、定数固有の override を5世代で照合した。Java 25 向けの64定数で長さと末尾の定数の序数を読む試験では2,000反復の1回あたりが22.4 → 4.0 µs。通常の参照配列をバイト配列に変える方式は以下の試作段階にある。

### 0 を null、1 以降を定数に割り当てる

`enum Stage { QUEUED, LIVE, DONE }` なら、内部では `null → 0`、`QUEUED → 1`、`LIVE → 2`、`DONE → 3` とする。新規配列のゼロ初期化で Java の初期値を表せる。定数が255個までは符号なし8ビット、256～65,535個は符号なし16ビット、それ以上は32ビットを使う。Wasm のローカルでは `i32`、格納時だけ要素の幅を縮める。まず定数と序数の対応を検証できた型に限る。[WasmGC 配列の格納型](../src/wasm/bytecode/arrays.rs)

| 操作 | 最終リンク時に生成できる処理 |
| --- | --- |
| `a == b`、`a == null`、`a == Stage.LIVE` | 同じ列挙型に限定できれば整数比較にする。異なる列挙型や別ローダーでは同じ序数が別の定数を指す。型が混在する経路では通常の参照比較を使う。 |
| `s.ordinal()`、`s.compareTo(t)`、`switch (s)` | 非 null のときだけ `ordinal()` を内部値から1引いた値にする。同じ列挙型の非 null 同士なら、現行の `compareTo` と同じ序数差を直接求められる。引数の評価順、null 例外、`case null`、網羅的 switch に未知の定数が来たときの挙動を保つ。[現行の enum 比較](../src/wasm/bytecode/enums.rs) |
| 公開 API、定数固有のメソッド、可変フィールド、反射、モニター | 実体が必要になった時点で、定義元の初期化済み定数フィールドから元の参照を取り出す。`LIVE` だけがメソッドを override する場合も、同じインスタンスへの更新、`getClass()` と `getDeclaringClass()` の違い、同一性ハッシュを保つ。[Enum API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Enum.html#getDeclaringClass()) |

定数表は列挙型の定義元で管理し、配列の復元のたびに `values()` を呼んでコピーを作る費用を避ける。変換は、配列そのものが外に出ず、すべての別名・書き込み・読み出しを追える場合から始める。`Object[]` として公開される配列や、別スレッドから観測される可変フィールドは初版では通常の参照で保持する。第10節の `values()` 走査や `switch` の分岐方法とは独立に適用できる。

### ✅ 実装済み。再代入のない enum 引数を1バイトの番号で格納する

[enum 配列の変換](../src/wasm/bytecode/lower/value_array/enums.rs) は、書き込む値が同じ型の再代入されない引数3個以内と明示的な null だけの場合に適用する。未設定・明示的な null を0、各引数を1～3で表す。番号から元の引数を直接選ぶので、引数自体が null の場合、複数の引数が同じ定数を指す場合、定数固有の実装を呼ぶ場合にも同じ参照が返る。序数の仮定や定数表の初期化は不要。動的なクラス解決が必要な配列、再代入、別名、他の値の書き込みは対象外。一般の enum 定数を序数で保持する配列とフィールドは引き続き別の候補とする。

[EnumArrayProbe](../tests/fixtures/EnumArrayProbe.java) は Java 8・11・17・21・25 と一致した。65,536要素の格納領域は4バイト参照なら256 KiB、1バイトの番号なら64 KiB で、要素内の GC 参照は0個。`enum-array` で4,096要素を格納して逆順に読み出す Java 25 の計測では、実行順を交替した3組の中央値が 948 → 396 µs、Wasm は 278,368 → 278,385 B。

### 現行の参照配列と1バイト表現の比較

上の3定数と null を順に格納し、逆順に比較・集計して最後の要素を Java の参照として別メソッドへ渡す例を作った。手書きの比較版では、格納時に `ordinal() + 1` または0を `byte[]` に入れ、読み出し時に `& 255` で符号を除いた。最後に元の定数へ戻し、`==`、定数固有の override、可変フィールドの更新、実行時クラスと宣言クラス、`valueOf(name())`・`values()` 経由の同一性を検査した。

| 65,536要素を格納した場合 | `Stage[]` | 1バイト表現 |
| --- | ---: | ---: |
| Wasmtime 51.0.1 での要素領域の計算値 | 256 KiB | 64 KiB |
| 対象配列内の GC 参照スロット | 65,536 | 0 |
| 比較プログラム全体の Wasm サイズ（Binaryen 130 `-O2` 後） | 22,465 B | 23,723 B |

OpenJDK 25.0.2 の `javac --release 17` で作った JAR を `javawc-cli compile --entry` で変換した。長さ0～65,536の10通りと初期値7通りの計70入力で、両版の結果が OpenJDK と一致した。別途、255定数を8ビット、256定数を16ビットで表し、未設定の要素と全定数の復元を各7入力で確認した。

要素幅は、生成 Wasm の `eqref` と `i8` に対して Wasmtime 51.0.1 の `byte_size_of_wasm_ty_in_gc_heap` が定める4 Bと1 Bを使った。ヘッダーを除く要素領域が **192 KiB** 減る一方、手書き版の Wasm は **1,258 B** 増えた。両版とも対象配列の確保は1回。初版では長い配列を優先し、次に多数のオブジェクトが持つ非公開フィールドで、アラインメント込みのサイズが縮む配置を試す。自動変換後の AOT サイズ、変換時間を含む走査性能、GC 停止時間、ピーク RSS は未測定である。

### 初期化・再リンク・永続化の条件

- **初期化時期を保つ。** `new Stage[n]` だけで `Stage` の初期化を始めない。定数フィールドを最初に読む位置で必要な初期化を行い、コンストラクターの副作用、再入中に見える null、初期化失敗を保つ。初期化が完了するまで定数番号への置換を避ける。[JLS 12.4](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.1)
- **番号の有効範囲を配備単位に限定する。** 定数の追加や並べ替えはバイナリ互換なので、最終リンクで実際の定義から名前と序数の対応を確定し、定義変更時は依存する AOT を作り直す。Java のシリアライズでは列挙型と定数名を使い、独自の永続化や通信にも内部番号を漏らさない。[JLS 13.4.26](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.4.26) · [Java オブジェクト直列化仕様 1.12](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/serial-arch.html#serialization-of-enum-constants)

## 43. 複数の SDK 呼び出しと分岐の展開を、事前コンパイル済みのランタイム関数に置き換える

**速度を優先する場合は、途中のオブジェクトや重複した検査まで省ける命令列から始める。アプリのサイズを優先する場合は、定数の数に比例してコードが増える分岐を狙う。** 標準 SDK は全てランタイムにある前提とし、個々の SDK 関数を呼ぶためにアプリが生成しているコードを削減対象にする。

ランタイムのビルド時に少数の型付き関数を AOT コンパイルし、アプリの最終リンク時に該当区間を直接 `call` へ変換する。アプリには引数の評価、固有の定数、処理の続きが残る。共通関数の本体はランタイムだけが持つ。実行時のバイトコード解釈、命令番号によるループ、呼び出しごとの引数配列は不要である。

### 実際の JAR に現れた候補

ASM 9.11.1 で標準 SDK 外の10個の JAR から `META-INF/` と `module-info.class` を除き、7,796クラス、コードを持つ74,780メソッドを走査した。表はラベルや行番号を除いた静的な出現数で、到達性・例外範囲・実行頻度を調べる前の候補数である。行同士に重複がある。

| バイトコード上の目印 | 箇所 | どこまでランタイムに任せるか |
| --- | ---: | --- |
| 同じローカルを読む `aload → Iterator.hasNext → ifeq → aload → Iterator.next → checkcast` | 1,994 | 次の1件の取得まで。直前が `ArrayList.iterator()` と保存の組は244か所。サブクラスの可能性は別途検査する。 |
| `new StringBuilder → dup → <init>() → 引数 → append(String) → 引数 → append(String) → toString` | 162 | 引数が参照ローカル・文字列定数・null の場合。両方がローカルの16か所から試す。 |
| `StringConcatFactory` の動的引数が String 1個で前後に固定文字列が付く | 1,121 | 前だけ554、後ろだけ296、両側271。定数を引数にした共通の連結関数を試す。既に1呼び出しに収まる箇所は追加の削減を計上しない。 |
| `new → dup → [ldc 文字列] → <init> → athrow` のうち `java.lang` の例外等 | 引数なし1,108、文字列554 | 例外の生成から送出まで。特に引数なしの `UnsupportedOperationException` が394、文字列付きの `IllegalArgumentException` が222。失敗時だけ呼び、例外は毎回新しく作る。 |
| `Map.get → checkcast`、`List.get → checkcast` | 776、315 | String へのキャストはそれぞれ238、41。既知の実装で検索と型検査をまとめる。null は通し、型不一致の例外位置を維持する。型検査を静的に消せる場合は第39節を優先する。[JVMS checkcast](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.checkcast) |
| `lookupswitch` が生成する比較・条件分岐列 | 696 | 8キー以上は142か所、計2,838キー。キーから分岐先番号を返す関数を共通化する。 |

対象は Guava 33.6.0-jre、picocli 4.7.7、ECJ 3.45.0、Jackson Databind と Core 各2.22.3、Spring Core 7.1.0、Commons IO 2.22.0、Commons Compress 1.28.0、H2 2.5.252、Maven Core 3.9.16。

### 1. StringBuilder を途中で外に出さない2項連結

`new StringBuilder().append(a).append(b).toString()` の両引数が評価済みの String なら、アプリは `local.get a → local.get b → call rt.joinSS` だけで結果を受け取れる。ランタイムで2項の長さを求め、結果の文字配列に直接書く。[既存の連結処理](../src/wasm/bytecode/concat.rs) を使い、4回の呼び出しをそのままランタイム内で実行する方式とも比較した。

| 16か所を含む試験用アプリ | 連結ごとの境界通過 | アプリ Wasm | アプリ AOT ファイル | ランタイム Wasm 増分 | 1反復 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 生成・初期化、append 2回、toString を個別に呼ぶ | 4 | 919 B | 18,400 B | 基準 | 304.21 ns |
| 同じ一連の処理を1関数にする | 1 | 662 B | 14,064 B | +49 B | 316.76 ns |
| 中間の builder を省き、2項連結を直接行う | 1 | 661 B | 14,064 B | +140 B | 156.62 ns |

個別の SDK 入口は全方式でランタイムに残した。直接連結ではアプリが258 B縮み、追加のランタイム関数まで含めると **118 B** 縮む。入力生成2回と結果のハッシュ集計は各方式に共通で、時間に含めた。null、空文字、日本語、補助文字を含む8種類の組み合わせを使い、32,768回の連結を1組とした。OpenJDK 25.0.2 と56組の集計値を照合した。

最初は結果の内容だけが使われる箇所に限る。`append(String)` の null は4文字の `"null"` とし、定数式以外の `+` に必要な新しい参照も保つ。結果の同一性が観測される場合、途中の builder が外へ渡る場合、任意の `Object.toString()` や副作用のある式が挟まる場合は元の順序を維持する。[StringBuilder.append](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/StringBuilder.html#append(java.lang.String)) · [JLS 15.18.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1)

**実装・比較済み。** [2項連結の判定](../src/wasm/bytecode/link/builder_join.rs)で、同一基本ブロックの引数なしコンストラクター、2回の `append(String)`、`toString()` を認識する。引数が参照ローカル・文字列リテラル・null の場合だけ、クラス初期化と引数の評価順を保って既存の [2項連結関数](../src/wasm/bytecode/concat.rs)を呼ぶ。この関数は現在の Wasm 内で共有する。[比較テスト](../tests/fixtures/BuilderJoinProbe.java)は Java 8・11・17・21・25 で一致した。文字列2個の連結とハッシュ取得を1万回繰り返した Java 25 向けの試験では、1反復の中央値が6.25 µs → 0.252 µs。並行変更を含む Wasm 全体は115,761 → 115,832 B で、単独の試験ではサイズ削減を確認できなかった。

### 2. ArrayList のイテレーターを1回進め、終了フラグと要素を同時に返す

`rt.step(it) → (eqref, i32)` は Wasm の複数戻り値を使う。アプリは `call step → i32.eqz → br_if 終了` とし、継続時にスタックに残った要素を元の `checkcast` とループ本体に渡す。終了は `(null, 0)`、実在する null 要素は `(null, 1)`。結果を運ぶオブジェクトは作らない。ループ本体からの `break` や例外に備え、次の反復を先読みしない。[Iterator の契約](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Iterator.html)

| 実装 | 16ループ分のアプリ Wasm | 同じアプリの AOT 関数本体の合計 | ランタイム Wasm 増分 | 1要素 |
| --- | ---: | ---: | ---: | ---: |
| hasNext と next を別々に呼ぶ | 666 B | 1,537 B | 基準 | 8.79 ns |
| ランタイム内で両関数を順に呼ぶ | 594 B | 1,207 B | +60 B | 9.80 ns |
| 具体型を確定し、型検査、位置と件数の読み出しを共有する | 594 B | 1,207 B | +186 B | 4.67 ns |

サイズはスタックに直接出力した呼び出し列の比較。16ループ版のアプリの AOT ファイル全体は14,072 Bから14,064 Bへの変化にとどまる。時間は1ループ版で4,096要素を256回走査し、リストの作成1回と各回のイテレーター生成を含めた。3件に1件が null で、要素の null 判定を順に集計した。キャストの費用は含まない。空を含む10種類の長さと4種類の反復数で OpenJDK と一致した。

**実装済み。** [変換処理](../src/wasm/bytecode/lower/iterator_step.rs) は `ArrayList.iterator()` の結果を保存し、同じローカルに対して `hasNext → ifeq → next` を行う列を認識する。途中への分岐、例外ハンドラー、分割モジュール、旧式のサブルーチンを含む場合は変換しない。型検証とリンクを済ませ、通常の仮想呼び出しと確認できた箇所だけを変換する。

[ランタイム側の専用 Wasm](../src/wasm/bytecode/collections/list/iterator/step.rs) は必要なときだけ対象 Java 版ごとにリンクし、既存の AOT キャッシュを利用する。組み込みイテレーターでは件数とカーソルを一度だけ読み、終了時には変更検査を省く。要素を取り出した場合はカーソルと `remove()` 用の位置を更新する。独自イテレーター、並行実行、変更検出、範囲外では状態を更新せず `(null, -1)` を返し、元の Java 呼び出しを行う。型変換は呼び出し側に残し、例外時にもカーソルが進んだ状態を保つ。

`bash tests/compare-runtime.sh --iterator-step` は専用関数の import を確認し、[空・null・途中変更・削除・独自の反復・例外後の再開](../tests/fixtures/IteratorStepProbe.java) を OpenJDK 8・11・17・21・25 と比較する。

**組み込み後の計測。** `tests/measure-lowering.sh` の `iterator-step` は4,096要素中3件に1件を null とし、走査ごとにイテレーターを生成する。Java 25 向けの生成結果を同じ開発版ランタイムで実行し、CPU を固定して順序を交替した3組の中央値で、1走査22.30 msから63.85 µsになった。ホストを経由する仮想呼び出しの費用を含む。上の手書き Wasm の比較とは条件が異なる。通常の呼び出しを残すのでアプリ Wasm は126,924 Bから127,033 Bに増えた。ここでは走査時間の短縮を採用理由とし、サイズの削減量には計上しない。

### 3. 大きな lookupswitch の比較列を定数表とランタイムの検索1回にする

**実装・比較済み。** 既定の飛び先と重複するキーを除き、512キー以上で [完全ハッシュ表](../src/wasm/bytecode/link/sparse_switch.rs) をビルド時に構築する。バケットが10件を超える、乗数の探索上限に達する、または整数配列の型がリンクされていない場合は比較木に戻す。検索後に元の32ビットキーを照合し、未登録キーは必ず既定の飛び先を返す。表は初回実行時に生成し、キー数 N に対して要素領域は `4 × (2N + ceil(N/2))` バイト。検索関数は現在の Wasm 内で共通化し、個々の検索でホストとの境界を越えない。

[比較テスト](../tests/fixtures/SparseSwitchProbe.java) は `bash tests/compare-runtime.sh --sparse-switch` で515キーのコードを生成し、Java 8・11・17・21・25 と照合した。Java 25 向けの別の測定では、疑似乱数で選んだ10万キーを各8回、各版2起動で実行し、冒頭2回を除いた中央値を比較した。未登録時の測定には32ビット全域からの入力を使った。41キーと160キーの試作では表の検索が遅くなったため、小規模な分岐への適用は見送った。

| キー数 | 登録済みの1回 | ほぼ全件未登録の1回 | 登録済み試験の Wasm | 初回以降の表の要素領域 |
| ---: | ---: | ---: | ---: | ---: |
| 512 | 91.1 → 20.4 ns | 90.2 → 16.9 ns | 165,330 → 158,022 B | 5,120 B |
| 1,024 | 153.8 → 27.8 ns | 196.4 → 16.9 ns | 215,357 → 200,483 B | 10,240 B |

比較木の末端4キーを `select` にまとめる試作も行った。41キー、160キーで Wasm はそれぞれ155 B、479 B 縮んだが、登録済みの検索が再測定でも遅くなったため採用しない。

**以下は独立したランタイムを用いた試作の記録。** 変更前の [lookup_switch](../src/wasm/bytecode/lower.rs) はキーごとに符号付き比較、条件分岐、飛び先番号を展開していた。アプリ固有のキーと飛び先番号を WasmGC の整数配列に置き、ランタイム関数が番号を返せば、アプリには元の制御移譲と各分岐の本体を残せる。文字列 switch のハッシュ衝突時の `equals` も残す。密な `tableswitch` は既存の `br_table` を使う。[JVMS lookupswitch](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.lookupswitch)

8キー以上の142か所について実際のキーと分岐先の対応を抽出した。同じ飛び先には同じ番号を与え、既定の飛び先を0とした。該当する6個の JAR ごとに判定部分だけを集めた試験モジュールを作り、同一の表は1回だけ格納した。**以下は判定部分の比較であり、JAR 全体の削減率には換算できない。**

| 判定方法 | アプリ Wasm 合計 | アプリ AOT ファイル合計 | 表のヒープ要素領域 | 独立したランタイム関数の Wasm |
| --- | ---: | ---: | ---: | ---: |
| 現行の比較木を再現 | 42,076 B | 194,776 B | 0 B | なし |
| 整列したキーと番号の組を二分探索 | 23,682 B | 157,120 B | 20,456 B | 122 B |
| ビルド時に完全ハッシュを構築 | 28,819 B | 162,464 B | 25,668 B | 132 B |

検索関数だけを独立の core にした今回の AOT ファイルは、どちらも13,656 Bだった。完全ハッシュ版を6個の試験モジュールで共有すると、アプリ側の削減は32,312 B、検索関数の AOT ファイルを1個加えた配備量の削減は **18,656 B** になる。表のヒープ消費はこのファイルサイズに含まれない。

完全ハッシュ版はキー数を N として約 N/2 個のバケットに分け、件数の多い順に、全キーを未使用のスロットへ割り当てられる乗数をビルド時に選ぶ。表はバケットごとの乗数と N 組のキー・番号で構成する。実行時は乗数を読み、候補スロットの**元のキーを必ず比較**し、未知の入力は既定の飛び先に送る。構築回数に上限を設け、失敗時は比較木を残す。全キー、その前後、0、符号付き32ビットの両端から重複を除いた計6,549件を各方式で照合した。

| 最大の表で1件を判定する時間 | 比較木 | 二分探索 | 完全ハッシュ |
| --- | ---: | ---: | ---: |
| ECJ 318キー、登録済みキーから疑似ランダムに選択 | 20.71 ns | 36.07 ns | 3.93 ns |
| 同、32ビット全域から生成しほぼ全て不一致 | 6.01 ns | 18.13 ns | 3.69 ns |
| H2 160キー、登録済みキーから疑似ランダムに選択 | 17.44 ns | 31.46 ns | 3.97 ns |
| 同、32ビット全域から生成しほぼ全て不一致 | 4.23 ns | 14.27 ns | 3.74 ns |

1組262,144回で入力生成も含めた。登録済みキーが一様に選ばれる試験は、特定の分岐に偏る実アプリで再検証する。完全ハッシュで AOT ファイルが縮んだのは ECJ と H2 の2個で、他の4個は増えた。表は起動時にデータセグメントから1回生成するため、常駐ヒープも増える。大きな表では完全ハッシュ、低頻度でサイズを重視する場合は二分探索を比較し、小規模な分岐には比較木を残す。8キーは調査の抽出条件である。

### 導入と採否の判定

1. 最終リンクで到達不能なコードを除き、型・別名・null 解析と直接呼び出し化を先に行う。残った命令列を所有クラス、メソッド記述子、スタック上の値の由来、分岐先まで含めて照合する。単独の命令を消せる場合は、共通関数呼び出しを増やさない。
2. 中間地点への外部からの分岐、異なる例外ハンドラー、未初期化参照の流出、クラス初期化順の変化があれば見送る。捕捉先と元のバイトコード位置を復元し、共通関数を Java のスタックトレースに露出させない。ランタイムの ABI と対象関数の有無をリンク時に確認する。
3. 到達した箇所数、変換できた数、除外理由、削減した呼び出し・確保、追加の import・型・データ・例外位置表を出力する。配備全体では各アプリの削減量の合計から、ランタイムに一度追加した分を引く。アプリごとの表、GC ルート、初期化時間は別に数える。実際の WAR で動作、AOT サイズ、起動、定常時間、ピーク RSS を測って既定の有効範囲を決める。

**✅ 2 項連結関数の独立配備を計測済み** [比較スクリプト](../tests/measure-builder-runtime.sh) で Java 25 向けの自動変換後の命令列を取り出し、[Wasmtime の比較プログラム](../examples/measure_join.rs) で 2 モジュールを個別にコンパイルした。両条件でハッシュ計算と Java 例外タグは共有し、連結を移した条件でのみランタイムに `null` の文字列化を加えた。アプリ固有の定数は各アプリに残す。パッケージ登録は両条件で空処理とした。同じランタイムに 2 つのインスタンスを接続し、各 6 入力の結果が OpenJDK と一致した。

| 配備先 | Wasm (B) | Wasmtime 51.0.1 の AOT (B) |
| --- | ---: | ---: |
| アプリ 1 個 | 9,504 → 9,321 | 52,880 → 48,736 |
| 測定用の共有ランタイム | 7,336 → 7,599 | 29,640 → 34,408 |

この構成では AOT の合計がアプリ 1 個で 624 B 増え、同程度のアプリ 2 個で 3,520 B 減る。標準ランタイム全体では既存の型と関数、コード配置、ページ境界が異なるため、この差をそのまま採用判断に使わない。独立配備は実験に限定し、通常のコンパイルは従来どおり単一の Wasm を出力する。

<a id="scope-aot"></a>

試作は x86-64 Linux、Wasmtime 51.0.1 の copying GC で、ランタイムとアプリを別の Wasm core として AOT コンパイルし、同じヒープにリンクした。文字列と反復では javawc が生成した SDK 処理をランタイム側に取り出し、呼び出し側と反復の専用関数を手書きした。計測時はパッケージ名の登録を空処理にした。Binaryen 130 の `-O2` を使用し、反復の呼び出し側は複数戻り値を直接消費するため最終命令列をそのまま符号化した。各比較は同一 CPU に固定して実行順を入れ替え、5回の予熱後15回の中央値を取った。AOT ファイルには配置のための余白が含まれる。

### 第43節の自動変換を含む配備全体の AOT 容量

[計測手順](../tests/measure-shared-aot.sh) は Linux x86-64、OpenJDK 25、Wasmtime 51.0.1、copying GC で実行した。[比較アプリ](../tests/fixtures/SharedRuntimeSizeProbe.java) は標準ストリームの共有、隠しクラスの定義、反射呼び出し、ロケール変更を含む。Java 17 向けに作った同じ JAR を Java 25 向けに変換した。[テスト用の変換制御](../src/wasm/bytecode/measure_aot.rs) で3種類の変換の適用数を確認し、全有効の Wasm が通常の CLI の出力とバイト単位で一致することを確認した。各行で空の AOT キャッシュを用い、5通りとも標準出力が OpenJDK と一致した。

| 自動変換（各1か所） | アプリ Wasm (B) | 本体 AOT (B) | 追加モジュール AOT (B) | AOT 合計 (B) | 基準との差 (B) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 3種類とも無効 | 3,447,649 | 21,114,656 | 84,653,064 | 105,767,720 | 0 |
| 2項連結のみ | 3,447,569 | 21,114,656 | 84,653,064 | 105,767,720 | 0 |
| ArrayList の反復のみ | 3,447,761 | 21,114,888 | 84,690,168 | 105,805,056 | +37,336 |
| 疎な switch のみ | 3,441,124 | 21,083,104 | 84,653,064 | 105,736,168 | −31,552 |
| 3種類とも有効 | 3,441,156 | 21,083,328 | 84,690,168 | 105,773,496 | +5,776 |

全条件に共通するキャッシュキーは追加モジュール5個。反復の専用モジュールは単体で37,104 B、うち `.text` は4,096 B。同じ専用モジュールのキャッシュを共有できる次の配備でこの分は重複計上しない。2項連結だけでは関数本体の機械語が851 B縮み、配置の余白が同じだけ増えた。全有効では `.text` が28,672 B縮んでもファイル合計は増えた。比較対象は実行で到達した全モジュールのキャッシュであり、未使用の SDK 全体やホスト CLI の実行ファイル、実行時ヒープは含まない。

[ELF の集計](../tests/measure-shared-aot.py) では全有効の7個の `.text` 合計は70,606,848 B。うち Wasm 関数の本体68,409,085 B、呼び出し規約の変換315,030 B、起動843,888 B、その他の関数2,580 B、残りの余白等1,036,265 B。追加モジュール間で同じ種類・長さ・SHA-256 の機械語がある場合に、同一モジュール内で最も多い出現数を残して重複分を数えた。Wasm 関数161,594 B、呼び出し規約の変換104,419 B、起動139 B、その他1,736 B。配置によるアドレスの違いも別物と数え、バイト列の一致だけでは型や参照先の同一性を保証しない。

[Wasm 関数本体の照合](../src/runtime_cli/archive/compilation/measure_aot.rs) では、全有効時に追加された6モジュールについて、ローカル変数宣言を含む関数本体の SHA-256 を比較した。各関数の機械語の長さは Wasmtime の `Module::functions()` から取得した。表は同じ関数の出現分をすべて含む。モジュール内の型番号、グローバル変数番号、関数番号は書き換えていない。

| 同じ本体がある追加モジュール数 | アプリ本体にも出現 | 延べ関数数 | Wasm 本体 (B) | AOT 本体 (B) |
| --- | --- | ---: | ---: | ---: |
| 1 | なし | 29,469 | 6,062,367 | 53,589,143 |
| 1 | あり | 20 | 237 | 4,140 |
| 2〜5 | なし | 2,699 | 49,888 | 737,831 |
| 2〜5 | あり | 16,177 | 43,501 | 274,002 |
| 合計 | | 48,365 | 6,155,993 | 54,605,116 |

複数の追加モジュールに出現した関数は延べ18,876件で、対応する機械語は1,011,833 B（追加モジュールの関数本体の約1.85%）。この結果だけを根拠に、独立配備する関数の範囲は広げない。実行時間や他の WAR での利用頻度は別に評価する。

## 44. シリアライズとデシリアライズで連続するデータを SIMD 処理する

**最初に試すのは、入出力バッファが既にリニアメモリにある場合の修正 UTF-8 とプリミティブ配列である。** WasmGC の配列同士を変換するときは、まず読み書きをまとめたスカラー版を使う。共通の変換関数はランタイムにだけ置き、アプリはバッファの範囲と要素数を渡す。第43節と同じく、アプリ側に SIMD 版とスカラー版を複製せず、配備先に合うランタイムを AOT 時に選ぶ。

### 文字列は ASCII と3バイトが連続する区間を分けて扱う

Java のオブジェクト直列化は修正 UTF-8 を使う。U+0000 は2バイト、補助文字は UTF-16 のサロゲートごとに3バイトずつ書く。長さは符号化後のバイト数で、65,535までと65,536以上でタグと長さ欄の幅が変わる。[Java オブジェクト直列化仕様 §6](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/protocol.html)

- **書き込み。** WasmGC の `char[]` から8コード単位を読み、全てが U+0001〜U+007F なら8バイトに縮める。全てが U+0800 以上なら、各コード単位の上位4ビットと残りの6ビットずつを分離し、接頭ビットを付けて `i8x16.shuffle` で24バイトに並べる。残りは元の変換を使う。
- **読み込み。** 8バイトの ASCII、または24バイトの先頭・継続バイトの並びを検査してから、8コード単位をまとめて復元する。幅が混ざった場合や検査に失敗した場合は、未消費の先頭から通常のデコーダーに渡す。残りの入力・出力容量を先に確認し、バッファ境界をまたぐ文字の続きを保持する。
- **長さの計算と確保を実装・比較済み。** [ObjectOutputStream](../src/wasm/bytecode/resource/object_output/graph/text.rs) と [DataOutputStream](../src/wasm/bytecode/resource/data_output/utf.rs) は修正 UTF-8 のバイト数計算を共有する。短いオブジェクト文字列は計算結果をそのまま使い、内部の DataOutputStream のバッファを再利用して長さと本体を一度に渡す。[読み込み](../src/wasm/bytecode/resource/object_input/graph/wire_values/utf.rs) は1文字ごとの StringBuilder 呼び出しを省き、復号した UTF-16 を専用配列に書く。初回確保は最大1,024要素。検査済みの文字数に応じて拡張し、ぴったり埋まればその配列を文字列に渡す。

`bash tests/compare-runtime.sh --serialized-text` で [境界・同一参照・不正入力](../tests/fixtures/SerializedTextProbe.java) を OpenJDK 8・11・17・21・25 と照合した。65,535／65,536バイト、分割された3バイト文字、単独サロゲート、負の長さ、長さが Long.MAX_VALUE の途中 EOF、例外後の残りバイト数を含む。

開発ビルドで16,384文字をメモリ上で直列化・復号した。英字の書き込みは146 µs前後でほぼ変わらず、漢字は193 → 110 µs。読み込みは英字29.3 → 0.28 ms、漢字29.5 → 0.49 ms。新旧の Wasm を同じランタイムで順番を入れ替えて2回、各8組の先頭2組を除いた中央値。並行変更も含む試験用 Wasm は書き込みで8,633 B、読み込みで9,209 B 増えた。以下はこの変更とは独立した SIMD の試作値である。

| 16,384 UTF-16 コード単位の入力 | 書き込みの速度比 | 読み込みの速度比 |
| --- | ---: | ---: |
| ASCII 英字の繰り返し | 1.89〜2.00倍 | 1.72〜1.75倍 |
| 漢字だけの繰り返し | 2.90〜3.07倍 | 4.02倍 |
| 絵文字の繰り返し | 2.91〜3.13倍 | 3.93〜4.03倍 |
| 数字や時刻を含む日本語の注文案内文の繰り返し | 1.22〜1.30倍 | 2.00〜2.01倍 |
| 英字と漢字を1文字ずつ交互に配置 | 1.36〜1.38倍 | 1.00〜1.03倍 |
| 2バイトの文字 `éπ` の繰り返し | 1.14〜1.15倍 | 0.97倍 |

速度比はスカラー版の時間を SIMD 併用版の時間で割った値。文字列は WasmGC の `char[]`、符号化済みバイト列はリニアメモリに置いた。英字と漢字を交互に書くとき、毎回8文字の検査をやり直す版は約19 µsから約63 µsに悪化した。表の試作では、スカラー処理が書き込みで8回、読み込みで16回連続したら、残りをスカラー処理に切り替えた。この回数は仮設定とし、実装時は入力チャンクごとの再判定も比較する。

### int[] はバイト列をどこに置くかで結果が変わる

**一括変換を実装・比較済み。** [配列出力](../src/wasm/bytecode/resource/object_output/graph/array.rs) と [配列入力](../src/wasm/bytecode/resource/object_input/graph/array_values.rs) は `byte[]` の直接コピーを維持する。残りの7種類のプリミティブ配列では、[共通の判定](../src/wasm/bytecode/resource/serialization/array_block.rs) を通ると [Rust ランタイム](../src/runtime_cli/archive/array_wire.rs) に最大1,024 B ずつ渡す。出力時はビッグエンディアンに変換し、NaN を Java の標準表現にそろえる。入力時は浮動小数点のビット列をそのまま復元する。

適用条件は、スレッド切り替えがなく、データ部が1,024 B以上、接続先が厳密に `ByteArrayOutputStream` または `ByteArrayInputStream` であること。入力が不足する場合は途中まで書き込んだ配列が従来どおり残るよう、要素単位の読み取りを選ぶ。配列長、フィルター判定、ハンドル登録、ストリームのバイト数更新は従来の経路を共有する。WasmGC 配列をリニアメモリへ一時コピーして SIMD 命令を使う案は、下表の結果から見送った。

`bash tests/compare-runtime.sh --serialized-array-blocks` で [配列の比較](../tests/fixtures/SerializedArrayBlocksProbe.java) を OpenJDK 8・11・17・21・25 と実施。生成した Wasm に両方向の import があること、出力長とハッシュ、読み戻した要素、同一参照、独自ストリーム、途中 EOF を確認した。Java 25 の `--object-filter` も5件一致した。16,384要素の `int[]` で、開発ビルドの書き込みは **95.1 → 1.20 ms**、読み込みは **118 → 2.03 ms**。同じランタイムで各版を2回、各8組の先頭2組を除いた中央値。並行変更を含む試験用 Wasm は2,500,649 → 2,519,304 B。以下は変換部分だけを対象にした以前の試作値である。

| 16,384要素、データ部分64 KiB | 書き込みの速度比 | 読み込みの速度比 | 判断 |
| --- | ---: | ---: | --- |
| `int[]` と `byte[]` が両方とも WasmGC 配列 | 0.83倍 | 0.92〜0.93倍 | 一括スカラー処理を優先 |
| `int[]` が WasmGC 配列、バイト列がリニアメモリ | 1.45倍 | 2.06〜2.16倍 | 既に連続バッファがある経路を優先 |
| 両方がリニアメモリ | 4.00〜5.13倍 | 3.83〜3.88倍 | 直接バッファ等でこの配置が成立するときの参考値 |

比較対象も4要素ずつ処理するスカラー版である。WasmGC 配列にはリニアメモリ用の `v128.load/store` を直接使えず、個々の要素をベクトルに出し入れする費用がかかる。両方が GC 配列のケースで一時リニアメモリへのコピーを含めると、書き込みは一括スカラーの27.0 µsに対して28.6 µs、読み込みは29.7 µsに対して29.1 µsだった。この経路に SIMD 専用の作業バッファを追加する利点は小さい。

### 適用条件と検証

1. **形式と観測順を保つ。** ビルド時に既知のクラスについて、直列化順で連続する固定幅フィールドの区間を求める。参照、クラス記述、ハンドル登録、循環、`reset`、カスタムフックをまたいでまとめない。配列長、バイト数のオーバーフロー、[ObjectInputFilter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/ObjectInputFilter.html) の判定を維持する。独自ストリームで読み取り量、例外位置、書き込み単位が変わる場合は元の経路を残す。
2. **他の形式へ広げる。** `short[]`・`char[]` は8要素、`long[]` は2要素ずつ試す。`float[]`・`double[]` の出力では NaN を Java の規則どおりに変換してから並べ替える。JSON は第37節の sonic-rs で UTF-8 の引用符・バックスラッシュ・制御文字の検出とエスケープを比較する。修正 UTF-8 の規則は JSON に流用しない。
3. **試作の範囲。** x86-64 Linux、Wasmtime 51.0.1、copying GC。手書きの変換関数を持つランタイムと、範囲ごとに呼ぶアプリを別々の Wasm core として AOT コンパイルした。CPU を固定し順番を交替して予熱5回、計測15回の中央値を2組比較した。文字列は1回64件、64 KiB 配列は1回64件。OpenJDK 25.0.2 の `ObjectOutputStream` から取り出したデータ部分と元の値を双方向に照合した。文字列109件には全 UTF-16 コード単位、単独サロゲート、長さ境界を含め、整数配列24件には空配列、4の倍数前後、最小値・最大値を含めた。
4. **本実装で再測定するもの。** 上の数値は確保済みバッファ間の変換時間である。長さ計算、ヘッダー処理、オブジェクト生成、ストリーム I/O、GC を含む `writeObject/readObject` 全体を、現行版、一括スカラー版、SIMD 併用版で比較する。[配列の互換性試験](../tests/fixtures/ObjectStreamArraysProbe.java) に加え、不正な修正 UTF-8、途中 EOF、分割入力、フィルター拒否の後の例外と消費位置も確認する。

## 45. Java の文字属性検索、文字境界、正規化を高速化する

**文字属性は対象 JDK のデータから索引を生成し、ランタイムで共有する。** Java の各リリースで文字の分類や境界規則が異なるため、表の内容は JDK ごとに維持する。アプリの最終リンクで対象リリースの入口を選び、各アプリの Wasm に ICU4X や表を埋め込まない。[ICU4X の CodePointTrie 設計](https://github.com/unicode-org/icu4x/blob/main/documents/design/properties_code_point_trie.md) · [Java のリリースと Unicode 版](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Character.html)

### 1. Character の範囲検索を置き換える

**✅ 実装・比較済み** [ビルド時の生成処理](../build/character_data.rs) は Java 8・11・17・21・25 の範囲表から属性ビットと数値の組を545種類にまとめ、16コードポイント単位のブロックと1,024コードポイント単位のページを作る。同じ内容のブロックやページはリリース間でも共有する。[実行時の検索](../src/java/identifier.rs) はリリースごとの索引からページ、ブロック、属性の順に配列を引く。追加のライブラリや実行時の索引構築は不要。

5リリース合計で範囲表332,748 Bを索引と属性辞書72,808 Bに置き換えた。全コードポイントで元の属性ビットと数値に一致した。OpenJDK 21・25 では識別子判定、文字種、方向性、数値、36進の数字など19属性を全コードポイントで直接比較し、一致を確認した。[比較用アプリ](../tests/fixtures/CharacterPropertiesProbe.java) の Wasm も両リリースで変更前とバイト単位で一致した。

**ICU4X を使った試作との比較**　旧実装はコードポイント範囲の開始位置を二分探索していた。JDK 25 用の6,118区間では両者の組が542種類しかない。ビルド時に各組へ16ビットの番号を割り当て、`icu_collections` の `CodePointTrieBuilder` でコードポイントから番号を引ける表を作った。実行時は `get32` と番号による辞書参照を行う。サロゲートの値も検索できるよう、Rust の `char` への変換を挟まない。

| ランタイムに格納するもの | 旧範囲表 | ICU4X Fast | ICU4X Small |
| --- | ---: | ---: | ---: |
| JDK 25 の文字属性データ | 73,416 B | 45,548 B | 36,368 B |
| JDK 8・11・17・21・25 の文字属性データ合計 | 332,748 B | 212,572 B | 166,056 B |
| JDK 25 専用の属性検索関数を含む試作 Wasm | 91,048 B | 65,105 B | 55,144 B |
| 同じ試作の Wasmtime AOT ファイル | 134,304 B | 114,352 B | 97,656 B |

データ量にはシリアライズした trie と属性辞書を含む。5リリースの全コードポイントで辞書から復元した属性ビットと数値が元の表に一致した。JDK 25 は `Character.getType(int)` も OpenJDK 25.0.2 の全1,114,112コードポイントと照合した。対照として `icu_properties` 2.4.0 付属の Unicode 18.0 の `GeneralCategory` を Java の定数番号に変換して直接使うと、17,811件が異なった。うち17,810件は JDK 25 では未割り当てで、U+0295 は分類自体が異なった。

### 2. 1文字ごとのホスト呼び出しを減らす

現行の[バイトコード変換](../src/wasm/bytecode/language.rs) が生成した `Character.getType` の呼び出しを含む同一の Java アプリを使い、`character-property` の接続先だけを差し替えた。漢字を含む U+4E00 付近の連続128コードポイントを繰り返し、戻り値を集計した。

| 1文字の処理時間 | 旧範囲検索 | ICU4X Fast | ICU4X Small |
| --- | ---: | ---: | ---: |
| Rust ホスト関数に接続 | 34.7〜35.0 ns | 18.7〜19.4 ns | 20.5〜20.6 ns |
| 別の AOT 済みランタイム Wasm に接続 | 15.9〜16.0 ns | 3.7〜3.8 ns | 5.9〜6.0 ns |

検索方法だけを変えた効果は同じ行で比較する。Wasm 間の直接呼び出しに変える効果も大きい。アプリは全方式で5,486 Bのまま。Rust ホストでの表の置き換えは完了した。

**反復回数が多いループに限定して実装。** [ループの判定](../src/wasm/bytecode/lower/character_loop.rs) は定数で初期化した int を定数の上限未満まで1ずつ進め、推定反復回数が65,536以上で途中に分岐やカウンターの上書きがない場合を選ぶ。Java の検証・リンク後に組み込みの `Character` へ直接解決できた呼び出しだけを変換する。回数は費用の見積もりにだけ使い、引数の評価、クラス初期化、例外、ループの制御は維持する。短いループ、動的な上限、ループ外は従来の Rust 経路。ASCII 判定付きの `isDigit` と基数付きの `digit` は対象外。

[専用ランタイム Wasm](../src/java/identifier/loop_table.rs) は対象 Java 版の索引と既存の共有データを使い、文字種、方向性、数値、文字属性の計15種類を処理する。該当する import があるときだけロードし、同じリンカーと Java 版で共有する。追加の Wasm は64,311 B、リニアメモリは1ページ（64 KiB）。アプリの Wasm に索引は入らない。Java 8・11・17・21・25 の各版で全コードポイントと範囲外の値を元の範囲表と照合し、15属性が一致した。`bash tests/compare-runtime.sh --character-loop` は[長いループ](../tests/fixtures/CharacterLoopProbe.java)と[適用外の例](../tests/fixtures/CharacterShortLoopProbe.java)を含む計15件で OpenJDK と出力が一致し、import の有無も確認した。

`tests/measure-lowering.sh` の `character-loop` は U+4E00 から128文字を繰り返す。Java 25 向けのアプリを同じ開発版ランタイムで実行し、実行順を交替した3組の中央値で `getType` 65,536回が23.31 msから0.33 msになった。別途、0～65,535の走査を1回行う CLI の起動から終了までを比較した。AOT キャッシュ使用時は14回の中央値が138.7 msから128.2 ms、`--no-aot-cache` は6回の中央値が808.3 msから830.1 ms。AOT を再利用する配備を前提に採用する。キャッシュなしの単発起動、Rust の release ビルドでは同じ改善を保証しない。比較用コンパイラには他の SDK の差分もあるため、専用処理だけの起動費用は切り分けていない。

### 3. BreakIterator と Collator の内部処理に適用する

**✅ 実装・比較済み** [照合表の読み込みと検索](../src/java/collation/data.rs) は ZIP の展開結果をバッファー経由で順に読み、全体の一時コピーを省く。Latin-1 は引き続き直接参照する。それ以外は64コードポイントごとに登録位置をビットで記録し、対象より前のビット数から照合値の格納位置を求める。Java 8・11・17・21・25 の全表で登録数と各照合値が変更前と一致した。

Java 25 の Latin-1 以外の照合値341,930件について、旧ハッシュ表の格納容量にキーと値の合計サイズを掛けた値は4,300,800 B、新しい索引・ビットマップ・照合値の配列容量の合計は2,663,188 Bだった。64ビット環境での比較で、ハッシュ表の制御情報やアロケーターの管理領域は含まない。

**✅ 実装・比較済み** [Collator.compare](../src/java/collation.rs) は正規化後の照合要素を順に生成し、一次ウェイトで順序が確定した時点で打ち切る。照合キーの生成にも同じ処理を使い、照合要素全体を保持する中間配列を省いた。[ランタイム](../src/runtime_cli/archive/collator.rs) は `CollationKey.toByteArray()` の結果をビッグエンディアンで一括転送し、ディレクトリ一覧のソートではファイル名の UTF-16 変換バッファーを再利用する。[11ロケールの照合](../tests/fixtures/CollatorProbe.java) と[ディレクトリ一覧](../tests/fixtures/ManifestDirectoryResourcesProbe.java) の出力が OpenJDK 21・25 と一致した。

| Rust 側で測定した処理 | 現行 | 試作 |
| --- | ---: | ---: |
| 日本語1,536 UTF-16 コード単位の書記素境界を列挙 | 56.4〜59.6 µs | Fast 6.5〜7.7 µs、Small 10.5〜14.2 µs |
| 絵文字・結合文字を含む1,664コード単位の境界を列挙 | 23.0〜27.8 µs | Fast 4.8〜4.9 µs、Small 4.9〜5.3 µs |
| 同じ日本語1,536コード単位を NFD に正規化 | 9.1〜10.9 µs | 2.5〜2.6 µs |

**✅ 単語・改行・文の境界規則を共有。** [ビルド時の生成処理](../build/break_rules.rs) は Java 8・11・17・21・25 の標準規則、タイ語の単語・改行規則、Java 8・11・17 の文字境界規則を合わせた28表から、共通の状態遷移表を6種類にまとめる。[ランタイム](../src/runtime_cli/archive/break_iterator/rules.rs) は補助文字を含む文字分類を多段索引から取得する。StringCharacterIterator の逆方向の移動は事前に記録した位置を使い、[独自イテレーター](#scope-boundaries)では逆方向の状態遷移表を使って再走査する。タイ語辞書は別に保持する。

元の28ファイル計487,149 Bに対し、生成後の索引・状態遷移・判定フラグ・チェックサムの合計は114,526 B（逆方向の6表で1,694 B増）。コードやポインター、タイ語辞書、Java 21・25 の書記素表は集計に含めない。OpenJDK 21・25 で [BreakIteratorProbe](../tests/fixtures/BreakIteratorProbe.java) と、単語の境界を語末シグマの判定に使う [StringCaseProbe](../tests/fixtures/StringCaseProbe.java) の出力が一致した。

Java 25 向けの同一 Wasm で「𠮷𩸽😀𐐀. 」を256回連結し、`setText` と `next(4)` を300回繰り返した。デバッグビルドで変更前後を交互に3回計測した中央値は、単語で103.8 msから54.4 ms、改行で59.1 msから30.1 ms、文で72.1 msから29.1 msになった。

**✅ タイ語の単語・改行判定で境界位置のコピーを削減。** [タイ語辞書による分割処理](../src/runtime_cli/archive/break_iterator/dictionary.rs) は境界を結果配列へ直接書き込む。最も先まで読めた時点で配列の長さを記録し、別の分割を試すときに取り消した境界だけを退避する。候補と除外位置の作業領域は同じテキストの次のタイ語区間で再利用する。Java 8・11・17・21・25 の規則で計20,000入力、辞書を使う136,837区間の境界位置が変更前と一致した。[BreakIteratorProbe](../tests/fixtures/BreakIteratorProbe.java) とタイ語の長文・記号混在の追加比較で OpenJDK 21・25 の結果とも一致した。

「ภาษาไทยยินดีต้อนรับ」を4,096回連結した77,824文字を対象に、Java 25 向けの同一 Wasm で `setText` と `next(4096)` を3回繰り返した。デバッグビルドで変更前後を交互に3回計測した中央値は、単語で66.7 msから21.3 ms、改行で64.4 msから23.2 msになった。別途、同じ入力を Rust の単語分割処理に1回渡し、出力配列を含むアロケーターへの累計要求量を測定すると、1,075,249,104 Bから1,572,808 Bに減った。

**✅ タイ語の境界計算でピーク使用量を半減**　同じ77,824文字の入力と Java 25 の表を使い、64ビット Linux で Rust の `Boundaries::new` 実行中にヒープ上で同時に確保されたバイト数を計測した。GlobalAlloc で割り当て・解放と再割り当ての差分を追跡し、事前に確保した入力、静的辞書、Wasm のメモリは除外した。単語・改行とも各3回、変更前は786,432 B、辞書の候補位置のみ32ビットにした試作では524,288 B、[結果の境界位置](../src/runtime_cli/archive/break_iterator.rs)も Java の int 幅に揃えた実装では393,216 B。出力の境界数は16,385、処理後の保持量は65,540 Bで変わらない。[比較テスト](../tests/fixtures/BreakIteratorProbe.java)では部分範囲にタイ語を64回連結し、境界数、全境界のハッシュ、終端から戻った位置を照合した。

**✅ 書記素の境界判定を実装・比較済み。** [生成処理](../build/character_data.rs) は Java 11・17・21・25 の書記素属性を16コードポイント単位にまとめ、内容の一致するブロックと上位の索引をリリース間で共有する。各版の境界規則は独立して保持する。規則と属性表の合計は46,240 Bから30,956 Bに減った。全4版の全コードポイントで元の属性と一致し、境界規則もバイト単位で一致した。

[文字境界の列挙](../src/runtime_cli/archive/break_iterator.rs) は Java 21・25 で次の書記素の先頭を先読みしたとき、その属性と UTF-16 の幅を次の判定で再利用する。正規表現の `\X` も[同じ索引](../src/runtime_cli/archive/break_iterator/grapheme.rs) を使うが、検索位置が飛ぶ場合に備えて毎回指定位置から読み始める。[BreakIteratorProbe](../tests/fixtures/BreakIteratorProbe.java) と [RegexProbe](../tests/fixtures/RegexProbe.java) の `grapheme` 引数付きの出力が OpenJDK 21・25 と一致した。

Java 25 向けの同一 Wasm で、各入力を256回連結した文字列に対して `BreakIterator.setText` と `next(4)` を300回実行した。デバッグビルドで変更前後を交互に3回測った中央値を示す。

| 入力 | 変更前 | 変更後 |
| --- | ---: | ---: |
| 日本語の文字境界 | 164.2 ms | 36.0 ms |
| 結合文字・国旗・絵文字の連結 | 109.5 ms | 34.8 ms |
| デーヴァナーガリーの結合とアクセント付き文字 | 96.1 ms | 23.7 ms |

- **文字境界の ICU4X 試作。** [Grapheme::flags](../src/runtime_cli/archive/break_iterator/grapheme.rs) の範囲検索だけを ICU4X に変更した。JDK 21・25 の元の表と全コードポイントでフラグを照合し、JDK 25 の日本語、結合文字、絵文字、インド系文字、単独サロゲート等8入力で OpenJDK と境界位置が一致した。JDK 25 の規則と表は12,305 Bから Fast 17,320 B、Small 13,375 Bに増える。単語・改行・文の規則やタイ語辞書は独立して扱う。[BreakIterator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/BreakIterator.html)
- **照合前の正規化。** [Collator](../src/runtime_cli/archive/collator.rs)、[URI](../src/runtime_cli/archive/uri.rs)、[X.500 の名前処理](../src/runtime_cli/archive/crypto/trust/principal.rs) は既に `icu_normalizer` を使う。照合時の NFD・NFKD で `utf16_iter` を有効にし、サロゲートを含まない区間に `normalize_utf16` を使うと、変換不要の入力を借用して返せる。単独サロゲートは ICU4X へそのまま渡すと U+FFFD に変わるため、試作ではサロゲートを含む入力を元の処理に戻した。正規化を行わない設定には影響しない。照合順序、強度、`CollationKey` のバイト列は既存の JDK 別実装を維持する。[Collator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/Collator.html)

### 4. 数値・日付書式は互換性と実測を採用条件にする

OpenJDK 25.0.2 の `NumberFormat.getIntegerInstance` で16ロケール、各13個の整数を照合した。[現行の整数書式](../src/runtime_cli/archive/message_format/number.rs) は208件全てで一致し、`icu_decimal` の既定設定では6ロケール、31件が異なった。例えば `hi-IN` の 123456 は Java が `123,456`、ICU4X が `1,23,456`、`es-ES` の 1000 は Java が `1.000`、ICU4X が `1000` となった。書式器を再利用した `ja-JP` の10桁の整数出力も、現行の86〜89 nsに対して ICU4X は103〜105 nsだった。既定の一括置換は見送る。[NumberFormat](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/NumberFormat.html) · [DecimalFormatter](https://docs.rs/icu_decimal/latest/icu_decimal/struct.DecimalFormatter.html)

**✅ 大文字・小文字の変換表に索引を追加。** [ランタイムのビルド時](../src/runtime_cli/archive/string_case.rs) に対象 JDK ごとの変換表と文字属性表から、64コードポイント単位のビットマップと各区間の先頭位置を生成する。索引は5バージョン合計で80 KiB。アプリの Wasm には追加しない。Java 8・11・17・21・25 の全コードポイントで変換先と属性が元の表に一致した。

`String.toUpperCase` と `toLowerCase` はトルコ語・アゼルバイジャン語を除く ASCII のみの入力では、変換が必要な最初の文字から直接処理する。変換が不要なら元の文字列を返す。結合文字、ギリシャ語の語末シグマ、複数文字への展開では対象 JDK の規則を維持する。[変換の比較](../tests/fixtures/StringCaseProbe.java)・[大小文字を無視した順序の比較](../tests/fixtures/StringCaseOrderProbe.java)

日付は元号・暦・タイムゾーン・解析位置、大文字小文字変換は対象 JDK の Unicode 版まで一致する範囲で採用する。既定ロケールが可変の処理は実行時に選び、明示指定されたロケールのデータだけを先に読み込む場合も、動的な指定に対応する残りのデータをランタイムから参照できるようにする。

試作は x86-64 Linux、ICU4X 2.4.0、Wasmtime 51.0.1。CPU を固定し、順序を交替して予熱5回、計測15回の中央値を2組比較した。文字属性は JDK 25 専用の関数で1組当たりの各計測につき262,144回検索した。境界列挙、正規化、数値書式は Rust の処理単体で、Java ヒープとの転送を含まない。データの初回ロード、ランタイム全体の AOT サイズ差、実際の WAR の起動時間・定常性能・ピーク RSS は未測定である。

## 46. Rust ランタイムで WasmGC 配列の転送と繰り返し検索を高速化する

**✅ 表示名の索引を必要なときに作成。** [言語名・地域名](../src/runtime_cli/archive/locale/display.rs) と[通貨記号・通貨名](../src/runtime_cli/archive/locale/currency.rs) は、[共通の検索処理](../src/runtime_cli/archive/locale/names.rs) で参照したロケールと表示名の種類ごとに索引を作り、ランタイム内で再利用する。該当する値がなければ親ロケールをたどる。通貨コードや小数桁数だけを使う場合、表示名の索引は作らない。対象リリースの TSV 本文は従来どおり ZIP から展開して保持する。

Java 8・11・17・21・25 の埋め込みデータ全627,000件で、登録キーから元の表示名を取得できることを確認した。Java 25 では言語名・地域名131,109件、通貨記号・通貨名36,748件を初回から一括登録する必要がなくなった。[ロケールの表示名](../tests/fixtures/LocaleDisplayNamesProbe.java) と[通貨情報](../tests/fixtures/CurrencyProbe.java) の出力は OpenJDK 21・25 と一致した。

**✅ 共通の `char[]` 一括転送を実装済み。** 第45節の照合・文字境界処理に加え、正規表現、文字列置換、数値・日付の解析にも同じ転送処理を使える。`Matcher.find()` の入力再利用と検索候補の絞り込みも実装した。`byte[]` の範囲ソートと文字列走査も実装した。いずれも既に Rust で処理している箇所で、最適化した関数や検索表はランタイムにだけ置く。

| Java から呼び出した処理（試作時の1回当たり） | 試作前 | 配列の一括転送のみ | 一括転送と処理別の最適化 |
| --- | ---: | ---: | ---: |
| `String.replace`、8,192コード単位、512か所を置換してハッシュ計算 | 857〜918 µs | 22.9〜24.9 µs | 15.5〜16.1 µs |
| 同じ文字列で置換対象なし | 708〜723 µs | 12.5 µs | 10.5〜10.6 µs |
| `Matcher.find`、4,096コード単位で128件の一致を最後まで列挙 | 46.3〜51.5 ms | 171〜181 µs | 38〜41 µs（入力再利用と先頭1文字の判定） |
| `Arrays.sort`、疑似乱数の `byte[]` 4,096要素 | 788〜816 µs | 43.2〜43.9 µs | 22.9〜23.6 µs |
| `StringTokenizer.countTokens`、8,192コード単位、区切り文字4種 | 820〜892 µs | 92〜100 µs | 9.9〜11.8 µs |

### 1. Wasmtime で UTF-16 をまとめて読み書きする

**✅ 実装・比較済み** [同梱の Wasmtime](../third_party/wasmtime/src/runtime/gc/enabled/arrayref.rs) に `i16` 配列の範囲読み書きと初期化を追加した。[共通の units と char_array](../src/runtime_cli/archive/http.rs) は文字ごとの `Val` 変換を省く。読み出しでは Rust の `Vec<u16>` にコピーし、書き込みでは既存のスライスを直接渡せる。HTTP のヘッダー、Servlet、起動引数、標準出力、照合規則、正規表現の分割結果などで使用する。

型、可変性、要素の範囲、バイト数を検査し、GC を抑止した区間だけ内部のバイト列を参照する。単独サロゲート、空配列、範囲外、読み取り専用配列、GC 後の値を単体テストで確認した。`bash tests/compare-servlet.sh --parameters` で通常の Wasm と WASI HTTP コンポーネントの各 12 リクエストが Tomcat と一致した。

[測定スクリプト](../tests/measure-utf16-transfer.sh) に変更前の CLI のパスを渡すと、同じ Wasm を新旧の CLI で実行する。[比較アプリ](../tests/fixtures/Utf16TransferProbe.java) の結果を OpenJDK 25 と照合した。この環境の開発ビルドで、予熱 2 回後の 5 回の中央値を 1 操作あたりに換算した例。コンパイル、起動、ネットワーク通信を含まない。

| 処理 | 変更前 | 変更後 |
| --- | ---: | ---: |
| `Collator.compare`、共通接頭辞 896 コード単位 | 2,357 µs | 198 µs |
| `BreakIterator.setText` と `last`、896 コード単位 | 1,255 µs | 183 µs |
| `BigDecimal`、80 桁の解析、文字列化、ハッシュ計算 | 143 µs | 27 µs |
| `LocalDate`、解析、文字列化、ハッシュ計算 | 31 µs | 17 µs |
| `HttpRequest`、1,152 文字のヘッダー設定、取得、ハッシュ計算 | 1,957 µs | 342 µs |

### 2. Matcher が同じ入力を読み直す回数と、正規表現を評価する位置を減らす

**✅ 入力再利用と必須の ASCII 接頭辞による検索を実装済み** [RegexStep](../src/runtime_cli/archive/regex.rs) の変更前は `find()` ごとに全文をコピーしていた。表の例では終端の失敗を含めて129回、合計1,056,768 Bを読む。[入力が String と分かる経路](../src/wasm/bytecode/text/regular.rs) では最初の検索時に8,192 Bを一度だけコピーし、同じ Matcher で再利用する。一括転送にこれだけを加えると141〜148 µsだった。入力の長さを N、一致数を M とすると、転送量は `2N × (M + 1)` Bから `2N` Bになる。正規表現自体の計算量は別に評価する。

[正規表現の命令列](../src/runtime_cli/archive/regex/engine.rs) から一致の先頭に必ず現れる文字列を特定できれば、その位置だけで既存の照合処理を実行する。別の試作ではパターンのコンパイル時に `id=([0-9]+)` の先頭3文字を取り出し、既存の依存ライブラリの `memchr::memmem::Finder` に登録した。Rust に取り込んだ UTF-16 列と同じバイト順で探し、コード単位の途中から始まる候補を除く。候補が不一致なら、重なる次の候補も残す。

| 4,096コード単位、32ごとに `id=17 ` が1件、入力再利用あり | 全位置で評価 | `i` だけを探す | `id=` を探す |
| --- | ---: | ---: | ---: |
| 残りは `x` と漢字 | 138〜139 µs | 36.1〜36.2 µs | 35.9〜36.2 µs |
| 残りは全て `i` | 148〜151 µs | 147〜148 µs | 36.0〜36.5 µs |

- 本実装では `String` と判定した結果をランタイムに伝え、`reset(newInput)` では同じ長さでも破棄する。可変の `CharSequence` は従来どおり読む。Matcher ごとに保持する入力を 65,536 コード単位以下に限り、再利用を見送る場合も一括転送を使う。
- 先頭から連続する、大文字小文字を区別する必須の ASCII リテラルを最大 128 文字使う。先頭が任意・分岐・先読み等で条件を証明できない場合は従来の経路を使う。`region`、ゼロ幅一致、捕捉位置、`hitEnd`、`requireEnd` を [RegexSearchProbe](../tests/fixtures/RegexSearchProbe.java) と既存テストで照合した。`bash tests/compare-runtime.sh --regex-search` の対象は Java 8・11・17・21・25。[Matcher の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html) · [互換性試験](../tests/fixtures/RegexProbe.java)

### 3. byte[] の範囲ソートは大きさで方式を選ぶ

**✅ [配列の範囲ソート](../src/runtime_cli/archive/array_order.rs) を実装し、Java 8・11・17・21・25 で比較済み。** `byte[]` は指定範囲が 128 要素以下なら一括転送と符号付き比較ソート、それより大きい場合は 4 KiB ずつ読み、256 個の u32 カウンターに集計する。全て読み終えてから 0x80〜0xff、0x00〜0x7f の順で同じバッファを使って書き戻す。65,536 要素でのバッファとカウンターの合計は 5 KiB。試作の 12.4〜13.0 ms から 358〜411 µs への短縮は実アプリでの測定値ではない。切り替え位置は試作の疑似乱数で両方式がほぼ同等だった 64 要素と計数ソートが速かった 256 要素の間に設定した。`short[]` と `char[]` は指定範囲だけを 16 ビットで一括転送する。

<a id="scope-arrays"></a>

**数値配列の並列ソート**　`short`・`char`・`int`・`long`・`float`・`double` の `Arrays.parallelSort` は、再コンパイルしたアプリで [Rust の分割処理](../src/runtime_cli/archive/array_order/parallel.rs) を使える。利用可能な CPU が 2 個以上で、対象が 262,144 要素以上の場合に中央値で分け、呼出し元と補助スレッドが既存の作業領域の左右を整列する。`double` は NaN を末尾に移してから判定する。補助スレッドを作成できない場合は呼出し元が両方を処理する。`byte` の固定サイズの計数ソートと参照配列の整列は逐次のまま。

[ArraySortProbe](../tests/fixtures/ArraySortProbe.java) で切替位置と前後の 3 サイズについて全 6 型の範囲ソートを OpenJDK 8・11・17・21・25 と比較した。単一 CPU のためゲストからは逐次経路を通る。分割処理は Rust の単体テストで直接実行し、符号の扱い、重複、逆順、浮動小数点の正負のゼロと NaN を検証した。切替位置は暫定値で、複数 CPU 上の速度は未測定。

**配列の並列処理の比較**　[ArrayParallelProbe](../tests/fixtures/ArrayParallelProbe.java) を [比較スクリプト](../tests/compare-array-parallel.sh) で OpenJDK 8・11・17・21・25 と照合した。共通プールの並列度は各版 1 と 2。整数の生成、範囲ソート、累積和と範囲外の保持は一致した。参照配列は [OpenJDK の安定性と例外時の差異](ISSUES_OpenJDK.md#parallel-sort) を分けて記録し、同じキーの元の順序を検査する。

`double` の 2⁵⁴、1、−2⁵⁴、1 を繰り返した 16,385 要素の累積和では、逐次加算との差が OpenJDK の並列度 1 で 10,241 か所、2 で 13,313 か所になった。javawc は逐次加算と一致した。コールバックの実行順、回数、例外時の更新済み要素数は実測値を出力する。この比較で Java のコールバックは呼出し元で逐次実行する。比較は単一 CPU に制限した環境で行っており、複数 CPU の同時実行と性能は未検証。

`bash tests/compare-runtime.sh --array-sort` で疑似乱数、整列済み、逆順、同一値、切り替え位置、4 KiB 境界、範囲外の保持、例外の優先順位を検査した。`Arrays.parallelSort` はプリミティブ型と参照型の全 18 シグネチャーを登録した。[残課題「配列の並列処理」](#todo-arrays)。[追加の比較試験](../tests/fixtures/ArraySortProbe.java) · [Arrays の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html) · [範囲ソートの試験](../tests/fixtures/ArraysOrderProbe.java)

**✅ [実行時に渡したクラス名の検索](../tests/compare-open-class-lookup.sh) を OpenJDK 8・11・17・21・25 と比較済み。** 同じ Wasm に異なる名前を渡し、`Class.forName` で取得した型の同一性、インターフェース、配列、クラスローダーと親クラスを確認した。Gatherer とその入れ子の型、Gatherers は対応する 5 バージョンのうち Java 25 でのみ見つかる。

**✅ [BitSet.valueOf(LongBuffer)](../tests/fixtures/BitSetLongBufferProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 読み取り専用ビュー、直接バッファ、バイト順、末尾のゼロ、元のバッファの位置・マークの保持とコピーの独立性を確認した。

**✅ [ByteBuffer.alignmentOffset と alignedSlice](../tests/fixtures/BufferAlignmentProbe.java) を OpenJDK 11・17・21・25 と比較済み。** ヒープバッファで許容される単位の違い、範囲外の空スライス、読み取り専用フラグと共有領域の更新、例外メッセージを確認した。直接バッファでは WasmGC 上の仮想アドレスを使用する。再現は `tools/low-load bash tests/compare-runtime.sh --buffer-alignment`。

**✅ [BitSet.stream と CharBuffer.chars](../tests/fixtures/IntSourcesProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** Java 8 の要素単位の一括分割、Java 11 以降のビット範囲による分割、文字バッファの位置と内容の変更を確認した。遅延生成した IntStream と DoubleStream の Spliterator でもサイズ取得、分割、走査ができる。

**✅ [プリミティブ Optional の stream](../tests/fixtures/PrimitiveOptionalStreamProbe.java) を OpenJDK 11・17・21・25 と比較済み。** 空の値、整数の境界、負のゼロ、無限大、NaN のビット列、flatMapToInt と flatMapToDouble を確認した。再現は `tools/low-load bash tests/compare-runtime.sh --primitive-sources`。

**✅ [Stream.min と Stream.max](../tests/fixtures/StreamExtremesProbe.java) を OpenJDK 8・11・17・21・25 と比較済み。** 同順位の先頭要素、空入力、null を許容する比較関数、null の結果、比較中の例外、使用済みストリームを確認した。`Collectors.minBy` と `maxBy` も同じ比較演算を使う。再現は `tools/low-load bash tests/compare-runtime.sh --stream-extremes`。

**✅ [Stream.gather の逐次処理](../tests/fixtures/GathererProbe.java) を OpenJDK 25 と比較済み。** `Gatherer.of` と `ofSequential` の全 7 形式、既定のコールバック、複数出力、空入力、途中終了、仕上げ処理、無限入力と `limit` の組み合わせを確認した。再現は `tools/low-load bash tests/compare-runtime.sh --gatherer`。

**✅ Gatherers の 4 種類を OpenJDK 25 と比較済み。** `fold`、`scan`、`windowFixed`、`windowSliding` の状態を走査ごとに生成する。窓幅が入力より大きい場合、端数、null 要素、変更不可の結果、不正な引数を確認した。

**✅ [Gatherer.andThen](../tests/fixtures/GathererCompositionProbe.java) を OpenJDK 25 と比較済み。** コールバックの遅延取得と再利用、走査ごとの初期化、前段と後段の途中終了、仕上げ処理の順序、合成後の `combiner()` による状態結合を確認した。再現は `tools/low-load bash tests/compare-runtime.sh --gatherer`。

**✅ [Gatherers.mapConcurrent](../tests/fixtures/GathererConcurrentProbe.java) を OpenJDK 25 と比較済み。** 協調動作する仮想スレッドで処理し、同時実行数の上限と入力順を保つ。2 タスクが互いの開始を待つケース、例外の同一性と原因、割り込み状態の復元、出力拒否時のキャンセルと終了待ちを確認した。`findFirst` と `limit` による途中終了では出力を拒否して仕上げ処理を呼ぶ。`scan` と合成した場合の終了順序も確認した。再現は `tools/low-load bash tests/compare-runtime.sh --gatherer-concurrent`。

**未完了** 並列走査時の状態の自動分割・結合、ストリームの下流から実行中のコールバックへの即時の停止通知。仮想スレッドは同一ホストスレッド上で協調動作する。

**✅ mapMulti の 7 形式を比較済み** `Stream`・`IntStream`・`DoubleStream` の `mapMulti` と `Stream.mapMultiToInt`・`mapMultiToLong`・`mapMultiToDouble` を追加した。`bash tests/compare-runtime.sh --map-multi` で Java 17・21・25 の OpenJDK と比較し、既存の long を含めて複数出力、短絡、直接接続した `forEach` の実行順と例外伝播を確認した。Java 8・11 では専用インターフェイスと `Stream.mapMulti` が非公開であることを確認した。

**✅ mapMulti 直後の検索と条件判定を比較済み** 7 形式で `findFirst`・`findAny`・`anyMatch`・`allMatch`・`noneMatch` を直接つなぐ場合に、マッパー内で出力を処理する。Java 17・21・25 の `--map-multi` 比較で、判定の呼び出し順、例外を捕捉して再出力する場合、短絡後の追加出力、空入力、負のゼロ、先頭が null の場合を確認した。Java 8・25 で `--primitive-flat-map` と `--primitive-support` の回帰も確認した。

**✅ mapMulti 後の iterator を比較済み** `bash tests/compare-runtime.sh --map-multi` の `MapMultiIteratorProbe` で、参照型・int・long・double の逐次イテレーターを OpenJDK 17・21・25 と照合した。入力ごとに下流処理を実行し、出力がない入力は読み飛ばす。hasNext の繰り返し、null と distinct、マッパー内の例外捕捉、出力後の例外からの再開、型変換、無限入力の skip・limit、終端での NoSuchElementException を検査した。

**✅ mapMulti の下流の flatMap を比較済み** `bash tests/compare-runtime.sh --map-multi` の `MapMultiFlatProbe` で、逐次実行の 7 形式、null の内部ストリーム、短絡と close、limit の前後での展開、内部の例外と close 例外の抑制、マッパー内での再出力を OpenJDK 17・21・25 と照合した。短絡確定後にマッパーが追加出力すると、Java 17・21 は次の内部ストリームの読み取り前、Java 25 は先頭要素の処理後に短絡を確認する。

**✅ 逐次 sorted と mapMulti の組み合わせを比較済み** ソートの入力収集を toArray と共通化し、IntStream は int 配列のまま並べ替える。`bash tests/compare-runtime.sh --map-multi` の `StreamSortProbe` で OpenJDK 8・11・17・21・25 と空入力、符号付き整数、複数回のソート、比較関数、sorted 後の limit(0) を照合した。`MapMultiSortProbe` では Java 17・21・25 でソート前の例外を捕捉した再出力、比較関数とソート後の例外の伝播、ソートの前後にあるマッパーの実行順を比較した。

**✅ 複数の mapMulti を連結した逐次処理を比較済み** `bash tests/compare-runtime.sh --map-multi` の `MapMultiChainProbe` で、同じ型および型変換を挟むマッパーの連結、内側の例外を外側で捕捉した再出力、findFirst・anyMatch 確定後の出力順、distinct・limit、通常の flatMap が返したストリームの短絡時の close を OpenJDK 17・21・25 と照合した。通常の flatMap と mapMulti の内部アダプターを区別している。

**✅ mapMulti 後の逐次配列化とリスト化を比較済み** `bash tests/compare-runtime.sh --map-multi` の `MapMultiArrayProbe` で、参照型と int・long・double の toArray、型付き配列の生成順、配列への格納失敗、生成関数の例外、null を含む変更不可の toList、マッパー内での再出力を OpenJDK 17・21・25 と比較した。プリミティブ配列は出力型ごとのバッファを使用し、空入力、容量境界、拡張、負のゼロ、NaN のビット列を検査した。

**✅ mapMulti 後の distinct と数値集計を比較済み** `bash tests/compare-runtime.sh --map-multi` の `MapMultiDistinctProbe` で OpenJDK 17・21・25 と照合した。逐次処理で重複判定後に例外が起きても既出の値を再処理しない。null、複数の NaN、正負のゼロ、複数段の distinct、limit と再出力、count、プリミティブ型の sum・average・min・max・summaryStatistics、整数のオーバーフロー、浮動小数点の補償和と空入力を検査した。

**✅ 逐次 collect と mapMulti の組み合わせを比較済み** `bash tests/compare-runtime.sh --map-multi` の `CollectorOrderProbe` で、Collector の各関数の取得順、結合関数の取得失敗後の再利用、特性の照会と最終処理を OpenJDK 8・11・17・21・25 と比較した。`MapMultiCollectProbe` では Java 17・21・25 で参照型と int・long・double の集約、例外前に変更したコンテナへの再出力、型変換、limit による停止と空入力を照合した。並列集約は対象外。

**✅ 逐次 reduce と mapMulti の組み合わせを比較済み** `bash tests/compare-runtime.sh --map-multi` の `StreamCombinerProbe` で、3 引数版 `Stream.reduce` の結果、空入力、結合関数の null 検査と逐次処理時の未呼び出しを OpenJDK 8・11・17・21・25 と比較した。`MapMultiReduceProbe` では Java 17・21・25 で、参照型と int・long・double の初期値あり・なしの集約、例外を捕捉して再出力する際の累積値、負のゼロ、null の結果、limit による停止を照合した。[残課題「並列ストリーム」](#todo-streams)。

**✅ mapMulti の後の型変換を比較済み** 参照型・int・long・double 間のマッピング、ボックス化、拡大変換を経て逐次走査・検索・条件判定する場合も、出力をマッパーの呼び出し中に渡す。`bash tests/compare-runtime.sh --map-multi` の `MapMultiStepsProbe` で、複数の型変換、変換中の例外を捕捉した再出力、負のゼロ、型変換をまたぐ limit と検索確定後の出力順を OpenJDK 17・21・25 と比較した。Java 8・11 では API が存在しないことも確認した。

**✅ mapMulti と終端操作の間の 7 種類の中間操作を比較済み** 同じ要素型の `map`・`filter`・`peek`・`skip`・`limit`・`takeWhile`・`dropWhile` を経て逐次走査・検索・条件判定する場合に、マッパー内で後続の処理を実行する。`bash tests/compare-runtime.sh --map-multi` に `MapMultiStepsProbe` を追加し、Java 17・21・25 で判定確定後の追加出力、コールバックの例外を捕捉した再出力、読み込み打ち切りと空の検索結果を比較した。

**✅ 並列指定した distinct の分割を比較済み** [StreamDistinctSplitProbe](../tests/fixtures/StreamDistinctSplitProbe.java) で参照型・int・long・double を Java 8・11・17・21・25 の OpenJDK と比較した。順序付きでは最初の値を保持し、3,101 件の結果を 1,024・2,048・29 件に分割して照合した。順序なしでは分割先で既出の値を共有し、後半から先に走査しても null を含む重複を除去する。NaN・符号付きゼロ、ソートやスライスとの組み合わせ、重複のない範囲に対する Java 8 と 11 以降の分割位置の違いも確認した。

**✅ 並列指定した sorted の分割を比較済み** [StreamSortedSplitProbe](../tests/fixtures/StreamSortedSplitProbe.java) で参照型・int・long・double を Java 8・11・17・21・25 の OpenJDK と比較した。最初のサイズ照会・分割・走査でソート結果を配列に保持し、分割した各区間で共有する。上流と下流のコールバックの実行時点、同順位の安定性、符号付きゼロと NaN、空入力、複数回のソート、比較時の例外、走査開始後の再分割を確認した。

**✅ 順序なしの takeWhile・dropWhile の分割を比較済み** [StreamUnorderedWhileProbe](../tests/fixtures/StreamUnorderedWhileProbe.java) で参照型・int・long・double を Java 11・17・21・25 の OpenJDK と比較した。`takeWhile` の停止後の再分割、64 件ごとの停止確認、`dropWhile` が値を捨てた場合の分割間の通知、例外後の再開と無限生成器の呼び出し回数を確認した。同一スレッド上での分割走査を対象とする。

**✅ 順序なしの skip・limit の分割を比較済み** [StreamUnorderedSliceProbe](../tests/fixtures/StreamUnorderedSliceProbe.java) で参照型・int・long・double を Java 8・11・17・21・25 の OpenJDK と比較した。分割後のサイズが未確定な場合は、各操作の残り件数を WasmGC の 64 ビットカウンターで分割先と共有する。後半からの走査、3 区間の交互走査、空の区間、ゼロ件の上限、一括取得での件数と重複、`unordered()` の再呼び出しと `SORTED` のバージョン差を確認した。同一スレッド上での分割走査を対象とする。

**✅ 順序付きストリームの絞り込み後の分割を比較済み** [StreamFilteredSliceProbe](../tests/fixtures/StreamFilteredSliceProbe.java) で `filter` 後の `skip`・`limit` を Java 8・11・17・21・25 で、[StreamWhileSplitProbe](../tests/fixtures/StreamWhileSplitProbe.java) で `takeWhile`・`dropWhile` を Java 11・17・21・25 で比較した。有限の入力から対象の値を型別の配列に保持し、分割前後の件数と要素順を確認した。OpenJDK では分割位置と `SUBSIZED` が実行時のタスク分割により変わるため、その一致は検査していない。[残課題「並列ストリーム」](#todo-streams)。

**✅ 並列指定した skip・limit の分割を比較済み** [StreamSliceSplitProbe](../tests/fixtures/StreamSliceSplitProbe.java) で分割後のサイズが確定する配列と範囲を Java 8・11・17・21・25 で比較した。参照型とプリミティブ型の要素順・分割境界・残りサイズ、走査開始後の再分割、2 の 40 乗の要素を持つ範囲の末尾、読み飛ばした区間でのコールバックを検査した。int の範囲では要素数・読み飛ばし数・上限・操作順を変えた 2,020 通りを含む。

**✅ StreamSupport のプリミティブ入力の分割を比較済み** [StreamSupportSplitProbe](../tests/fixtures/StreamSupportSplitProbe.java) と `StreamPipelineSplitProbe` を Java 8・11・17・21・25 の OpenJDK と比較した。並列指定の int・long・double ストリームで、型変換、フィルター、ボックス化を経た後も入力の `trySplit()` に分割を委譲する。入力の遅延生成が一度だけであること、再分割時に変換がまだ走らないこと、後半からの走査と残り件数、逐次指定時の分割抑止を確認した。

**✅ iterate の遅延生成と分割を比較済み** [StreamIterateProbe](../tests/fixtures/StreamIterateProbe.java) で参照型・int・long・double を Java 8・11・17・21・25 の OpenJDK と比較した。参照型の `null` 初期値、反復子の先読み、1,024 件と 2,048 件の連続分割、Java 21 以降の推定サイズと特性の差を確認した。Java 11・17・21・25 では [StreamGuardedIterateProbe](../tests/fixtures/StreamGuardedIterateProbe.java) で終了条件の評価回数、短絡終了、分割後の端数と終了後の再分割も検査した。

**✅ generate と並列指定したストリームの分割を比較済み** Java 8・11・17・21・25 で `StreamGenerateSplitProbe` と `StreamPipelineSplitProbe` を OpenJDK と比較した。`generate` は分割時に供給元を呼び出さず、推定サイズが 0 になっても走査を続けられる。`parallel()` 指定時の範囲・配列の再分割、`filter`・`map`・`peek` の実行順、参照型とプリミティブ型の変換、`sequential()` に戻した場合の分割可否を検査した。

**✅ 逐次 Spliterator の分割と再開を比較済み** `StreamPrimitiveSplitProbe` で int の範囲と配列、double の配列の分割と残りサイズ、int のボックス化を Java 8・11・17・21・25 で確認した。`MapMultiSplitProbe` では参照型・int・long・double の逐次処理を Java 17・21・25 で比較した。対象は `tryAdvance` 後に残った出力の消費、初回の `forEachRemaining` での例外捕捉、走査終了後の再呼び出しを含む。

**✅ ストリームのビルダー 4 種を比較済み** `Stream`、`IntStream`、`DoubleStream` のビルダーを追加し、`LongStream` と配列拡張・構築後の状態管理を共通化した。`bash tests/compare-runtime.sh --stream-builders` で Java 8・11・17・21・25 の OpenJDK と javawc-cli を比較した。空入力、null、複数回の配列拡張、要素順、負のゼロと NaN、構築後の操作拒否、アプリ独自のビルダーの `add` を確認した。Java 25 で同じ配列拡張を使う `LongMapMultiProbe` も比較した。

**✅ プリミティブストリームへの flatMap を比較済み** `IntStream.flatMap`、`DoubleStream.flatMap`、`Stream.flatMapToInt`・`flatMapToLong`・`flatMapToDouble` を追加した。`bash tests/compare-runtime.sh --primitive-flat-map` で既存の参照型と long も含む 7 形式を Java 8・11・17・21・25 の OpenJDK と比較した。空・null の内側ストリーム、短絡時の読み込み件数、入れ子の終了順、負のゼロ、不正な戻り型、走査失敗時の終了処理と抑制例外を確認した。Java 25 では `OptionalLongStreamProbe` と `PrimitiveConversionProbe` の回帰も確認した。

**✅ 整数統計とプリミティブストリームの逐次集約を比較済み** `IntSummaryStatistics`、`IntStream` の `reduce` 2 形式・`collect`・`average`・`summaryStatistics`、`DoubleStream.collect` を実装した。`bash tests/compare-runtime.sh --primitive-reductions` で Java 8・11・17・21・25 の OpenJDK と javawc-cli を比較した。空入力、32 ビットの演算と 64 ビットの集計、統計の自己結合、例外の結果が一致した。Java 11 以降の対象では初期値を指定するコンストラクターの検証、継承した `accept` の上書き、件数のオーバーフローも比較した。[残課題「並列ストリーム」](#todo-streams)。

**✅ プリミティブストリームの生成と条件付き走査を比較済み** `IntStream` と `DoubleStream` に `generate`、`iterate` の 2 形式、`takeWhile`、`dropWhile` を追加した。`LongStream` を含む 3 型で Java 8 の先読みと後続バージョンの遅延評価を切り替える。`bash tests/compare-runtime.sh --primitive-generation` で Java 8・11・17・21・25 の OpenJDK と javawc-cli の結果を照合した。条件付き `iterate` と `takeWhile`、`dropWhile` は Java 11 以降の対象で検証した。初期値の判定、停止時のコールバック回数、例外、負のゼロ、NaN のビット列も比較した。

**✅ プリミティブストリーム間の変換 9 形式を比較済み** `IntStream`、`LongStream`、`DoubleStream` 間のマッパー指定 6 形式と拡大変換 3 形式を実装した。`bash tests/compare-runtime.sh --primitive-conversions` で Java 8・11・17・21・25 の OpenJDK と javawc-cli の出力を照合した。符号拡張、2 の 53 乗付近の丸め、負のゼロと NaN のビット列、短絡、例外、終了処理、走査器の特性を確認した。Java 8 は拡大変換で整列済み・重複なしの特性を解除する。Java 11 以降は long から double への変換時のみ重複なしの特性を解除する。

**✅ プリミティブ走査器からのストリーム生成を比較済み** `StreamSupport.intStream` と `doubleStream` に直接指定と `Supplier` 指定の計 4 形式を実装した。`bash tests/compare-runtime.sh --primitive-support` で同じ JAR を OpenJDK と javawc-cli で実行し、Java 8・11・17・21・25 で生成回数、短絡時の読み込み件数、既知サイズの `count()`、負のゼロ、NaN、例外の結果が一致した。並列フラグは保持する。[残課題「並列ストリーム」](#todo-streams)。

**✅ プリミティブイテレーターからの分割走査を比較済み** `Spliterators` に要素数指定・不明の変換 6 形式と空の走査器 3 形式を追加した。分割時には int・long・double の配列へ直接格納する。`bash tests/compare-runtime.sh --iterator-split` の [比較アプリ](../tests/fixtures/IteratorSplitProbe.java) で公開メソッド 25 件の宣言、空の走査器の同一性、サイズ推定、再分割、4,100 要素の分割と合計値を検査し、OpenJDK 8・11・17・21・25 と一致した。Java 25 の `--primitive-iterator` も 2 件通過した。公開宣言の照合は全入力での動作を保証しない。

**✅ PrimitiveIterator の変換とストリーム走査を比較済み** `Spliterators.iterator` の int・long・double 変換と `PrimitiveIterator` の既定メソッドを共通化し、`IntStream.iterator()` と `DoubleStream.iterator()` を追加した。`bash tests/compare-runtime.sh --primitive-iterator` で [先読み・型消去・ボックス化・ストリームの再利用拒否](../tests/fixtures/PrimitiveIteratorProbe.java) と [long の一括走査](../tests/fixtures/LongSpliteratorIteratorProbe.java) を OpenJDK 8・11・17・21・25 と照合し、計 10 件が一致した。Java 25 の `--array-split` も 3 件通過した。

**✅ プリミティブ Spliterator の既定メソッドを比較済み** [独自実装の比較アプリ](../tests/fixtures/PrimitiveSplitDefaultsProbe.java) を追加した。`Spliterator.OfInt` と `OfDouble` の既定メソッドとブリッジメソッドを実装し、両方の Consumer を実装するコールバックではプリミティブ型のメソッドを優先する。int・long・double 配列の走査でも型消去後の引数を検査し、型違いなら走査位置を変えず、末尾でも `ClassCastException` を投げる。`bash tests/compare-runtime.sh --array-split` の 3 アプリを OpenJDK 8・11・17・21・25 と照合し、計 15 件が一致した。

**✅ Arrays の配列走査と公開メソッド一覧を比較済み** `Arrays.spliterator` の全 8 形式、`Arrays.stream` の int・double 配列の範囲指定、`Spliterators.spliterator` のプリミティブ配列用 6 形式を追加した。`bash tests/compare-runtime.sh --array-split` で [分割後の配列変更、残数、ボックス化、例外の型](../tests/fixtures/ArraySplitProbe.java) と [Arrays の公開宣言](../tests/fixtures/ArraysPublicMethodsProbe.java) を照合した。Java 8 は 155 件、11・17・21・25 は各 214 件の `Method.toString()` が OpenJDK と一致した。全メソッドの動作・ジェネリック型情報の完全一致を保証する検査ではない。

**✅ Arrays の要素生成と累積演算を実装・比較済み** `setAll`、`parallelSetAll`、`parallelPrefix` の全 16 形式を登録した。`int[]`、`long[]`、`double[]`、参照配列でコールバックを呼び、WasmGC 配列を直接更新する。[比較アプリ](../tests/fixtures/ArrayGenerateProbe.java) を `bash tests/compare-runtime.sh --array-generate` で OpenJDK 8・11・17・21・25 と照合した。リフレクションでの登録件数、範囲指定、空配列、型違いの格納、例外の優先順位、16,385 要素の累積結果を確認した。ゲスト Java のコールバックが複数 CPU で同時実行できるまでは、`parallelSetAll` と `parallelPrefix` は逐次処理を維持する。協調実行だけを目的に処理を分割しない。[残課題「配列の並列処理」](#todo-arrays)。

**`parallelSetAll` の分割試験**　[測定スクリプト](../tests/measure-array-set-all.sh) を `tools/low-load bash tests/measure-array-set-all.sh` で実行した。Java 25 設定で `int[65536]` に `i * 31 + seed` を書き込み、毎回全要素を照合した。各起動で予熱 3 回後に 9 回測定し、3 起動分の中央値を比較した。

| 方式 | 呼び出し元以外が処理した要素数（別計測） | 1 回の所要時間の中央値（3 起動分） | アプリの Wasm サイズ |
| --- | ---: | ---: | ---: |
| 現行の `Arrays.parallelSetAll` | 0 | 121、110、110 ms | 353,800 B |
| 前半を呼び出し元、後半を `commonPool().submit` で実行し `join` | 32,768 | 208、196、208 ms | 452,931 B |

協調実行では別の Java スレッドに処理を渡せたが、この試験では全 3 回で遅くなった。分割版はアプリ側にループとタスクを追加しているため、時間差にはループの実装差も含まれる。サイズ差もこのアプリでの値であり、ランタイム内に実装した場合の増分や複数 CPU での効果は未測定。

### 4. 短い文字列の置換と区切り文字の判定を簡略化する

**✅ `bash tests/compare-runtime.sh --text-scan` で Java 8・11・17・21・25 と比較済み。**

- **短い検索語の置換。** [String.replace](../src/runtime_cli/archive/string_replace.rs) は検索語 1〜4、置換語 0〜16 コード単位のとき最初の一致で出力を確保し、1 回の走査で置換する。長くなる置換は入力 65,536 コード単位までとし、ほかは従来の KMP と出力長の事前計算を使う。同じ長さへの置換と短縮は、Rust が受け取った非公開の入力コピーに直接書き込む。Java の元の文字列を変更せず、結果用の別の Rust 配列を省く。未一致時の元の参照、空の検索語、Java 8 のサロゲート境界を維持する。`x-名-14,abc,A=77;` を 512 回繰り返し、`A=77` を `code=4` に置換する Rust 関数単体の試験では 12.2 µs から 4.9 µs に短縮した。出力が伸びる場合に入力長の 1/8 を余分に確保し、この例では再確保なしでピーク 18,432 B となった（変更前 18,464 B）。削除時に試作版で追加確保していた 16,384 B は入力コピーの再利用で不要になった。計測は rustc -O、3,000 回の平均で、入力を除く関数内のヒープ確保量を集計した。[String の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#replace(java.lang.CharSequence,java.lang.CharSequence)) · [置換試験](../tests/fixtures/StringReplaceProbe.java)
- **区切り文字。** [StringTokenizer](../src/runtime_cli/archive/string_tokenizer.rs) は ASCII 1 種を直接比較、複数を 128 ビットの表で判定する。区切り文字を返さない `countTokens()` は、語の先頭だけを数えて現在位置を保つ。上と同じ入力で区切りを `,;=-` とした。全トークンの取得とハッシュ計算まで行う場合も、一括転送だけの355〜362 µsから表の併用で284〜286 µsになった。非 ASCII を含む場合も4コード単位以内でサロゲートを含まなければ直接比較する。それ以外では従来のコードポイント判定を使い、区切り変更時に表と先読み状態を更新する。区切り文字を `、。;界` とした8,190コード単位の入力では、Rust の `countTokens` 相当の処理が56.1 µs から8.5 µs に短縮した（`rustc -O`、1,000回ずつ13組の中央値、表の構築を除く）。[StringTokenizer の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/StringTokenizer.html) · [分割試験](../tests/fixtures/StringTokenizerProbe.java)

### 5. Base64 の入力コピーを省き、MIME の区切り後も一括復号する

64 KiB の疑似乱数を標準形式で変換し、出力全体のハッシュを計算した従来の比較では、[Rust 実装](../src/runtime_cli/archive/base64/codec.rs) と `base64` 0.23.1 の符号化は約224 µsと220〜221 µs、復号は173〜181 µsと172〜173 µsだった。外部クレートへの差し替えは保留する。

**✅ [配列の直接参照](../src/runtime_cli/archive/base64.rs) を実装し、OpenJDK 21・25 と比較済み。** 従来の分割処理で使用した符号化用 3,072 B、復号用 4,096 B の入力バッファを廃止した。出力先指定時の作業バッファ上限は、符号化が 7,424 B から 4,352 B（区切りキャッシュ 128 B 込み）、復号が 7,171 B から 3,075 B になった。バッファ長からの計算値であり、プロセスのピーク RSS は未測定。新規配列を返す場合は出力全量を確保し、標準・URL 形式や通常の MIME 形式では入力を一度に渡す。同一配列に復号する場合はブロックごとに入力の参照を解放してから出力を書き戻す。

[ストリーム符号化](../src/runtime_cli/archive/base64/streams/encoder.rs) で出力バッファを使う場合、1回の `write` 内で Rust の出力領域を再利用する。入力は Java 側の出力処理を呼ぶたびに参照を解放し、次の区間を改めて取得する。

MIME 復号は区切りをまとめて読み飛ばし、4文字のまとまりから表引きによる一括処理を再開する。64 KiB の元データを符号化して 4,096 B ずつ復号し、出力領域を再利用して新旧の実行順を交替した（`rustc -O`、各80回の平均を9組測った中央値）。76文字ごとに CRLF を入れる場合は 86.30 → 31.66 µs、同じ行幅で128バイトの区切りでは 228.53 → 74.34 µs だった。復号関数単体の測定で、容量の事前計算、WasmGC 配列への転送、ハッシュ計算を含まない。

`bash tests/compare-runtime.sh --base64-ranges` で標準・URL・MIME の各形式、容量不足の優先順位、部分書き込み、同一配列、長い区切り、ブロック境界上のパディング、ByteBuffer 失敗時の位置を照合した。[境界試験](../tests/fixtures/Base64RangeProbe.java) · [Base64 試験](../tests/fixtures/Base64Probe.java)

### 計測条件と採用判断

リポジトリ外の試作で、`javac --release 25` で作った JAR を javawc で Wasm に変換し、同一のアプリ Wasm に接続する Rust の処理だけを切り替えた。対象のランタイム関数を抜き出した計測用ホストを使用した。x86-64 Linux、Wasmtime 51.0.1、copying GC、AOT、Rust の release ビルド。CPU を固定し、実行順を交替して予熱5回、計測15回の中央値を2組比較した。文字列と正規表現パターンは準備済みで、検索ごとに Matcher を生成し全一致の捕捉位置を集計した。ソートは入力の生成、複製、両端2要素を除く範囲の整列、配列全体のハッシュ計算を含む。

入力と操作の組み合わせ延べ99件で戻り値が OpenJDK 25.0.2 と一致した。集計値の一致だけでは例外、参照の同一性、検索後の状態まで検証できない。採用前に対象 JDK 別の互換性試験を行い、実際の WAR で起動時間、応答時間の p95、ピーク RSS、GC 回数、ランタイムのサイズ差を測る。上表は特定の入力に対する処理時間であり、アプリ全体の速度向上率は未測定である。

## 47. Java の正規表現のうち、同じ結果を返せる処理を Rust の regex に切り替える

**✅ ASCII に限定できる式の全体一致、検索、分割を Java 8・11・17・21・25 で比較済み。** [変換処理](../src/runtime_cli/archive/regex/ascii.rs) は Java の構文木から正の ASCII 文字クラス、連結、選択、捕捉、1 回以上の貪欲な反復を変換する。UTF-16 の各コード単位を 1 バイトに投影し、非 ASCII はすべて 0x80 にする。全体一致は式を両端に固定し、部分検索の捕捉位置は Matcher ごとに再利用する。対象は `PathMatcher`、`Pattern.split`、および 65,536 コード単位以下の不変の String を使う `Matcher.matches` と `find`。`String.matches` と `Pattern.matches` もこの経路を使う。可変入力、部分領域、反復内の捕捉、ゼロ幅や先読み等は既存エンジンを使う。

- 実行時キャッシュは Java バージョン、元の式、フラグ、全体一致か部分検索かで区別し、変換不可の結果も含め 32 件まで保持する。式は 256 コード単位以下、正規表現のコンパイル上限は 128 KiB、DFA キャッシュの設定は 64 KiB。入力 1,024 コード単位以上または同じ条件で 3 回目の使用時に変換を試みる。これらは暫定値で、プロセス全体のメモリ上限ではない。
- `hitEnd()` と `requireEnd()` の初回参照時に、保持した入力と式、検索開始位置を使って [既存エンジン](../src/runtime_cli/archive/regex/engine.rs) で直前の処理を再実行する。これによりリセット後の参照も扱う。状態を毎回調べる場合は両経路の費用がかかる。
- <a id="scope-patterns"></a>`bash tests/compare-runtime.sh --regex-ascii` でグループ位置、部分検索と全体一致の違い、分割、終了状態、NIO、絵文字、単独サロゲート、可変入力を照合した。`cargo test --bin javawc-cli -- ascii_regex_` で変換可否とキャッシュの切り替えを確認した。以下の速度表は試作時の結果。[同一 WAR の実測](#pattern-measurement)を参照。

**✅ Pattern の述語を実装し、対象バージョンで比較済み。** `bash tests/compare-runtime.sh --regex-predicates` で `asPredicate()` の部分一致（Java 8 以降）と `asMatchPredicate()` の全体一致（Java 11 以降）を OpenJDK と照合した。`Stream.filter`、論理演算、null や型違いの引数、リフレクションでの公開範囲と `Predicate<String>` の型情報を検査した。

### 1. 同じ AOT 済みアプリでの比較

| 1回の Java 処理 | 第46節の試作 | regex の試作 | 速度比 |
| --- | ---: | ---: | ---: |
| `[A-Za-z0-9_-]+` で32文字を全体一致判定 | 1.15 µs | 0.37 µs | 3.1倍 |
| 同じ式で4,096文字を全体一致判定 | 42.38 µs | 5.83 µs | 7.3倍 |
| 同じ4,096文字で末尾だけが不正 | 62.98 µs | 5.86 µs | 10.8倍 |
| `(\d+)` で数値128件を抽出 | 166.51 µs | 32.84 µs | 5.1倍 |
| ログレベル3種のいずれかに続く数値128件を抽出 | 208.32 µs | 35.42 µs | 5.9倍 |
| `id=([0-9]+)` で数値128件を抽出 | 36.52 µs | 32.90 µs | 1.1倍 |
| `[A-Z]{2}-[0-9]{4}` で `AB-1234` を全体一致判定 | 0.45 µs | 0.34 µs | 1.3倍 |
| 同じ7文字で毎回 `Pattern.compile` から実行 | 1.49 µs | 11.83 µs | 0.13倍 |

最終行以外はコンパイルした Pattern を再利用した。検索は漢字を含む4,096 UTF-16 コード単位に32単位ごとに1件を配置し、`find()` が失敗するまで `start(1)` と `end(1)` を集計した。ログの式は `(?:WARN|ERROR|INFO):([0-9]+)`。第46節の `id=` 検索は `memchr` で候補を絞っており、追加の効果は小さい。この例で候補を絞らない場合は147.26 µsだった。

転送方法の影響も切り分けた。`(\d+)` の検索では第46節と同じ UTF-16 配列を受け取ってから検索用に変換する版が33.96 µs、読み出しと変換をまとめた版が32.84 µsだった。この入力では検索処理の変更が短縮時間の大部分を占める。

### 2. Java の構文と文字位置を保つ

1. **Java の構文解析を先に行う。** [解析済みの式](../src/runtime_cli/archive/regex/parse.rs) から、ASCII だけに一致するリテラルと文字クラス、連結、選択、捕捉、最小回数が1以上の貪欲な繰り返しを変換する。既定の `\d` は `[0-9]` に展開し、Rust 側では `(?-u:…)` でバイト列として検索する。Java のフラグ、グループ番号・名前、構文エラーの位置は元の解析結果を使う。[Java Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) · [Rust regex の対応構文](https://docs.rs/regex/latest/regex/)
2. **日本語を含む入力でも位置を変えない。** 上記の式は ASCII 以外の文字には一致しない。WasmGC 配列の読み出しと同時に、各 UTF-16 コード単位を ASCII ならその値、それ以外は必ず不一致になる `0x80` に変換する。例えば `💻id=17` は絵文字が2単位のままなので、数字の開始位置は Java と同じ5になる。一時領域は N 単位に対して N バイトで、UTF-8 からの位置変換表も不要。グループの文字列は元の Java 入力から切り出す。この変換は `.`、否定文字クラス、Unicode 全般に一致する式には使えない。
3. **呼び出し元が使う結果だけを求める。** 全体一致の真偽だけが必要なら `\A(?:式)\z` と `is_match` を使う。`a|ab` と入力 `ab` のように、通常の検索では先に短い候補が成功する場合があるため、式全体を両端に固定する。位置だけなら `find_at`、捕捉が必要なら `captures_read_at` と Matcher ごとに再利用する `CaptureLocations` を使う。[Rust のバイト列検索 API](https://docs.rs/regex/latest/regex/bytes/struct.Regex.html#method.captures_read_at)
4. **Matcher の状態が観測される場合は既存経路で確認する。** OpenJDK では入力 `a` に対して `a` と `a+` は同じ範囲に一致するが、`hitEnd()` は順に false と true になる。一致位置からは復元できない。可変入力、部分領域、ゼロ幅一致、繰り返し内の捕捉位置が必要な場合は変換対象から外す。先読み・後読み、後方参照、所有的量指定子、原子的グループ、Unicode の大小文字変換も既存経路に残す。[Java Matcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html) · [既存の互換性試験](../tests/fixtures/RegexProbe.java)

### 3. 導入順と検証範囲

- **全体一致から始める。** [PathMatcher の CompleteMatch](../src/runtime_cli/archive/filesystem/matcher.rs) と、[Pattern.matches](../src/wasm/bytecode/text/regular.rs) や `String.matches` のうち式を再利用できる箇所を先に扱う。次に `Matcher` が外部に渡らず、参照される結果をビルド時に限定できる検索ループを対象にする。分割・置換は一致範囲の検索だけを切り替え、[既存の処理](../src/runtime_cli/archive/regex.rs) に単一文字の分割、末尾の空要素、置換文字列の解釈を残す。
- **コンパイル費用を回収できる場面で使う。** 第51節の対象になる定数式はビルド時にコンパイルする。事前生成の容量制限を超えた式や動的な式は、初めて必要になったときランタイムでコンパイルする。対象 JDK、式の UTF-16 列、フラグ、全体一致か検索か、捕捉の要否をキーに内部の不変データだけを共有する。動的な式は再利用回数や入力長で切り替え、短い入力に一度しか使わない式は従来どおり処理する。キャッシュの総容量と式ごとのコンパイルサイズに上限を設ける。Rust 側で変換・コンパイルできなくても、Java で有効な式は元のエンジンで実行する。
- **試作の確認範囲。** Java の構文木から変換した20式と、漢字、絵文字、単独サロゲート、全角数字、空文字列等を含む2,083入力を組み合わせた。OpenJDK 21.0.2 と 25.0.2 のそれぞれで41,660件の全体一致の真偽が一致した。検索結果69,318件についても、グループ0を含む123,863組の開始・終了位置が一致した。これとは別に、先読みや後方参照など14式が検索の変換対象外になることを確認した。
- **計測条件。** リポジトリ外の試作で javawc が生成した同一のアプリ Wasm に各方式の Rust 関数を接続した。x86-64 Linux、Wasmtime 51.0.1、copying GC、`regex` 1.13.2、Rust の release ビルド。CPU を固定して実行順を交替し、予熱5回、計測15回の中央値を3組取り、その中央値を示した。毎回の Matcher 生成と入力変換を含む。74条件で Java の戻り値を OpenJDK 25.0.2 と照合した。試作では呼び出しごとに必要な結果を事前指定した。[同一 WAR の実測](#pattern-measurement)を参照。

## 48. WAR から Wasm への変換時に JSP を事前コンパイルする

**JSP はビルド時にページごとの描画関数に変換し、Servlet と同じ Wasm にリンクする。** 配備先では初回リクエストから変換済みの関数を呼ぶ。JSP の構文解析、Java ソース生成、Java コンパイラ、更新時刻の監視、ページごとの動的クラスロードを実行経路から外す。動的なページの選択やリクエストごとの値の評価はそのまま行う。[Jakarta Pages 4.0 §1.1.4](https://jakarta.ee/specifications/pages/4.0/jakarta-server-pages-spec-4.0) は翻訳段階と実行段階を分けている。[Tomcat 11 の Jasper](https://tomcat.apache.org/tomcat-11.0-doc/jasper-howto.html) も JspC による事前コンパイルを提供する。

**設計方針。** Tomcat と Jasper は Servlet・JSP の動作を比較するために使う。Tomcat 固有の実装や管理機能の移植は対象外。javawc は WAR のビルド時に JSP を変換済みなので、`jsp_precompile` を通常のクエリーパラメーターとして扱う。値の有無や内容にかかわらずページを描画し、応答の抑止、再コンパイル、専用のエラー処理を行わない。この動作は [javawc 独自の回帰テスト](../tests/fixtures/compare_servlet.py) で確認する。

**✅ JSP のライフサイクルとページ情報を比較済み。** [ランタイム](../src/wasm/bytecode/servlet.rs) に `JspPage`、`HttpJspPage` と共通の基底クラスを追加した。[変換器](../src/java/compiler/emit/jsp.rs) はページごとに公開メソッド `_jspService` を生成する。初期化時は ServletConfig の保存後に `jspInit` を呼び、破棄時には `jspDestroy` を呼ぶ。[ライフサイクルの比較](../tests/compare-jsp-lifecycle.sh) はフックをオーバーライドしたテストクラスで初期化、描画 2 回、破棄の順を照合した。ページ内の宣言から生成したフックについても下記で比較した。[比較ページ](../tests/fixtures/pageApi.jsp) は `pageScope` にあるページを Servlet に渡し、Java と EL の両方から `info`、設定、ページの同一性を確認した。Tomcat 11.0.27 とコア Wasm・WASI HTTP の両方で、通常 71 件と `jsp_precompile` 付き 7 件が一致した。

**JSP のエラーページ。** JSP と JSPX の `errorPage` と `isErrorPage` をビルド時に読み取る。[例外処理](../src/wasm/bytecode/servlet/page_error.rs) は転送中にエラー属性を公開し、処理後に元の属性を復元する。`ErrorData` の 2 種類のコンストラクターと取得メソッドをライフサイクルの比較に含めた。エラーページを含む 39 件と JSTL の例外捕捉・XML 変換を含む 75 件を Tomcat 11.0.27 と比較し、コア Wasm と WASI HTTP の両方で一致した。エラー属性の Servlet 名は登録名が異なるため、値の有無と ErrorData との一致を照合した。

**✅ JSP のパラメーターとヘッダーの Map 参照を比較済み。** `param`、`paramValues`、`initParam`、`header`、`headerValues` を変数に保存しても、読み取り専用 Map が参照のたびに Servlet の getter を呼ぶ。名前を指定する式では Map を生成せず、Map の件数を求める場合も値を取得しない。[比較ページ](../tests/fixtures/dynamicScope.jsp) で空判定、件数、パラメーターの反復、空値と未指定の区別、`web.xml` の `site.name`、ヘッダー名の大文字・小文字、複数値の順序と配列の同一性を確認した。[転送先](../tests/fixtures/objects.jsp) では保存した `paramValues` から取得した配列を Bean の setter で書き換え、再取得した値と直接参照の結果を比較した。`bash tests/compare-servlet.sh --jsp-tags` で Tomcat 11、コア Wasm、WASI HTTP を照合した。

**✅ JSP の Cookie 参照と属性の更新を比較済み。** [Cookie の比較ページ](../tests/fixtures/cookies.jsp) で `${cookie.id.value}` や `${cookie[param.key].name}` を事前変換し、リクエストの Cookie 配列を直接検索する。同名なら先頭を返し、`fn:length(cookie)` は同名を含めた総数を返す。直接参照した Cookie の getter・setter は WAR の同名メソッドを探索せずに解決する。空値、名前の大文字と小文字、複数の Cookie ヘッダー、`c:set` による更新を Tomcat 11 とコア Wasm・WASI HTTP で照合した。`cookie` 全体を変数に保存する場合も、読み取り専用 Map の `size()` は重複名を含めて数え、`c:forEach` は名前ごとに先頭の Cookie を一度だけ返す。例えば `id=first; id=second; flag=` では保存後の件数は 3、反復は 2 回になる。Map が必要な WAR にだけ補助クラスを一つ生成する。

**✅ JSTL 3.0 の公開宣言と主要動作の比較。** API 3.0.2 と照合し、core・fmt・sql・tlv の合計で 15/15 型、95/95 メソッド・コンストラクター、21/21 フィールドが一致した。[JAR 比較](../tests/compare-jstl-api.sh) は条件分岐、反復、遅延式、許可するタグライブラリの検証、スクリプトの検証の 5 件。設定のスコープとメッセージの取得は `--jsp-jstl-api` で Tomcat 11 と通常 Wasm・WASI HTTP を比較した。TLD 記載のバリデーターの翻訳時自動実行は残る。

**✅ JSP の EL リゾルバー 4 型の公開宣言と主要動作を比較済み。** `jakarta.servlet.jsp.el` の仮想クラスは JSP 4.0 と 4/4 型、24/24 メソッド・コンストラクターで一致した。[単体比較](../tests/fixtures/JspElResolverProbe.java) は `JAVAWC_JSP4_API` に JSP 4.0.0、`JAVAWC_EL_API` に EL 6.0.1 の API JAR を指定し、`tools/low-load bash tests/compare-el.sh JspElResolverProbe` で実行する。インポートしたクラス・静的フィールド、未定義名の例外、解決フラグを確認した。[カスタムタグ](../tests/fixtures/PageElTag.java) からの暗黙オブジェクト取得とリクエスト属性更新は同じ WAR で Tomcat 11、コア Wasm、WASI HTTP を比較した。生成ページを使わない独自の `PageContext` での暗黙 Map と、例外メッセージの多言語化は未対応。

**✅ JSP タグ拡張の公開宣言と主要動作の比較。** JSP 4.0 の `jakarta.servlet.jsp.tagext` の仮想クラス宣言は 26/26 型、160/160 メソッド・コンストラクター、28/28 フィールドで一致した。[比較テスト](../tests/compare-jsp-tagext.sh) でタグ属性、ライブラリ検索、変数情報、独自の検証処理を Jakarta と旧 javax で各 4 件確認した。[同一ページの独自タグ 2 箇所](../tests/fixtures/PageElTag.java) に異なる ID が渡ることを Tomcat 11 とコア Wasm・WASI HTTP で比較した。TLD に指定したバリデーターの翻訳時の自動実行は未対応。

**✅ JSP ファクトリとページコンテキストの比較。** [Servlet](../tests/fixtures/JspFactoryServlet.java) を含む同じ WAR で、Tomcat 11 と通常 Wasm・WASI HTTP コンポーネントを比較した。`JAVAWC_JSP_CASES='factory|pageEl' tools/low-load bash tests/compare-servlet.sh --jsp-el` で、セッションの有無、属性の優先順位と削除、EL リスナー、型変換、例外の伝播、解放時の出力を検証した。[独自ファクトリ](../tests/compare-jsp-factory.sh) と [例外の原因](../tests/compare-jsp-exception.sh) は Jakarta と旧 javax の両方で比較した。[JspWriter](../tests/compare-jsp-buffer.sh) のバッファ消去・書き込みと [EL の値式](../tests/fixtures/ElFactoryProbe.java) の評価も比較済み。JSP 4.0 の `jakarta.servlet.jsp` 直下の仮想クラス宣言は 12/12 型、94/94 メソッド・コンストラクター、18/18 フィールド。実行時の任意の EL 文字列の解析やメソッド式生成は残る。

**✅ JSP の出力バッファを比較済み。** [ページごとの JspWriter](../src/wasm/bytecode/servlet/page_writer.rs) は既定で UTF-16 の 8,192 単位を上限にし、必要になった分だけ配列を確保・拡張する。ページの `buffer` が `jsp-property-group` の既定値に優先する。[通常の JSP と JSPX](../tests/fixtures/jsp-dispatch) で補助文字、`none`、1,024 単位の境界、複数回の自動排出、`autoFlush="false"` 時のエラーページを Tomcat 11.0.27、コア Wasm、WASI HTTP で比較した。満杯時の自動排出だけでは Servlet の writer に flush を要求しない。不正な容量や競合する指定は事前変換で拒否する。[取り込み](../tests/fixtures/jsp-dispatch/writerInclude.jsp) は親のバッファを通し、`flush="true"` のときだけ先に親を flush する。タグ本文の取り込みは一時 writer に渡し、`c:set` の変数に含める。[Java の比較](../tests/compare-jsp-writer.sh) ではアプリ側が継承した `JspWriter` の保護フィールドと公開定数、`BodyContent` の親参照・消去・例外を確認した。

**✅ JSP の TLD 関数を事前解決して比較済み。** [ページの変換時](../src/wasm/http/servlet/descriptor/pages/tld.rs) に `web.xml` の対応付け、WAR 内の絶対パス、`WEB-INF` と対象 JAR の `META-INF` の URI 宣言から定義を選ぶ。実行時に TLD を探索せず、関数本体は式の評価時だけ呼び出す。[JSP](../tests/fixtures/pageFunctions.jsp) と [JSPX](../tests/fixtures/pageFunctions.jspx) で同名メソッドの選択、入れ子と null を、[JAR の比較ページ](../tests/fixtures/pageArchive.jsp) で URI と JAR パスによる参照、32 ビットを超える値、小数、引数の未指定を比較した。[型変換の比較](../tests/fixtures/pageTypes.jsp) では全プリミティブ型に加え、Integer の null と空文字、BigDecimal の小数桁、列挙型、String 配列、範囲外の文字列による変換失敗を確認した。未登録名、引数個数の相違、TLD の欠落は事前変換時に診断する。

**✅ カスタムタグの Java API をアプリから呼び出して比較済み。** [比較コード](../tests/fixtures/JspTagProbe.java) で `SimpleTagSupport` の本文の呼び出し、クラス・インターフェイスによる親検索、`TagAdapter` の親のキャッシュと未許可操作の例外、`TagSupport` の値の列挙、`BodyTagSupport` の開始・終了・解放を確認した。[実装](../src/wasm/bytecode/servlet/jsp_tags.rs) は初回の `setValue` で値を格納する Map を作る。最後の削除後は空の列挙、`release` 後は null を返す。[本文が空の SimpleTag](../tests/fixtures/pageTag.jsp) は WAR 内の TLD からハンドラーと属性の setter を事前解決し、ページごとに [PageContext](../src/wasm/bytecode/servlet/tag_context.rs) を共有する。ページ変数、リクエスト属性、出力先の共有と、[アプリ独自の PageContext](../tests/fixtures/ServletPageContext.java) のエラー属性の取得順を比較した。[固定本文](../tests/fixtures/pageRepeat.jsp) と [EL・JSTL を含む本文](../tests/fixtures/pageDynamic.jsp) は、ハンドラーが `JspFragment.invoke` を呼ぶたびに指定の Writer またはページ出力先へ描画する。短い固定文は共有実装を使い、それ以外は [ページ変換時にメソッドを生成](../src/java/compiler/emit/jsp/fragment.rs) する。本文が呼ばれなければ変数の更新も行わない。親タグ、[JSPX のループ変数](../tests/fixtures/pageDynamic.jspx)、`SkipPageException` による後続描画の停止を確認した。[動的属性と出力の取り込み](../tests/fixtures/pageDynamicCapture.jsp) は TLD の指定を確認し、宣言済みの setter と同じくページ上の順で実行する。

**✅ 従来型タグと本文の出力管理を比較済み。** [従来型タグ](../tests/fixtures/PageClassic.java) はページの変換時に継承関係を調べ、[共通の呼び出し処理](../src/wasm/bytecode/servlet/classic_tags.rs) で本文の省略・直接出力・反復、`BodyTag` のバッファ、`TryCatchFinally` の例外処理と終了処理を実行する。ハンドラーは使用ごとに作成する。[出力先の切り替え](../tests/fixtures/PageRepeat.java) では `pushBody` と `popBody`、初期容量 512 文字からの拡張、`include` のフラッシュ指定、`forward` を確認した。[タグ本文からの転送](../tests/fixtures/pageFragmentError.jsp) では通常出力時のページ終了と、外部 Writer 使用時に元の出力先を復元してから返す例外の原因を確認した。[JSP](../tests/fixtures/pageNamed.jsp) と [JSPX](../tests/fixtures/pageNamed.jspx) の独自タグはフラグメント以外の `jsp:attribute` を指定順に一度ずつ評価し、`jsp:body` はハンドラーが呼び出すときに評価する。属性の重複や順序違反はビルド時に診断する。Tomcat 11.0.27 とコア Wasm・WASI HTTP で通常 56 件、`jsp_precompile` 付き 7 件を各形式で比較した。

**独自タグからの EL 参照。** [ページの ELContext](../src/wasm/bytecode/servlet/tag_context/page_el.rs) は初回の `getELContext()` で生成し、同じページコンテキストで再利用する。[PageElTag](../tests/fixtures/PageElTag.java) でリクエスト属性の更新、未定義名のページスコープへの追加、暗黙オブジェクトの参照、読み取り専用のパラメーター、JavaBean の読み書きを扱う。`bash tests/compare-servlet.sh --jsp-el` で Tomcat 11.0.27 とコア Wasm・WASI HTTP の各 44 件と `jsp_precompile` 付き 7 件を比較した。最初の空の関数マッパーと、通常の EL 式の出力後の null を同じリクエストで確認した。単独の比較 WAR はコア Wasm が 22,060,508 バイト、変換が 10 秒。JSTL などを含む JSP タグ比較用 WAR で動的な解決を呼ぶとコア Wasm は 149,436,742 バイト、変換は 91 秒だった。ELContext の存在だけを調べる場合の試作値は 25,339,012 バイト、12 秒。この組み合わせでは 360 秒以内にサーバーが起動せず、応答の照合は未完了。動的な呼び出し先の削減が残る。

**✅ JSP タグファイルの事前展開を比較済み。** [WAR の .tag と .tagx](../tests/fixtures/jsp-files/pageFile.jsp) は `tagdir` と XML 名前空間から解決し、[TLD の tag-file](../tests/fixtures/jsp-files/pageFileJar.jsp) は宣言元の WAR または JAR から読み込む。タグごとのページ変数と呼び出し元の本文を分離する。相対パスの取り込み、入れ子、本文の反復と省略、型付き属性を Tomcat 11.0.27、コア Wasm、WASI HTTP で比較した。TLD 関数と既存の独自タグ、[名前付きフラグメント](../tests/fixtures/jsp-files/pageFileFragments.jsp) の反復と省略、`varReader`、[動的属性](../tests/fixtures/jsp-files/pageFileExtra.jsp) の有無まで含め、各形式で通常 66 件、`jsp_precompile` 付き 7 件を確認した。[変数の公開](../tests/fixtures/jsp-files/pageFileVars.jsp) と [本文が失敗する場合](../tests/fixtures/jsp-files/pageFileVarError.jsp) の比較では、`NESTED` の復元、`AT_BEGIN` と `AT_END` の反映、属性で指定した公開名とタグ内の別名を確認した。

**✅ JSP の `pageScope` 全体の参照と更新を比較済み。** [スコープの比較ページ](../tests/fixtures/scopes.jsp) では Map に動的に書き込んだ名前を通常の EL 式で読み、タグからの変更も保存済み Map で確認した。反復対象を開始時に複製し、ループ変数の追加や例外時の削除から分離する。Map 経由の削除は他のスコープの同名属性も消し、`c:remove scope="page"` はページ内だけを消す。Tomcat 11 とコア Wasm・WASI HTTP で EL 評価時の属性数（セッションあり 9 件、[なし](../tests/fixtures/objects.jsp) 8 件）と参照先を比較した。Map 全体、`pageContext` オブジェクト、または固定名の JSP 暗黙属性が必要なページに限り、描画ごとに Map を作る。`pageContext` は EL 用の読み取り専用 Map、出力先はページごとの `JspWriter`、EL 管理用属性はページ固有の識別用オブジェクトで表現する。独自タグからの `PageContext` 操作の対応範囲は上記の比較を参照。

**✅ EL の動的なページ変数参照と複数のヘッダー値を比較済み。** [比較ページ](../tests/fixtures/dynamicScope.jsp) で `${pageScope[param.key]}`、同じハッシュ値の変数名、非 ASCII 名、代入・削除・例外時のループ変数の後始末を確認した。上記の Map を使わないページでは、固定名だけならローカル変数を使う。動的参照がありページ変数を持つ場合だけ、描画ごとに配列を確保し、ビルド時に生成した名前検索処理を共有する。`headerValues` は同名のヘッダーを受信順に文字列配列で返し、ヘッダーがないときは空配列を返す。Tomcat 11、コア Wasm、WASI HTTP で照合し、変数が 0 個と 260 個のページも Java 8・11・17・21・25 向けに変換した。

**✅ EL の添字と連続するプロパティ参照を比較済み。** [Servlet](../tests/fixtures/ServletPageObjects.java) が渡したデータを [JSP](../tests/fixtures/objects.jsp) から参照し、Map の数値キーと文字列キー、リスト、プリミティブ配列と参照配列、Bean の配列プロパティ、`paramValues`、`fn:split`、計算したキーを Tomcat 11 と両 Wasm 形式で照合した。負数・範囲外・null の添字は null を返し、参照先が null のときは添字式を実行しない。[候補名の抽出](../src/java/compiler/emit/jsp/property.rs) を追加した。三項演算子の両枝がプロパティ名の文字列に限定できれば、添字による読み書きと `c:set` の候補に登録する。連続式は最後の値、代入は右辺を使う。候補の切り替え、選ばれなかった側の読み書き、参照先が null の場合の副作用を Tomcat 11.0.27 と両 Wasm 形式で比較した。実行時まで候補が分からない Bean のプロパティ名は残課題。

**ページ内の Java コードを事前変換する。** [JSP](../tests/fixtures/pageJava.jsp) と [JSPX](../tests/fixtures/pageJava.jspx) の宣言、式、スクリプトレットを [既存の Java コンパイラに渡す](../src/wasm/http/servlet/descriptor/pages/scripting.rs)。対象ページがあるときだけクラスパスを用意し、ページ宣言のフィールド、`jspInit`、`jspDestroy` をページ固有の基底クラスに持たせる。静的テキストを挟む Java コードは同一メソッドにまとめる。Tomcat 11.0.27、コア Wasm、WASI HTTP で初期化した値の参照、ループ内の出力、インポートした WAR 内の関数、ページ属性を照合した。[比較テスト](../tests/fixtures/compare_servlet.py) は同一ページを 2 回呼び出し、初期化 1 回、描画 2 回、停止時の破棄 1 回という順序まで検査する。EL やアクションをまたぐ Java のローカル変数と制御構文、タグ本体のスクリプトレットは未対応。`scripting-invalid` の指定は静的 include にも適用する。

**JSP の Bean アクションを事前変換する。** [単独の設定](../tests/fixtures/pageBean.jsp) は `jsp:useBean` の指定スコープを検索し、生成した場合だけ本文を実行する。パラメーターが空または未指定なら値を維持する。[一括設定](../tests/fixtures/pageBeanAll.jsp) は既知の Bean と親クラスに対象を絞り、リクエストのパラメーター順を保つ。単一値は同名パラメーターの先頭を、配列はすべての値を渡す。`value` で指定した EL の null は String 型の setter に渡す前に空文字へ変換する。Tomcat 11.0.27、コア Wasm、WASI HTTP で JSP・JSPX の出力を照合した。[ページ直下の Bean](../tests/fixtures/pageBeanLocal.jsp) は後続のスクリプトレットに宣言型で渡し、スコープから削除した後も Java のローカル変数は同じ参照を保持する。実行時にのみ分かる派生クラス固有のプロパティは残る。

**`jsp:useBean` の `beanName` の許可範囲を確認中。** Tomcat 11.0.27 で固定の `fixture.PageBean` と `${param.bean}` に同じ名前を渡し、どちらも新規生成後に初期値 4 を取得した。生成されたサーブレットはページのクラスローダーで `Beans.instantiate` を呼んだ後に `type` へキャストする。javawc の [Beans 実装](../src/wasm/bytecode/beans/factory.rs) も同名の `.ser` を優先し、見つからなければクラスを生成する。リクエスト値で復元や生成の対象を指定できるため、対応範囲の決定まで実装を保留する。

**✅ `jsp:setProperty` の名前付き属性を比較済み。** [JSP](../tests/fixtures/pageBeanNamed.jsp) と [JSPX](../tests/fixtures/pageBeanNamed.jspx) の `<jsp:attribute name="value">` を事前変換する。固定文字列は定数化し、EL や JSTL を含む本文は一度だけ評価する。空の本文は空文字を設定し、属性自体がないときだけ同名のパラメーターを参照する。`JAVAWC_JSP_CASES='^/(pageBean|namedDispatch)' bash tests/compare-servlet.sh --jsp-tags` で Tomcat 11.0.27 と通常 Wasm・WASI HTTP の各 32 リクエストを照合した。`tests/check-jsp.sh` で重複、誤った属性名、本文の混在、直接の `value` や `param` との併用を変換時に拒否することを確認した。

**✅ 型が分かる Bean と Cookie の動的なプロパティ名**　[比較ページ](../tests/fixtures/pageBeanDynamic.jsp) の `${item[param.key]}`、明示スコープでの参照、EL の代入と `c:set` に対応した。`jsp:useBean` の宣言クラスと親クラスの公開アクセサーから読み書き別に候補を生成する。[Cookie](../tests/fixtures/cookies.jsp) の候補は Servlet API の一覧に限定した。キーの式は一度だけ評価し、同名変数をリスト・配列・Map に置き換えた場合も添字とキーの型を保つ。`JAVAWC_JSP_CASES='^/(pageBean|cookies|assignment|objects|namedDispatch)' bash tests/compare-servlet.sh --jsp-tags` で Tomcat 11.0.27 と通常 Wasm・WASI HTTP の各 85 件を比較した。実行時まで型が分からない任意の Bean の動的なプロパティ名は残る。

**Bean の候補数と Wasm サイズの測定。** [測定スクリプト](../tests/measure-jsp-properties.sh) で Java 25 向けの同じページに対し、無関係な 64 クラスに `getLabel()` を追加した。動的な `${item[param.key]}` は 654,616 → 661,836 バイト（+7,220）、従来の固定名 `${item.label}` は 633,902 → 717,688 バイト（+83,786）。追加クラスのない場合は順に 605,108、584,389 バイト。動的キーには添字処理や複数のプロパティ候補も必要になるため、固定名を動的キーに置き換えない。固定名の候補を宣言型に絞る場合、同じスコープ変数が別の Bean に置き換わるケースに注意する。

**JSP の Bean 探索範囲を確認中。** 同一 CLI・同一 Servlet で添字のない比較ページは 8,276,296 B、`${items[0]}` の追加で 8,278,645 B。添字なしでも `${missing.name}` の追加で 20,608,520 B、`${missing.value}` で 20,603,740 B になった。WAR 全体から同名の getter を探すため、JSTL 実装 JAR の内部クラスも呼び出し候補になる。全ケースを含む WAR は 20,637,761 B、同じ WAR から JSTL 実装 JAR を外すと 869,067 B だった。JAR の除去は原因切り分けのための測定に限る。

**✅ EL の四則演算・剰余・文字列連結を比較済み。** [演算の比較ページ](../tests/fixtures/arithmetic.jsp) で単項マイナス、`+`・`-`・`*`・`/`・`div`・`%`・`mod`・`+=` を確認した。数値リテラル同士の演算はビルド時に計算し、整数の剰余で除数が 0 の場合は実行時の分岐と `c:catch` を維持する。動的な演算では比較式と数値変換を共有する。整数の桁あふれ、指数表記、欠損値、空文字列、ゼロ除算、ループと関数の引数を含む7リクエストを Tomcat 11 とコア Wasm・WASI HTTP の両方で照合した。任意精度の値を受け取る場合の処理は次項にまとめた。

**✅ EL のリスト・集合・マップのリテラルを比較済み。** [式をビルド時に解析](../src/wasm/http/servlet/descriptor/pages/collections.rs)し、評価のたびに ArrayList、HashSet、HashMap を生成する。[定数だけの式](../src/java/compiler/emit/jsp/collection.rs)では empty、fn:length、リストとマップの固定キー参照を計算し、コレクションを作らずに済む。Long と Double の区別、重複キーの上書き、null、未使用要素の例外を保つ。[比較ページ](../tests/fixtures/collections.jsp) と論理式・関数・反復を含む通常 28 件と jsp_precompile 付き 7 件はコア Wasm と WASI HTTP の両方で Tomcat 11.0.27 と一致した。

**✅ EL の任意精度演算と比較を照合済み。** [数値の変換と振り分け](../src/java/compiler/emit/jsp/wide.rs) は [Jakarta EL 6.0](https://jakarta.ee/specifications/expression-language/6.0/jakarta-expression-language-spec-6.0) 第1.7、1.9、1.25.3節に従う。通常の数値や文字列に限定できる式には任意精度の分岐を追加しない。型が実行時に決まる場合は生成した共通メソッドを通じてランタイムの BigDecimal と BigInteger を使う。[比較ページ](../tests/fixtures/objects.jsp) では加減乗除、剰余、単項マイナス、文字列と浮動小数点数の変換、2 の 53 乗を超える整数、ゼロ除算を検証した。BigDecimal の 2.00 と整数 2 は等値判定では異なり、大小比較では同じ値になる。Character の 0xffff は符号付き short を経由して -1 に変換する。不正な数値文字列の比較では原因なしの ELException、加算では NumberFormatException となることも確認した。コア Wasm と WASI HTTP の両方で Tomcat 11.0.27 と一致した。

**列挙型と文字列の大小比較は確認待ち。** Jakarta EL 6.0 第1.9.1節では文字列を含む大小比較は文字列順になる。一方、Tomcat 11.0.27 の ELProcessor は列挙定数 ZED と文字列 `'a'` の比較で、定数 a がない場合に ELException を送出した。第1.9.2節の等値判定では文字列を列挙型に変換する。

**✅ EL の代入と連続式を比較済み。** [代入と連続式](../src/wasm/http/servlet/descriptor/pages/assignment.rs) はビルド時に分解する。右辺を一度だけ評価し、`a = b = value` は右から更新する。セミコロンで区切った式は左から実行し、最後の値と型を保持する。[生成コード](../src/java/compiler/emit/jsp/assignment.rs) はスコープ指定のない既存属性を検索順に更新し、新しい名前はページに保存する。マップ、リスト、配列への書き込みは [ランタイム](../src/wasm/bytecode/servlet/el/resolver/index.rs) で共有し、固定名の Bean プロパティは既存の setter 選択を使う。三項演算子から候補を列挙できる場合は setter も事前に選ぶ。[比較ページ](../tests/fixtures/assignment.jsp) で短絡、例外、スコープの重複、null と重複キーを比較した。[Servlet のオブジェクト](../tests/fixtures/objects.jsp) を使い、Bean の更新と int[] への文字列の代入も確認した。

**EL の即時呼び出しラムダを事前変換。** [ラムダの仮引数](../src/wasm/http/servlet/descriptor/pages/lambda.rs) をビルド時に解決し、[生成メソッド](../src/java/compiler/emit/jsp/logical.rs) に実引数と本文が参照する外側の変数を渡す。ラムダオブジェクトを生成せず、未使用の引数も呼び出し時に左から一度ずつ評価する。[比較ページ](../tests/fixtures/lambdas.jsp) の入れ子、仮引数による同名変数の隠蔽、条件分岐、余分な引数、例外を含めて、代入、連結、コレクション、スコープ、Servlet のオブジェクトを比較した。通常 50 件と jsp_precompile 付き 7 件はコア Wasm と WASI HTTP の両方で Tomcat 11.0.27 と一致した。引数不足は呼び出した時点で ELException を送出する。渡した引数の副作用、c:catch による捕捉、短絡で呼び出されなかった場合を上記比較に含めた。[変換と診断のテスト](../tests/check-jsp.sh) も通過した。

**✅ 保存した EL ラムダの呼び出しを比較済み。** [生成処理](../src/java/compiler/emit/jsp/closure.rs) は `jakarta.el.LambdaExpression` の派生クラスに外側の仮引数を保存し、リクエストとページ変数は呼び出し側から渡す。[比較ページ](../tests/fixtures/closures.jsp) に変数への保存、引数・戻り値としての受け渡し、複数回の呼び出し、引数不足、呼び出し時点のページ変数の参照を追加した。コア Wasm と WASI HTTP のそれぞれで、Bean の候補選択と XSLT の簡略形式を含む通常 60 件と jsp_precompile 付き 7 件が Tomcat 11.0.27 と一致した。任意の Java 側 ELContext から JSP のスコープを解決する機能は含まない。

セッションを使わない単一 JSP の最小 WAR で、`${p=param.x;p}` は 406,170 B、`${p=param.x;(x->x)(p)}` は 406,359 B、`${p=param.x;f=x->x;f(p)}` は 420,251 B、`${p=param.x;f=x->y->x;g=f(p);g(2)}` は 425,294 B だった。いずれも同じ CLI によるコア Wasm の単発計測。

**✅ EL の大小比較と等値判定を比較済み。** [比較ページ](../tests/fixtures/comparisons.jsp) で `lt`・`le`・`gt`・`ge`・`eq`・`ne` と各記号を確認した。文字列同士は辞書順で比較し、数値を含む場合は整数と浮動小数点数を区別する。JSTL 関数の戻り値、ループの位置、スコープ変数の型を保持し、比較結果を条件分岐に直接渡す。64 ビット整数の上限付近、小数と指数表記、真偽値、空文字列、欠損値、厳密な不等号で左辺が null の場合の右辺の評価省略を Tomcat 11、コア Wasm、WASI HTTP で照合した。列挙型、独自クラスの型変換は残課題。

**✅ EL の短絡評価と条件式を比較済み。** [比較ページ](../tests/fixtures/logical.jsp) で括弧、`!`・`not`、`&&`・`and`、`||`・`or`、入れ子の `?:` を事前変換した。生成する分岐用メソッドには式が参照するページ変数とループ変数だけをリクエストに加えて渡す。選ばれなかった式の数値変換で例外が発生しないこと、選んだ式の例外を `c:catch` で捕捉できること、`null` と配列を `c:out`・`fn:length` に渡せることを Tomcat 11、コア Wasm、WASI HTTP で確認した。

**✅ JSTL の例外処理と Map・JavaBean への代入を比較済み。** [例外処理の比較ページ](../tests/fixtures/catching.jsp) で `c:catch` の入れ子、成功時のページ変数の削除、失敗前の出力と代入、ループ変数の後始末を確認した。[Servlet](../tests/fixtures/ServletPageObjects.java) から [JSP](../tests/fixtures/objects.jsp) へ渡したオブジェクトに対して `c:set target`・`property` を使い、Map の更新・削除、数値・真偽値・文字・配列の読み書き、オーバーロードの選択、捕捉した例外の `Throwable` 型引数への受け渡しを照合した。動的な Bean プロパティ名、独自の BeanInfo、一般の EL 型変換、例外のラップとメッセージの互換性は残る。

プロパティを参照するページがある場合に WAR の公開メソッドを一度調べ、名前に対応する getter・setter を直接呼ぶ。汎用リフレクションを使った試作では比較用コア Wasm が 135,273,280 バイトになり起動が 90 秒を超えたため、採用しなかった。同じ比較用 WAR で直接呼び出し版は 8,203,904 バイト、変換は 3 秒だった。型の比較を追加した最終版では 8,211,449 バイト、4 秒（デバッグ版 CLI の単発計測）。`tools/low-load bash tests/compare-servlet.sh --jsp-tags` は OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントで各 73 件が通った。既知のリダイレクト本文の差は個別に検査した。`tools/low-load bash tests/check-jsp.sh` で Java 8・11・17・21・25 向けの変換と診断を確認した。

**✅ JSP の取り込み・転送時のパラメーターを比較済み。** [通常の JSP と JSPX の比較ページ](../tests/fixtures/jsp-dispatch) で `jsp:include` と `jsp:forward` の子要素 `jsp:param` を事前変換した。名前は固定とし、[取り込み先](../tests/fixtures/jsp-dispatch/compositePath.jsp)・[転送先](../tests/fixtures/jsp-dispatch/compositePath.jspx) と値にはリテラルと複数の EL 式を混在できる。既存クエリーの後ろへ記述順に追加し、固定パスとエンコード不要な定数はビルド時に結合する。元のリクエストとの同名値の順序と取り込み後の復元は Servlet のディスパッチ処理に委ねる。リクエストの文字コードを使い、未指定なら ISO-8859-1 でエンコードする。UTF-8 明示時の非 ASCII 文字、未指定時の生クエリーと復号例外、空値、予約文字、動的パスを照合した。`flush="true"` でも引数の評価で例外が発生した場合はレスポンスを確定しない。

**✅ JSTL の URL 生成とパラメーターを比較済み。** [URL の比較ページ](../tests/fixtures/urls.jsp) の `c:url`・`c:param`・`c:redirect` を事前変換し、ランタイム側で URL を組み立てる。重複パラメーター、既存クエリーへの挿入順、入れ子、条件と繰り返し、UTF-8 と [ISO-8859-1](../tests/fixtures/urlLatin.jsp) の符号化、[セッション ID の付与](../tests/fixtures/urlSession.jsp)を確認した。`tools/low-load bash tests/compare-servlet.sh --jsp-tags` はコア Wasm と WASI HTTP コンポーネントで各 69 件が通った。リダイレクトは HTTP 302 と `Location` が一致した。本文は Tomcat 11.0.27 で空、javawc では転送先を示す平文のため別々に検査した。[Servlet 6.1 の sendRedirect](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/http/HttpServletResponse.html) が記載する短いハイパーテキストの説明を含め、本文の方針は確認中。不正な `context` の例外型を `JspTagException` に変更し、再検証待ち。標準の [URLEncoder](../tests/fixtures/UrlEncoderProbe.java) の結果は OpenJDK 8・11・17・21・25 と一致した。

**JSTL の整数引数を事前変換。** [ループ範囲](../tests/fixtures/iteration.jsp)、[substring](../tests/fixtures/functions.jsp)、[書式の桁数](../tests/fixtures/numbers.jsp)、[SQL の行範囲](../tests/fixtures/sqlQuery.jsp) は共通の [整数変換](../src/java/compiler/emit/jsp/functions.rs) を使う。定数なら int へ畳み込み、動的な値は実行時の型を保って [ElIndex.integerArgument](../src/wasm/bytecode/servlet/el/coercion.rs) に渡す。ページごとの index メソッドを削除した。Number は intValue()、文字列は整数として解析し、null と空文字は 0 とする。小数の文字列、範囲外の文字列、真偽値をループの引数に渡した場合は原因なしの ELException となる。リストの添字用変換とは真偽値の扱いが異なる。OpenJDK 25・Tomcat 11.0.27・JSTL 3.0.1 とコア Wasm・WASI HTTP でそれぞれ通常 29 件と jsp_precompile 付き 7 件が一致した。

**✅ JSTL の繰り返し処理を比較済み。** [繰り返しの比較ページ](../tests/fixtures/iteration.jsp) と [Servlet 属性の比較ページ](../tests/fixtures/objects.jsp) で `c:forEach`・`c:forTokens` を事前変換した。数値範囲はカウンター、配列は添字、Collection・Map・Iterator・Enumeration は逐次走査で処理する。`begin`・`end`・`step`、入れ子、区切り文字の連続、Map エントリー、本文実行時と終了後に残る要素数を比較した。`varStatus` の 8 プロパティはローカル変数から参照する。動的な負の begin・end と 0 以下の step は JSTL API 3.0.2 の LoopTagSupport に従い JspTagException を送出する。遅延式は残る。`tools/low-load bash tests/check-jsp.sh` で Java 8・11・17・21・25 向けの変換と不正な属性の診断を確認し、`tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントの各 60 件が一致した。

**Jakarta EL 6.0 公開 API の実装状況。** [ランタイム](../src/wasm/bytecode/servlet/el.rs) の仮想クラスファイルを Jakarta EL API 6.0.1 と照合し、35/36 型、216/227 メソッド・コンストラクターが一致した。[比較スクリプト](../tests/compare-el.sh) のメタデータ・例外、コンテキスト、リゾルバー、配列・リスト、ラムダ式、型変換、BeanNameResolver、ImportHandler、Optional、コンテキストからの型変換、数値・列挙型変換、レコード、Bean 名の解決、静的フィールド、Bean のプロパティ、配列変換、静的・インスタンスメソッド、独自 Bean、式ファクトリー、ELManager の 21 ケースは Tomcat 11.0.27 の EL 実装と比較済み。レコードのアクセサーが送出した例外は根本原因を比較した。API 6.0.1 と同じく直接の原因に元の例外を設定し、Tomcat が残す InvocationTargetException は外す。メソッド参照の配列、ラムダ引数の入れ子、評価通知、Map、ResourceBundle、複数のリゾルバーによる null の解決を含む。[添字の変換](../src/wasm/bytecode/servlet/el/resolver/index.rs) は JSP とリスト・配列リゾルバーで共用する。JSP は各 Wasm 形式で通常の 33 件と jsp_precompile 付きの 7 件を比較済み。[ImportHandler](../src/wasm/bytecode/servlet/el/imports.rs) はコンテキストごとに遅延生成し、スレッドのコンテキストクラスローダーで解決する。[比較用クラス](../tests/fixtures/elimports/Deferred.java) の静的初期化はフィールドの初回アクセスまで行わない。`ELProcessor` と、`ExpressionFactory` で文字列から値式・メソッド式を生成する処理が残る。

[ELManager と StandardELContext](../src/wasm/bytecode/servlet/el/standard.rs) はローカル Bean、追加リゾルバー、標準または委譲先のリゾルバーの順で解決する。[比較用アプリ](../tests/fixtures/ElManagerProbe.java) で Bean の更新・削除、関数と変数の登録、インポート、評価通知、委譲元と委譲先のコンテキスト情報の共有を検証した。

[BeanNameELResolver](../src/wasm/bytecode/servlet/el/resolver/bean_name.rs) で名前の解決と新規作成を比較済み。レコードの公開メソッド検索を Record の派生型と継承元の引数なしメソッドに絞った。[比較ケース](../tests/fixtures/ElRecordProbe.java) は既定メソッド・静的メソッド・getClass を追加した状態で 3,067,521 バイトになり、出力は Tomcat 11.0.27 と一致した。変更前は追加ケースなしで約 39 MiB。サイズは JAVAWC_REPORT_SIZE=1 で確認できる。

[StaticFieldELResolver](../src/wasm/bytecode/servlet/el/resolver/static_field.rs) は公開静的フィールド、静的メソッド、コンストラクターを実装中。引数型の指定があれば完全一致を探し、候補の絞り込みに JavaBeans のオーバーロード解決を再利用する。可変長引数は要素ごとに ELContext で変換する。暗黙の型変換が必要な候補間の優先順位は未対応。[静的フィールド](../tests/fixtures/ElStaticFieldProbe.java) は API 6.0.1、Tomcat 11.0.27、Wasm で一致した。[メソッド呼び出し](../tests/fixtures/ElStaticInvokeProbe.java) は [公開仕様](https://jakarta.ee/specifications/expression-language/6.0/apidocs/jakarta.el/jakarta/el/staticfieldelresolver) に従い、インスタンスメソッドしかない場合は MethodNotFoundException とする。API 6.0.1 では NullPointerException になる。呼び出し失敗時の propertyResolved は Tomcat と同じ true を現在の比較対象とする。固定長・可変長の呼び出しは Wasm と Tomcat で一致した。静的メソッドとコンストラクターを両方含む比較例は 39,959,957 バイトで、対象がコンパイル時に絞れない場合のサイズが課題。

[BeanELResolver](../src/wasm/bytecode/servlet/el/resolver/bean.rs) は JavaBeans の Introspector から記述子を取得し、読み書きと型の照会に使う。通常の自動探索ではインスタンス化される型の公開 getter と setter に呼び出し先を絞る。独自の BeanInfo が見つかる場合と、クラスファイルに setReadMethod・setWriteMethod の参照や文字列がある場合には、引数なしの読み取りと引数 1 個の書き込みで任意の名前を許す。[メソッドの引数変換](../src/wasm/bytecode/servlet/el/resolver/invoke.rs) は静的呼び出しと共用する。[プロパティ比較](../tests/fixtures/ElBeanPropertyProbe.java) と [Bean の呼び出し](../tests/fixtures/ElBeanInvokeProbe.java) は API 6.0.1 と Tomcat 11.0.27 で一致した。両方とも Wasm で一致した。プロパティの比較例は従来の測定で 40,652,498 バイト、絞り込み後の測定で 15,535,639 バイト。[独自 BeanInfo](../tests/fixtures/ElCustomBeanProbe.java) の readText と replaceText も Tomcat 11.0.27 と Wasm で一致した。この場合は 41,260,882 バイトで、動的な呼び出し先が多い場合のサイズ削減が残る。

[配列の型変換](../tests/fixtures/ElArrayCoercionProbe.java) は変換不要なら元の配列を返す。異なる型は変換先の要素型で新しい配列を作り、スカラー用の変換処理を再利用する。プリミティブとラッパーの相互変換、入れ子、空配列、変換失敗後の propertyResolved は API 6.0.1、Tomcat 11.0.27、Wasm で一致した。

**確認待ち** [ExpressionFactory.newInstance()](https://jakarta.ee/specifications/expression-language/6.0/apidocs/jakarta.el/jakarta/el/ExpressionFactory.html) の探索順はサービス登録、JRE の lib/el.properties、システムプロパティ、既定実装。Tomcat の EL JAR は META-INF/services/jakarta.el.ExpressionFactory に org.apache.el.ExpressionFactoryImpl を登録する。ランタイム提供の API と別名の実装クラスを選択する仕組みなので、同名クラスの優先規則だけでは JSP の式の事前展開と評価結果の一致を保証できない。

[OptionalELResolver](../src/wasm/bytecode/servlet/el/resolver/optional.rs) は値があれば取り出して現在のリゾルバーに委譲し、空なら解決済みの null とする。[ELContext.convertToType](../src/wasm/bytecode/servlet/el/coercion.rs) はアプリの型変換を優先し、解決済みの null を保持する。正常時と例外時のどちらも propertyResolved を呼び出し前の状態に戻す。基本型、ラッパー、文字列への変換を比較した。独自 ExpressionFactory への委譲は残る。

[ELContext の API](https://jakarta.ee/specifications/expression-language/6.0/apidocs/jakarta.el/jakarta/el/ELContext.html) に関して、Jakarta EL API 6.0.1 単独と Tomcat 11.0.27 では、リスナー未登録時の null と空リスト、通知時の IllegalArgumentException の伝播と後続通知に差がある。読み取り専用 Map への書き込み失敗時の原因、整数配列への Integer の代入でも差を確認した。RecordELResolver のアクセサーが投げた例外は、API 6.0.1 では ELException の直接の原因になり、Tomcat では InvocationTargetException を挟む。比較では両者の根本原因を検査する。参照先の方針を確認中。

**JSTL と EL の回帰比較。** 通常の Wasm と WASI HTTP のそれぞれで 89 リクエスト、さらに `jsp_precompile` の通常描画 7 件が合格した。対象は `JAVAWC_JSP_CASES="xmlTags|objects[?](sql|filterXml)|xmlTransform|parseDate|numbers|requestEncoding|formatLocale|imports[.]jsp|arithmetic[.]jsp|logical[.]jsp|dynamicScope[.]jsp|cookies[.]jsp|objects[?]k="` で絞り込める。参照実装と意図的に異なるケースには独立の期待値を使う。

**JSTL の追加比較。** Java 25 と Tomcat 11.0.27 で、ループ状態・絶対 URL・Formatting・XML 変換・SQL 検索と更新を選択した比較が Core Wasm と WASI HTTP のそれぞれ 63 件で一致した。加えて各 7 件で `jsp_precompile` の通常描画を確認した。対象は `JAVAWC_JSP_CASES='importRemote|objects[?]sql|xmlTransform|loopStatus|objects[?]field|numbers|parseDate|messages|bundleLocale'` で絞り込める。件数はトランザクションの追加前のもの。

**JSTL Core の追加実装。** [状態オブジェクトの受け渡し](../tests/fixtures/loopStatus.jsp) では `LoopTagStatus` を Bean に渡し、別名と動的キーから同じ状態を読む。直接のプロパティ参照は従来のローカル変数を使う。オブジェクト参照や動的ページ属性を扱う場合は、空でないループにつき 1 個を再利用し、終了時と例外時に `var` と `varStatus` のページ属性を削除する。

[`c:import` のローカル取り込み](../tests/fixtures/imports.jsp) は Servlet ディスパッチで本文を分離する。文字出力とバイト出力のバッファは使う方だけを確保する。[絶対 URL](../tests/fixtures/importRemote.jsp) は実行時に `URLConnection` で開き、明示文字コード、Content-Type の charset、ISO-8859-1 の順に選ぶ。固定の URL または式の固定部分で判定できれば、必要な取得処理だけを生成する。`varReader` のスコープ終了、例外、ページからの直接復帰でリーダーを閉じる。外部 URL の比較にはループバックの HTTP サーバーを使う。ローカルの静的ファイルを同じページで繰り返し取り込むと、Tomcat では最後の取り込みが直接本文に出て `var` が空になった。javawc は `var` に格納する。比較では元のバイト列から期待値を計算し、変数内に一度だけ現れることを検証する。参照側の直接出力は記録し、それ以外の本文・ステータスは比較する。

**✅ JSTL 本文の入れ子と出力先を比較済み。** [入れ子の比較ページ](../tests/fixtures/capture.jsp) で `c:set` と `c:out` の本文に条件分岐、代入、削除、同名タグを含めた。`c:set` は本文の評価後に代入し、`c:out` は値が null で既定値がないときだけ本文を実行する。短い固定文字列は変換時に前後の空白を除き、式が 1 つなら直接評価する。複数の出力は入れ子ごとにバッファへ書き込む。本文内の `jsp:include` は本文の出力先に取り込み、`jsp:forward` は元ページの処理を終了する。出力を破棄するタグ本文からの転送は未対応。`tools/low-load bash tests/check-jsp.sh` で Java 8・11・17・21・25 向けの変換と不正なタグの診断を確認し、`tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントの各 55 件が一致した。

**✅ JSTL の変数の設定・削除とスコープ探索を比較済み。** [変数の比較ページ](../tests/fixtures/scopes.jsp) で `c:set`・`c:remove` と `c:if` の `var`・`scope` を事前変換した。修飾のない名前はページ・リクエスト・セッション・アプリの順で探索する。スコープ指定を省いた null 代入と削除、空文字、式を含む本文の空白除去、判定結果の本文からの参照を照合した。`requestScope`・`sessionScope`・`applicationScope` 全体を変数に保存しても、属性の追加・上書き・削除は Servlet と Map の双方から見える。件数の増減、反復中の値、`c:set target` での更新と null による削除を確認した。[セッションなしのページ](../tests/fixtures/dynamicScope.jsp) では `sessionScope` の読み取りでセッションを作らない。Map 経由で値を書き込むと HTTP セッションが作られるが、そのページのセッション属性は引き続き空になる。`tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントを比較した。タグの変数名とスコープは静的に確定するものに限る。

**✅ JSTL の条件分岐を比較済み。** [条件分岐ページ](../tests/fixtures/conditions.jsp) で入れ子の `c:if`・`c:choose`、最初に一致した `c:when`、`c:otherwise`、分岐間の空白、条件付き転送、文字列と null の等値判定を Tomcat と比較した。再実行は `tools/low-load bash tests/compare-servlet.sh --jsp-tags`。

**✅ Servlet 属性を使う JSTL と EL を比較済み。** [Servlet](../tests/fixtures/ServletPageObjects.java) から [JSP](../tests/fixtures/objects.jsp) に転送し、`requestScope`・`applicationScope`・`paramValues` の値を型のまま扱う。`fn:length` で配列・List・Map を数え、Iterator・Enumeration が消費されることを確認した。`fn:join` は String[]・Object[]・int[] と複数値パラメーターを比較した。`empty` では長さ 0 の参照型配列とプリミティブ配列を区別する。`tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP コンポーネントの各 36 件が一致した。

**JSTL 関数の定数計算を追加。** [固定引数の検索・切り出し・置換・分割後の長さと結合](../src/java/compiler/emit/jsp/functions/constants.rs) は UTF-16 単位の位置と Integer の型を維持する。サロゲートペアの途中で区切る場合、文字列の同一性が観測される場合、大きな置換結果は実行時処理を残す。[関数](../tests/fixtures/functions.jsp)、[算術](../tests/fixtures/arithmetic.jsp)、[比較](../tests/fixtures/comparisons.jsp)、タグ、XML 変換を含む通常 43 件と jsp_precompile 付き 7 件は両 Wasm 形式で Tomcat 11.0.27 と一致した。数値文字列・空文字・null の演算、浮動小数点の比較、定数判定による分岐の削減を含む。

**XML エスケープの共有を上記 2 形式で比較済み。** 定数だけの `fn:escapeXml` と `c:out` をページに直接出力するときは隣接する固定文字列とまとめる。動的な値は [JstlFormat.escapeXml](../src/wasm/bytecode/servlet/escape_xml.rs) に渡す。置換対象がなければ入力を返し、必要な場合は出力長を求めて UTF-16 配列を一度確保する。旧実装はページごとにヘルパーを生成し、5 回 String.replace を呼んでいた。

**✅ JSTL Functions の 16 関数を文字列式・分割結果で比較済み。** [関数の比較ページ](../tests/fixtures/functions.jsp) と [Bean を使うページ](../tests/fixtures/objects.jsp) を `tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27 とコア Wasm・WASI HTTP の両方で比較した。関数の入れ子、範囲外の添字、補助文字、空文字（空文字 1 個）と区切り文字だけの入力（0 個）の違いを確認した。`fn:split` は呼び出しごとに `String[]` を返す。`c:set`、`c:forEach`、`empty`、添字、`join`、`length` で扱え、Bean の setter が書き換えた要素は保存済みの配列だけに反映される。`fn:length(fn:split(...))` は `StringTokenizer.countTokens()` を使い、結果配列を作らない。一般の EL 型変換は残る。

**✅ JSP の複合属性と JSTL の `c:out`・`fn:escapeXml` を比較済み。** 新旧の Core・Functions URI と静的 include 内のタグ宣言を解決する。[複合属性の比較ページ](../tests/fixtures/composite.jsp) で、単独の EL 式は配列などの型を維持し、複数の式や固定文字列を含む値では null を空文字列として左から一度ずつ評価することを確認した。定数を事前にまとめ、長い属性も式の個数に比例してスタックが深くならないよう変換する。`tests/check-jsp.sh` で 300 個の式を連結した属性を Java 8・11・17・21・25 向けに変換した。動的な `escapeXml` は本文の実行前に評価する。同じページの XML エスケープ処理を共通化し、固定の false では呼び出しを省く。

**✅ JSPX の JSTL Core と Functions を比較済み。** `jsp:root` 内の [Jakarta 名前空間](../tests/fixtures/tags.jspx) と [旧名前空間](../tests/fixtures/legacyTags.jspx) を URI で解決し、通常の JSP と同じ変換処理でタグの入れ子と関数を扱う。XML の文字参照、`jsp:text` 内の空白、CDATA、複数値パラメーターを確認した。Java 8・11・17・21・25 向けの変換時に、宣言範囲外の関数接頭辞や `choose` の外の `when` を拒否する。

**✅ JSPX のリテラル要素と XML 宣言を比較済み。** [`jsp:root` 内の要素](../tests/fixtures/markup.jspx) と [XHTML を直接ルートにしたページ](../tests/fixtures/document.jspx) を事前変換する。要素名、名前空間、固定属性、空要素、XML 宣言、`jsp:output` の DOCTYPE をビルド時に文字列化し、実行時は EL 式と JSTL の分岐・反復を処理する。属性内の固定部分は XML エスケープし、式の結果はそのまま出力する。既定の応答形式は `text/xml` で、`jsp:root` 省略時は既定で XML 宣言を付ける。要素の入れ子は 128 段までとした。

**✅ JSP と JSPX の動的要素を比較済み。** [通常の JSP](../tests/fixtures/element.jsp) と [JSPX](../tests/fixtures/element.jspx) の `jsp:element` に直接指定する属性、`jsp:attribute`、`jsp:body` を事前変換する。要素名と属性が固定ならタグをビルド時に文字列化する。動的な場合は名前付き属性の本文を記述順に評価してから `omit` を判定し、開始タグ全体が完成してから書き込む。本文中の変数変更が終了タグの名前に反映されること、空の本文、`trim`、属性評価中の例外、属性の出力順を確認した。

**✅ 取り込み・転送先を指定する名前付き属性を比較済み。** [通常の JSP の取り込み](../tests/fixtures/namedDispatch.jsp) と [JSPX の転送](../tests/fixtures/namedDispatch.jspx) で `<jsp:attribute name="page">` と `jsp:body` を事前変換する。固定のパスは定数化し、動的な本文は引数の評価前に一度だけ実行する。本文で設定した変数の参照、同名の引数、予約文字、名前付き属性の重複や本文位置の誤りを確認した。

**✅ JSTL Formatting の `fmt:requestEncoding` を比較済み。** [通常の JSP](../tests/fixtures/requestEncoding.jsp) と [JSPX](../tests/fixtures/requestEncoding.jspx) の新旧 URI を解決し、Servlet の文字コード設定に事前変換する。POST 8 件で明示指定、既存の文字コード、セッションの保存値、既定の ISO-8859-1、セッション無効時の参照、未対応の文字コード、パラメーター取得後の再指定を検証した。再指定の 2 件は復号済みの値が共通で、Tomcat は表示名だけを変更する。javawc では [Servlet の仕様](https://jakarta.ee/specifications/webprofile/11/apidocs/jakarta/servlet/ServletRequest.html#setCharacterEncoding(java.lang.String)) に従い表示名も維持する。未対応の文字コードを `JspTagException` で包み、原因も両 Wasm 形式で比較済み。

**✅ JSTL Formatting の `fmt:setTimeZone` を比較済み。** [JSP](../tests/fixtures/setTimeZone.jsp) と [JSPX](../tests/fixtures/setTimeZone.jspx) で新旧 URI、4 スコープの設定キーと変数への保存、地域 ID、固定オフセット、空値・不明な ID の GMT への解決、既存の `TimeZone` の共有を検証した。EL で `ID`・`rawOffset` の読み書きと `DSTSavings` の読み取りに対応する。参照側の JSTL が `ZoneInfo` への反射呼び出しで失敗する場合も、javawc は公開 API の `TimeZone.setRawOffset` を直接呼び出す。両者の更新結果を個別に検査する。

**✅ JSTL Formatting の `fmt:formatDate` と `fmt:timeZone` の基本動作を比較済み。** [JSP](../tests/fixtures/formatDate.jsp) と [JSPX](../tests/fixtures/formatDate.jspx) で `Date` の表示、変数への保存と null 時の削除、固定・動的パターン、日付・時刻・両方のスタイルを検証した。タイムゾーンは明示指定、最も内側の `fmt:timeZone`、ページ・リクエスト・セッション・アプリケーションの設定の順に参照する。米国英語、日本語、言語指定なしの計 12 件で、入れ子を抜けた後の設定復帰やロケール未決定時の `Date.toString()` を照合した。`tools/low-load bash tests/compare-servlet.sh --jsp-tags` で OpenJDK 25・Tomcat 11.0.27・Jakarta Tags 3.0 を参照し、コア Wasm と WASI HTTP のそれぞれで 217 件の比較と 7 件の通常描画テストを通過した。

**✅ XSLT の簡略形式を比較済み。** [JAXP の比較コード](../tests/fixtures/XmlLiteralStylesheetProbe.java) と [JSTL の比較ページ](../tests/fixtures/xmlTransform.jsp) で、出力要素に XSLT 名前空間の `version="1.0"` 属性を付ける形式を扱う。文書ルートに一致する暗黙のテンプレートとしてコンパイルし、属性値テンプレート、反復、XPath を通常のスタイルシートと共有する。明示的な照合規則のないスタイルシートでは、既定の規則で子ノードを順にたどる。OpenJDK 25 と Templates の再利用、[空白の扱い](ISSUES_OpenJDK.md)、既定規則、名前空間のない version 属性の拒否を照合した。JSTL の DOM 結果から属性と本文を読むケースも Tomcat と両 Wasm 形式で一致した。

**JSTL XML と JAXP の共通処理を追加。** [JSP](../tests/fixtures/xmlTags.jsp) と [JSPX](../tests/fixtures/xmlTags.jspx) の `x:parse`、`out`、`set`、`if`、`choose`、`when`、`otherwise`、`forEach` を DOM と XPath に変換する。XPath の変数はビルド時にスコープを解決し、値を実行時に束縛する。[変換タグ](../tests/fixtures/xmlTransform.jsp) の `x:transform`、`x:param` は [JAXP と共通](../tests/fixtures/XmlStylesheetProbe.java) の変換器を使う。外部エンジンを加えず、スタイルシートの読み込み時に命令と XPath を解析して再利用する。OpenJDK 25 と恒等変換・StAX・XSLT 1.0 の基本テンプレート、条件・反復、文字列引数、DOM・XML 出力を比較済み。属性値テンプレート、数値・真偽値、コンパイル済み命令だけを共有する `Templates` も OpenJDK 25 と一致した。JSP と [JSPX のテキスト出力](../tests/fixtures/xmlTransform.jspx) は Tomcat と一致した。変数を起点にしたノード集合で DOM 文書を引き継ぐ修正を両出力形式で確認した。`x:forEach step="2"` は [Jakarta Tags](https://jakarta.ee/specifications/tags/3.0/tagdocs/x/foreach) に従い先頭から1、3番目を処理する。比較先の Tags 3.0.1 が2、3番目を返す差はテストで区別する。名前付きテンプレート、変数、`with-param`、複数の単純パターン、`apply-templates` のモード別選択・引数、SAXSource の XMLFilter は OpenJDK 25 と一致した。`copy-of` の要素・属性・スカラー複製、`xsl:copy` と `@*|node()` による恒等変換、明示的なテンプレート優先順位も OpenJDK 25 と一致した。`xsl:element` と `xsl:attribute` の動的な名前と値、コメント、処理命令、複数キーの数値 `xsl:sort` は OpenJDK 25 と比較済み。要素名の名前空間を指定した場合と同名の接頭辞を局所的に再定義した場合は DOM でも照合した。[`x:parse` のフィルター](../tests/fixtures/xmlFilter.jsp) は両 Wasm 形式で比較済み。明示的な SAX リーダーのイベントは XML 検証と同じ DOM 構築処理に渡す。外部参照はアプリの URIResolver を先に呼ぶ。解決しなかったときは OpenJDK と同様に JAXP の設定を適用し、Wasm の実行環境で許された範囲でファイルや URL を開く。[テンプレート照合](../src/runtime_cli/archive/structured/dom/transform/stylesheet/pattern.rs) の親子パス、絶対パス、名前空間付きの要素名とワイルドカードは OpenJDK 25 と一致した。テンプレート名・モードの名前空間、変数・引数のノード集合の直接参照、相対パス、比較、count・string・not は OpenJDK 25 と比較済み。通常の XPath パスと変数起点のパスで、述語内のノード集合変数を比較する[処理](../src/runtime_cli/archive/structured/dom/transform/stylesheet/expression.rs)を追加した。親ごとに前段の絞り込み結果を使って position() と last() を評価し、OpenJDK 25 と同じ `BC:AD:4:5` を得た。述語内の current() は式の評価開始ノードを保持し、OpenJDK 25 と同じ `b=2:a=13:c=:` を得た。外部スタイルシートと document() の進捗は以下にまとめる。

**XSLT の外部参照。** [設定の比較](../tests/fixtures/XmlStylesheetAccessProbe.java) で、OpenJDK 8・11・17・21 は secure-processing が初期状態で無効、25 は有効であることを確認した。外部スタイルシートと DTD のアクセス設定は 5 版とも既定で `all`。明示的に secure-processing を有効にすると未指定のプロトコルは空になり、無効に戻しても空のままになる。ファクトリー作成時のシステムプロパティと API で明示した値を優先する。[外部モジュール](../src/runtime_cli/archive/structured/dom/transform/stylesheet/modules.rs) と [ゲスト側の読み込み](../src/wasm/bytecode/documents/transform/access.rs) で xsl:include、xsl:import、document() の読み込みを実装した。[外部スタイルシート](../tests/fixtures/XmlStylesheetModulesProbe.java) は URIResolver と相対参照、入れ子の基準 URI、テンプレートの優先順位、ファイルの許可・拒否を照合した。[document()](../tests/fixtures/XmlStylesheetDocumentProbe.java) は実行した分岐でのみ URI を解決する。同じ変換内では結果を再利用し、次の変換では取り直す。以上の比較は OpenJDK 8・11・17・21・25 で一致した。Java 8 だけ Templates から Transformer を作る際にファクトリーの URIResolver を引き継がない。[xsl:apply-imports](../tests/fixtures/XmlImportProbe.java) は現在のモードを維持し、現在のテンプレートが所属するスタイルシートのインポート先だけを検索する。入れ子と兄弟の import、Java 8 の URIResolver の引き継ぎを含め 5 版で一致した。

**XSLT の参照先と Wasm の制限。** [URL の比較](../tests/compare-xml-stylesheet-urls.sh) では親と子のディレクトリに同名の XML を置き、include と import で読み込んだ式がその式を定義したモジュールを基準に解決されることを調べる。ローカル JAR の `jar:file:` に必要な JAXP の許可は `file`。`XSLT_HTTP=1` で [ループバック HTTP の比較](../tests/fixtures/compare_xml_stylesheet_http.py) も実行する。JAXP が通信を許可していても Wasm の `JarURLConnection` はリモート JAR の取得を拒否する。この点は OpenJDK との差異として維持する。OpenJDK 8・11・17・21・25 と通常ファイル、ローカル JAR、HTTP の結果と HTTP のリクエスト順が一致した。5 版すべてで Wasm の `jar:http:` はリクエストを一度も送信せず拒否した。

**XSLT の複数文書。** [JAXP・XSLT の総合比較](../tests/compare-xml-transform-adapters.sh) は 5 版で計 49 件が一致した。Java 8 では Java 11 からの Source.isEmpty を使う 1 件を対象外とした。[複数 URI の比較](../tests/fixtures/XmlDocumentSetProbe.java) は OpenJDK 8・11・17・21・25 と一致した。document() の第 2 引数が空のノード集合なら読み込みを行わず、要素があれば先頭ノードの文書を基準にする。第 1 引数のノード集合に同じ URI が複数あっても読み込みと出力は一度だけ行う。キー、述語、採番、copy-of は文書ごとのノードを使い、絶対パスは主入力から評価する。同じ document() に渡されたノード集合から未取得の URI を重複なく取り出し、入力順に Java 側で解決する。その集合を読み終えてから取得済み文書を再利用して変換を先頭から再評価する。別の式で新しい URI が必要になれば再評価が発生する。異なる URI を多数使う場合の性能は未測定。外部文書での `level="any"` は [OpenJDK の例外](ISSUES_OpenJDK.md) に合わせる。`from="/"` は `VerifyError`、省略または不一致で文書境界まで達した場合は `ArrayIndexOutOfBoundsException` を原因とする `TransformerException` を送出する。正常系と例外の型・原因を 5 版で照合した。

**[xsl:number](../src/runtime_cli/archive/structured/dom/transform/stylesheet/numbering.rs) の文書順と桁区切りを比較済み。** 単一階層・複数階層・文書順の採番、単純な count と from、value、ゼロ埋め・英字・ローマ数字、桁区切りを扱う。並べ替え前の兄弟順を変換ごとに索引化し、level="any" は同じ count と from に対して文書を一度だけ走査する。グループをまたぐリセットと桁区切りの出力は OpenJDK 25 と同じ `[01][02][03][01]1,234,567` になった。count と from は複数名の選択、親子パス、属性条件も扱う。単純な名前は走査中に照合し、パスと述語は変換ごとに該当ノードを索引化する。複合条件の採番は OpenJDK 25 と同じ `2/1:3/2:1/1:3/2:` になった。lang、letter-value の属性値テンプレート、ギリシャ文字、アラビア・インド数字、属性を起点とする level="any" を実装した。OpenJDK に合わせ、書式の先頭文字から数字やアルファベットの範囲を決める。属性の走査は起点、count、from のいずれかが属性に関係する場合だけ行う。StreamSource は入力順、DOMSource は DOM の属性順で採番する。両経路と追加書式を OpenJDK 8・11・17・21・25 と比較済み。count と from を省略した場合は Transformer ごとに level 別の明示値を記憶し、[OpenJDK の採番](ISSUES_OpenJDK.md) に合わせる。

**XSLT 1.0 のテンプレートと出力の拡張。** [比較プログラム](../tests/fixtures/XmlStylesheetProbe.java) を Java 8・11・17・21・25 向けに実行し、対応する OpenJDK と照合した。再利用時の位置述語、空要素の引数の真偽値、明示値が次の採番に影響する挙動、複数の値で検索した key() の count() は [OpenJDK 5 版で再現した動作](ISSUES_OpenJDK.md) に合わせる。[再現コード](../tests/fixtures/OpenJdkXsltIssues.java) を通常の差分テストに加えた。属性の選択順を内部 ID に依存しないように修正した。再現コードと比較プログラムの両方で、上記 4 点、処理命令の対象名による照合、属性の文書順を含む出力が 5 版とも一致した。[JSTL の XML 変換](../tests/fixtures/xmlTransform.jsp) を含む 14 件と jsp_precompile の通常描画 7 件は両 Wasm 形式で一致した。

- 属性・位置による絞り込み、子孫パス、引用符内に縦棒を含むマッチを扱う。複雑なパターンだけを XPath に変換し、候補が現れたときに一度だけ評価する。通常の照合結果は変換ごとに分離する。末尾の子ステップに単一の数値位置述語がある場合は、同じ Transformer 内で初回の親と子の位置を再利用する。ノード集合変数の連続した述語は各段階で位置と件数を計算し直す。
- [文字列の並べ替え](../src/runtime_cli/archive/structured/dom/transform/stylesheet/sort.rs) は対象 Java 版の Collator と照合表を共有する。lang、data-type、order の属性値テンプレートを呼び出し元で評価し、各キーを元の位置で計算する。数値と文字列の混在、同順位の入力順、英語とスウェーデン語の照合は OpenJDK 25 と同じ `DCEBA:CDEAB:EDCBA` になった。case-order の upper-first と lower-first は二次強度までの照合で同順位のときだけ文字位置を調べ、最初の大小文字の差を比較する。英語の大小文字、アクセント、降順、トルコ語の I の比較結果は OpenJDK 8・11・17・21・25 と一致した。
- [xsl:key](../src/runtime_cli/archive/structured/dom/transform/stylesheet/keys.rs) は入力ごとに初回検索時に索引を作る。key() と generate-id() を組み合わせたグループ化では、先頭のノードだけを選ぶためにグループ全体を複製しない。同じ Transformer で 2 文書を順に変換し、グループの出力は OpenJDK 25 と一致した。属性自体を対象とする match は OpenJDK と同様に受理し、子孫軸に含まれない属性は索引に登録しない。要素を対象に use で属性を参照する場合は通常どおり登録する。ノード集合の検索で 2 回以上ヒットすると、同じ検索値が繰り返された場合も [OpenJDK と同様](ISSUES_OpenJDK.md) に直接の count(key(...)) は重複除去後の件数より 1 大きくなる。
- [空白処理](../src/runtime_cli/archive/structured/dom/transform/stylesheet/space.rs) は strip-space、preserve-space、xml:space を評価し、元の DOM を変更せず XPath と copy-of に同じ除外対象を渡す。
- [属性セット](../src/runtime_cli/archive/structured/dom/transform/stylesheet/sets.rs) は前方参照を解決し、循環を変換前に検出する。個別指定の属性は属性セットの値を上書きする。
- [結果ツリー断片](../src/runtime_cli/archive/structured/dom/transform/stylesheet/fragment.rs) は変数・テンプレート引数の本文を一度だけ生成する。copy-of は構造を保ち、文字列が必要になった時点でテキストを取得する。空要素だけを含む断片は変数のままなら真、テンプレート引数では文字列値が空なので偽になる。

**JSTL SQL の検索・更新を比較済み。** [更新タグ](../tests/fixtures/sqlUpdate.jsp) の `sql:setDataSource` はアプリから渡された `javax.sql.DataSource` を指定スコープに保存する。`sql:update` ではタグ属性または本文の SQL を使用し、`sql:param` と `sql:dateParam` は評価順に `PreparedStatement.setObject` へ渡す。日時は JDBC の Date・Time・Timestamp に変換する。実 DB への書き込みを避け、[JDBC の呼び出し記録](../tests/fixtures/ServletPageObjects.java) で比較する。[検索タグ](../tests/fixtures/sqlQuery.jsp) と [ResultSupport](../src/wasm/bytecode/servlet/sql_result.rs) は結果の実体化を共有する。[JSTL API 3.0.2 と比較](../tests/compare-jstl-result.sh) し、列名の大小文字、SQL NULL、行セットを閉じた後の参照を確認した。列名と列番号で読み出せる結果を作り、開始位置を飛ばして件数上限を超えたか判別する。[トランザクション](../tests/fixtures/sqlTransaction.jsp) の接続共有・固定の分離レベル・コミット・ロールバックは通常の Wasm と WASI HTTP の両方で比較済み。[URL から作る接続先](../tests/fixtures/sqlSource.jsp) は指定ドライバーが接続を返さなければ DriverManager に委譲する。接続取得を含む WAR の変換時に、同梱のタグ実装が使う `ByteArrayInputStream` の保護フィールドが未対応だった。[サブクラスでの読み書き](../tests/fixtures/PushbackInputStreamProbe.java) は OpenJDK 25 と一致した。`java.sql.Driver` の実装型で引数なしの公開コンストラクターを持つ公開具象クラスだけを探索する。共有レジストリの JDBC ドライバーと解除コールバックは、定義元のクラス ID が一致したときだけ WAR 内の実装を呼ぶ。直接接続、登録ドライバーへの委譲、ユーザー指定なしを両 Wasm 形式で比較済み。分離レベルの定数は変換時に JDBC の整数値に置き換え、式は接続前に評価する。行範囲、空の SQL、ステートメント失敗時の原因保持も比較済み。文字列による指定は `java:comp/env` から検索し、NamingException の場合だけカンマ区切りの接続設定にフォールバックする。文字列の接続設定と不正な項目数を両 Wasm 形式で比較済み。単独の検索・更新で接続に失敗した場合は原因をメッセージに含める。トランザクションでの接続取得・開始・コミット時の SQLException は [ランタイム側](../src/wasm/bytecode/servlet/sql_control.rs) で JSP 例外の原因として保持する。分離レベルが変わらなければ設定・復元を省略する。ロールバックで SQLException が発生した場合は自動コミットを再開せず元の例外を保って接続を閉じる。接続取得・コミットの失敗時の原因と復元順序をトランザクションで比較済み。単独の接続失敗は原因が null であることとメッセージを両 Wasm 形式で比較済み。

**JSTL Formatting の事前変換を追加。主要ケースを比較済み。** [日時](../tests/fixtures/parseDate.jsp)、[数値](../tests/fixtures/numbers.jsp)、[メッセージ](../tests/fixtures/messages.jsp) と対応する JSPX で、`fmt:setLocale`、`fmt:parseDate`、`fmt:formatNumber`、`fmt:parseNumber`、`fmt:bundle`、`fmt:setBundle`、`fmt:message`、`fmt:param` の比較ケースを追加した。固定の種別・スタイル、本文だけで確定する入力とキーは変換時に解決する。EL による種別・スタイル、リクエストのロケール、条件付き引数は実行時に評価する。[バンドルの選択](../tests/fixtures/bundleLocale.jsp) では明示ロケール、未設定ならリクエストの言語候補を順に照合し、フォールバック設定とルートを参照する。`LocalizationContext` のコンストラクター 3 種と取得メソッド 2 種をランタイムに追加し、EL のバンドル参照は `getObject` で値の型を保持する。日時・数値の解析失敗は `ParseException` を原因とする `JspException` に変換し、両 Wasm 形式で比較済み。[日時・数値のロケール選択](../tests/fixtures/formatLocale.jsp) は設定値、またはリクエストの言語順に利用可能なロケールと照合し、見つからない場合に fallbackLocale を試す。標準のロケール表を言語で索引化し、独自の書式プロバイダーが有効ならサービス別の一覧を使う。標準プロバイダーでの 6 件は両 Wasm 形式で比較済み。[共通の診断処理](../src/wasm/bytecode/servlet/format_locale.rs) は、解析対象のロケールと独立して既定言語から英語・日本語の診断文を選ぶ。日付・数値の解析失敗、動的な type・dateStyle・timeStyle の不正値、formatNumber に数値に変換できない文字列を渡した場合のメッセージを比較対象に加えた。EL の入力は再評価しない。OpenJDK 25・Tomcat 11.0.27・JSTL 3.0.1 と、繰り返しの不正範囲を含む 40 件、`JAVAWC_JSP_LANGUAGE=ja` で解析ロケールを決められない場合を含む 35 件がコア Wasm・WASI HTTP のそれぞれで一致した。各実行で jsp_precompile 付き 7 件も通常描画した。`tests/check-jsp.sh` で変換と不正タグの診断を確認した。

**確認待ち** `jsp:param` の `value` を `jsp:attribute` で指定した場合、Tomcat 11.0.27 の生成コードは通常の属性で行う URL エンコードを省き、値を直接クエリーに連結する。値の中の `&` で引数が分かれるため、この書式の扱いは保留中。

**✅ WAR 変換時の JSP 事前コンパイルを一部実装。** [Rust のページ解析](../src/wasm/http/servlet/descriptor/pages.rs) と [クラスファイル生成](../src/java/compiler/emit/jsp.rs) でページごとの HttpServlet を生成する。生成クラスはメモリ上の JAR としてクラスパスに追加し、アプリと同じ Wasm にリンクする。Java ソースの生成や javac、Jasper は不要。Tomcat と Jasper は比較試験でだけ利用する。原文は ServletContext のリソースとして保持する。

- `bash tests/check-jsp.sh` は Java 8・11・17・21・25 で WAR を変換し、静的 include の欠落・循環・ルート外の参照、スクリプト禁止設定、閉じていないスクリプトレットと未対応の EL 式の診断位置を検査する。静的 include は同時に 64 ファイル、ページごとの展開量は 16 MiB まで。
- `bash tests/compare-servlet.sh --jsp-only` と `--jsp-pages` は同じ WAR を Tomcat 11.0.27 と通常の Wasm、WASI HTTP コンポーネントで実行する。Java 25 で JSP のみの WAR は 31 件、コントローラー付き WAR は 33 件、各出力形式で計 64 件の応答が一致した。別途、両 WAR と両出力形式で `jsp_precompile` の有無や値を変え、計28件で通常描画と同じ応答を確認した。JAR 内の JSP、JSPX、ウェルカムページ、前後の断片、独自拡張子、動的転送、取り込み、内部ページへの直接アクセス拒否も含む。参照サーバーにだけ Jasper、EL と ECJ が必要。取得先と設定は [JSP の互換性試験](COMPATIBILITY.md#jsp-compilation) を参照。
- **✅ EL のコンテキスト参照と Servlet 属性を比較済み。** `initParam` と `applicationScope` の参照に加え、`pageContext` の `request`、`response`、`session`、`servletConfig`、`servletContext` に続く固定名のプロパティーを Servlet API の呼び出しへ直接変換する。この参照だけではページ変数用 Map を作らない。ドット記法と引用符付き添字に対応し、整数・真偽値は式の評価時に型を保持する。[変換テスト](../tests/check-jsp.sh) は [getter 一覧](../src/java/compiler/emit/jsp/servlet_properties.rs) の69件を Java 8・11・17・21・25 向けにリンクした。実行時は GET と POST、値の欠落、転送・取り込み時の属性変更のほか、[変数経由の参照と HTTP ステータスの演算](../tests/fixtures/scopes.jsp)、[条件式内の参照](../tests/fixtures/dynamicScope.jsp)、[転送先での URI とセッションなしの null](../tests/fixtures/objects.jsp) を Tomcat 11 とコア Wasm・WASI HTTP で比較した。
- **EL の定数式を事前に展開。** [文字列連結](../tests/fixtures/arithmetic.jsp) は文字列・整数・真偽値・null の組み合わせを畳み込む。浮動小数点の文字列化は Java に委ね、クラスファイルの定数長を超える可能性がある場合は元の連結を残す。[条件演算と短絡評価](../tests/fixtures/logical.jsp) は条件が真偽値・文字列・null と確定した場合だけ不要な分岐を削る。選ばれない式も構文検査する。[比較式](../tests/fixtures/comparisons.jsp) は整数同士、UTF-16 コード単位での文字列同士、真偽値の等価判定と null 定数の比較も事前評価する。Java 25 の参照環境で比較・算術・論理式、XML 変換と Servlet 属性を含む 38 件と jsp_precompile 付きの 7 件を両 Wasm 形式で比較済み。
- **✅ EL の定数と文字列の空判定** null、真偽値、符号付き64ビットの整数、引用文字列は変換時に出力文字列を決める。引用符の中の `}` は文字として読み、区切りと同じ引用符とバックスラッシュのエスケープを処理する。添字の文字列にも同じ規則を使い、不正なエスケープや閉じていない式はビルド時に診断する。`${empty param.name}` など文字列を返すプロパティは毎回値を読み、欠落または空文字列なら true にする。`not empty` と `!empty` は真偽値を反転する。リテラルに対する空判定はビルド時に計算し、null と空文字列だけを空とする。連続する固定テキストは合計512バイトまで束ねる。動的な式、include アクション、forward をまたいで結合しない。`q}x` をキーにしたリクエストパラメーターの取得を含め、Java 25 向けの通常 Wasm・WASI HTTP の応答を各40件比較した。JSP 変換だけを切り替え、同じ静的断片を200回取り込む WAR を変換すると、Wasm は286,627→284,679 B、call 命令は5,173→4,394個になった。
- [残課題「JSP の事前変換」](#todo-jsp)。以下の初回応答時間は Tomcat での試作値。

### 1. 初回応答への効果と javawc での動作確認

同じ JSP を Tomcat 11.0.27 上で動的にコンパイルした場合と、JspC で生成したクラスと URL マッピングを WAR に追加した場合で比較した。ページは UTF-8、`session="false"` とし、`<%@ include file="/WEB-INF/banner.jspf" %>` で日本語の見出しを取り込み、`${param.name}` でリクエストごとに名前を表示する。

| Tomcat 上での処理 | 初回に JSP を変換 | ビルド時に JspC で変換 |
| --- | ---: | ---: |
| 対象ページへの初回 GET | 436.2 ms | 20.3 ms |
| 同じページの反復 GET | 0.96 ms | 0.91 ms |

OpenJDK 25.0.2、ループバック HTTP で各方式を5回ずつ別プロセスで起動し、順序を交替した。別 URL に1回アクセスした後、対象ページの初回応答を本文の受信まで計測した。反復 GET はさらに10回予熱し、30回の中央値を取った。表は各5組の中央値。起動時間とビルド時間は含まない。初回の待ち時間を約416 ms削減できた。定常時の差は小さく、この数値は javawc の速度向上率には換算できない。

**javawc への接続で確認したこと。** JspC の生成クラスとマッピングだけを加えた WAR は、現行の javawc で `org/apache/jasper/runtime/HttpJspBase` が見つからずコンパイルに失敗した。生成コードは `JspFactory`、`PageContext`、`JspWriter`、EL 評価にも依存する。リポジトリ外の試作では、この1ページの出力処理を通常の `HttpServlet` に変換し、JspC のマッピングを使って javawc でコンパイルした。

- **公開ページ。** GET・POST・HEAD・OPTIONS の計10件で、HTTP ステータス、Content-Type、本文が Tomcat の動的 JSP と一致した。パラメーターの未指定、空値、同名複数値、日本語と絵文字も含む。
- **内部ページ。** 別の試作では JSP と JSPF の原文を除き、コントローラーから `/WEB-INF/view.jsp` に `forward` または `include` した。6件の応答が一致し、同じパスへの外部からの直接 GET は404になった。いずれも core Wasm と WASI HTTP コンポーネントの両方で確認した。[残課題「JSP の事前変換」](#todo-jsp)。

### 2. WAR の変換と実行の境界

1. **配備設定を統合して対象を決める。** [JSP 設定と Servlet 登録](../src/wasm/http/servlet/descriptor.rs) と [WAR・内包 JAR のリソース選択](../src/wasm/http/servlet/binary_resources.rs) を使い、`.jsp`、`.jspx`、`jsp-property-group` が指定するパス、`<jsp-file>` を解決する。内部転送専用のページも対象とする。断片やタグファイルは依存先として扱い、自動的に公開しない。
2. **ビルド時にページを翻訳する。** 静的テキスト、ページ指令、静的 include、単純な EL 式を Rust で解析する。試作で使った特定の生成ソースの書き方に依存しない。静的 include はファイルごとに文字コードを解決して展開する。ページ、取り込み先、設定、タグライブラリ記述子、参照クラスの依存関係を記録し、変更時には影響するページを再生成する。
3. **アプリ固有の処理だけをリンクする。** 描画関数と固定文面をアプリ側に持たせ、ページの実行環境、EL の型変換や名前解決、タグの呼び出し、バッファ処理はランタイムで共有する。ページのパスから関数を引く表は Servlet の経路選択に組み込み、明示マッピングの優先順位、フィルター、アクセス制御、ウェルカムファイルを維持する。`jspInit` と `jspDestroy` は Servlet の生存期間に合わせる。
4. **動的な遷移はコンパイル済みの対象から選ぶ。** `<jsp:include>` と `<jsp:forward>` はパスが定数でも[既存のディスパッチ処理](../src/runtime_cli/binary_servlet/dispatch.rs)を経由し、パラメーター、ラッパー、属性、出力順を保つ。実行時にパスが決まる場合も同じ表を使う。未登録の JSP をリクエスト中に翻訳しない。対応できない構文は対象ファイルと元の行番号を示してビルド時に報告する。ページの更新は再ビルドと再配備で反映する。

### 3. 定常時の最適化と互換性

- **出力をまとめる。** 隣り合う固定文面を結合し、出力文字コードが確定し、独自 Writer やラッパーの動作に影響しない場合だけ符号化済みのバイト列を[応答バッファ](../src/runtime_cli/binary_servlet/response_output.rs)に渡す。`JspWriter` のバッファ上限、`autoFlush`、明示的な flush、例外時の消去と応答確定の境界をまたいでまとめない。
- **EL の解析を事前に済ませる。** `${param.name}` は標準の解決規則が使える場合に限り、パラメーター取得と未指定時の空文字列変換に下げる。Bean の型と解決先が確定する場合は getter を直接呼ぶ。独自の `ELResolver`、動的な型、スコープの違いが関与するときは、解析済みの式をランタイムで評価する。JSTL、カスタムタグ、スクリプトレットは実行順・副作用・例外を照合しながら段階的に追加する。
- **原文の保持と実行を分ける。** 現行の `ServletContext.getResourceAsStream` 等から参照できる原文は既定で保持し、[リソース参照](../src/runtime_cli/binary_servlet/context_resources.rs)の互換性を保つ。HTTP で JSP 原文を静的配信しない。原文を省く場合はリソース参照や一覧への影響を明示する。
- **次の比較。** [既存の Servlet 比較試験](../tests/compare-servlet.sh) に、設定の競合、静的 include 先だけの変更、動的 include、セッション、エラーページ、タグの後処理を加える。実際の WAR でページ数を増やし、ビルド時間、Wasm・AOT サイズ、起動から最初の応答までの時間、定常時の p95 とピーク RSS を別々に測る。

## 49. String と Charset で Rust の変換処理を共有し、既知の文字コードは直接指定する

**文字コードごとの変換処理をランタイムに一つずつ持ち、最終結果の型に合わせて入口を分ける。** `String` と `byte[]` の相互変換には直接の入口を残す。`ByteBuffer` や `CharBuffer` が必要な場合は `Charset` API の内側で同じ変換処理を呼ぶ。この構成なら Java の呼び出し方を変えずに、文字列変換のためだけに作る中間バッファと、アプリごとの実装の重複を減らせる。

### 1. String と Charset の変換経路

[string_encode と string_decode](../src/wasm/bytecode/documents/streams.rs) は組み込み文字コードなら既に Rust の [TextEncode と TextDecode](../src/runtime_cli/archive/structured/output.rs) を呼ぶ。`Charset.encode/decode` を経由するのは独自の Charset サブクラスを使う経路である。標準6種類の正規名はスタック上の `char[]` のコピーから判定する。定数名を指定した符号化・復号と、組み込みの Charset インスタンスを渡す変換には第3項の文字コード ID を使う。

変換処理の共通化前に、次の2例を同じ JAR で OpenJDK 25.0.2 と javawc で実行した。表の数値は結果の UTF-16 コード単位数。

| 入力バイトと文字コード | OpenJDK の `new String(bytes, cs)` | javawc の同じ呼び出し | javawc の `cs.decode(ByteBuffer.wrap(bytes))` |
| --- | ---: | ---: | ---: |
| `ED A0 80`、UTF-8 | 1 | 3 | 1 |
| `D8 00 00 41`、UTF-16BE | 1 | 2 | 1 |

UTF-8 の例では Java は3バイトまとめて U+FFFD に置換する。UTF-16BE の例では上位サロゲートと後続の非下位サロゲートを合わせて4バイト消費する。`TextDecode` と `ByteArrayOutputStream.toString` の該当経路を [decode_replacing](../src/runtime_cli/archive/decoder.rs) と [Java 用の不正入力処理](../src/runtime_cli/archive/decoder/charset.rs) に揃えた。正常な区間を一括変換し、検査に失敗したら未確定の入力から同じ規則で再開する。[String の置換規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html)

**✅ String と Charset の変換を Java 8・11・17・21・25 で比較済み** `bash tests/compare-runtime.sh --charset-conversion` の出力は各 OpenJDK と一致した。上表の2例は `new String` と `ByteArrayOutputStream.toString` のどちらも U+FFFD 1個になった。[比較アプリ](../tests/fixtures/CharsetConversionProbe.java) では、標準6種類と Windows-1252 について、全バイト値、全 UTF-16 コード単位、単独サロゲート、BOM、不正な末尾、各512件の疑似乱数列を比較する。UTF-16 の文字として現れる U+FFFE は OpenJDK 8・11 では不正入力となり、17・21・25 ではそのまま残る。先頭の BOM によるバイト順の選択とは区別し、コンパイル対象に応じて復号用の Wasm インポートを選択する。

**✅ UTF-32・UTF-32BE・UTF-32LE の変換を Java 8・11・17・21・25 で比較済み** `bash tests/compare-runtime.sh --utf32` と `--charset-conversion` で、名前と別名、先頭 BOM、分割入力、バッファ不足、読み取り専用出力、不正な符号位置、単独サロゲート、Reader・Writer の動作を照合した。Java 25 では `StandardCharsets` の3定数が名前検索と同じインスタンスを返す。文字コードの登録総数は Java 8 が170件、その他の対象リリースが173件。

**✅ UTF-32 の XML 自動判定を Java 8・11・17・21・25 で比較済み** [SAX と StAX の比較アプリ](../tests/fixtures/Utf32XmlProbe.java) はバイト順2種類、XML 宣言5種類、先頭 BOM の有無、一括入力と1バイトずつの入力を組み合わせた40通りを検査する。自動判定では BOM 付き入力を拒否する。BOM なしで符号化方式の指定がない場合は `ISO-10646-UCS-4` と判定し、1ワードから1個の Java `char` を返す。SAX の `InputSource` で UTF-32BE または UTF-32LE を明示すると補助文字を保持する。UTF-32BE の BOM を自動判定した場合の例外は Java 8 で `MalformedByteSequenceException`、ほかの対象リリースで `SAXParseException` となる。StAX は読み取った文字列、判定した文字コード、入力を拒否したかを比較し、例外の発生位置とメッセージはこの試験の対象外とする。

### 2. Charset API の最適化だけで十分か

同じ結果型まで変換して比較した。符号化は `cs.encode(s)` から残りの全バイトを新しい `byte[]` へ取り出す場合と `s.getBytes(cs)`、復号は `cs.decode(ByteBuffer.wrap(bytes)).toString()` と `new String(bytes, cs)` である。いずれも第46節の配列一括転送と共通の高速な変換処理を使う。

| 処理（1回当たり） | 最適化した Charset API 経由 | String の直接経路 | 直接経路で文字コードも解決済み |
| --- | ---: | ---: | ---: |
| ASCII 8文字を UTF-8 に符号化 | 1.31 µs | 0.61 µs | 0.44 µs |
| UTF-8 から ASCII 8文字を復号 | 1.06 µs | 0.76 µs | 0.61 µs |
| 日本語4,096文字を UTF-8 に符号化 | 19.98 µs | 6.73 µs | 6.57 µs |
| UTF-8 から同じ日本語を復号 | 8.60 µs | 5.22 µs | 5.03 µs |
| 日本語4,096文字を UTF-16 に符号化 | 8.37 µs | 2.05 µs | 1.60 µs |
| UTF-16 から同じ日本語を復号 | 2.30 µs | 1.89 µs | 2.05 µs |

[Charset の便利メソッド](../src/wasm/bytecode/documents/streams/charset_transfer.rs) には変換器の生成、エラー動作の設定、NIO バッファの確保が残る。特に UTF-8 の日本語は初期容量に収まらず、拡張と変換の再開が起きる。最終結果が配列や文字列なら直接変換する価値がある。呼び出し元が NIO バッファをそのまま使う場合は表の取り出し費用が発生しないため、API 内部の最適化を優先する。最終列は Rust 側に種類を事前指定し、同じ Wasm のまま名前の読出しと検索だけを省いた試作。短い入力で効果があり、長い入力では常に速くなるとは限らない。

**効果の内訳。** 日本語4,096文字の `getBytes(UTF_8)` は現行の419 µsから配列の一括転送だけで9.08 µs、変換処理の変更で6.73 µsになった。`getBytes(UTF_16)` は同じ順で421 µs、12.77 µs、2.05 µs。まず転送を改善し、次に中間文字列を省く。一方、絵文字と漢字と ASCII が混ざる UTF-8 の復号は一括転送だけの6.91 µsから試作で7.97 µsに悪化した。混在入力では正常な UTF-8 を検証して直接 UTF-16 に展開する経路も残し、入力の偏りで方式を切り替える。

**✅ UTF-8 復号の自動選択** [復号器](../src/runtime_cli/archive/decoder/charset.rs) は UTF-8 検証後、先頭の3バイト文字が32文字以上続く場合にその区間を1文字1単位で UTF-16 に展開する。残りは `encoding_rs` に渡す。最初の2文字のいずれかが3バイトでない場合は連続長を調べない。純粋な3バイト列の出力用バッファは入力バイト数の3分の1の要素数で済む。不正入力のエラー長と分割入力の未確定部分は従来どおり処理する。OpenJDK 8・11・17・21・25 で3バイトに符号化される全61,440文字の往復、閾値の前後、異なる文字幅の末尾、不正入力後の再開を比較した。

x86-64 Linux で現行の `encoding_rs` と変換関数を `rustc -O` でコンパイルし、入力の検証と出力確保を含む Rust の処理時間を交互に11回ずつ測り、3組の中央値を比較した。日本語4,096文字は 6.96 µs から 6.56 µs、日本語4,095文字の後に絵文字と ASCII が続く場合は 6.88 µs から 6.52 µs、`日🙂a` の1,536回繰り返しは 10.20 µs から 10.12 µs だった。短い入力や混在入力全般の高速化は見込まない。[アプリでの再測定](../tests/measure-utf16-transfer.sh) は文字列生成と結果の一部の読み出しを含む。

### 3. ビルド時と実行時の役割

**実装済み。** [リンク時の判定](../src/wasm/bytecode/link.rs) で `String.getBytes(String)`、`String(byte[], String)`、`String(byte[], int, int, String)` に渡す名前が32コード単位以内の定数なら、対象 Java 版の[登録表](../third_party/encoding_rs/src/java/charsets.rs) から正規名と別名を解決する。UTF-8、UTF-16・UTF-16BE・UTF-16LE、US-ASCII、ISO-8859-1、UTF-32・UTF-32BE・UTF-32LE の9種類は既存の文字コード ID を [TextEncodeKnown または TextDecodeKnown](../src/runtime_cli/archive/structured/output.rs) に渡す。復号の処理は配列全体と範囲指定の2通りを生成し、同じ形式では文字コードが異なっても処理を共有する。呼び出しごとの名前の読み取りと検索を省き、引数評価、null 検査、新しい配列の生成を維持する。独自プロバイダーを宣言した配備物、対象版の登録表にない名前、動的な名前は通常の経路を保つ。

`bash tests/compare-runtime.sh --charset-strings` の[定数名の比較](../tests/fixtures/ConstantEncodingProbe.java) で正規名、別名、対象版で扱いが変わる `default`、不正なサロゲート、返却配列の独立性を検査する。`--charset-provider` はプロバイダーを同梱、マニフェスト参照、名前付きモジュールの3通りで確認する。

以前の UTF-8 専用変換の計測では、`"日本abc".getBytes("UTF-8")` の試験用 Wasm で `java-charset-name` の import が消え、116,312 B から 115,644 B に縮小した。同じ開発版ランタイムで新旧を交互に実行し、2,000回ずつの計測で予熱後の中央値は 26.1 µs から 7.83 µs／回になった。

**文字コード ID の効果。** `tests/measure-lowering.sh` の `encoding-id` と `encoding-alias` で短い文字列を2,000回ずつ符号化した。第43節の走査と同じ比較条件で、UTF-16LE の正規名は12.42 µsから9.31 µs、別名 `UnicodeLittleUnmarked` は21.46 µsから9.13 µsになった。アプリ Wasm はそれぞれ118,435 Bから118,432 B、119,119 Bから118,459 B。複数の文字コードを使う `ConstantEncodingProbe` では、文字コード別の処理が増えて124,829 Bから125,294 Bになった。

**組み込み Charset の再利用。** `StandardCharsets` や `Charset.forName` が返す組み込みインスタンスでは、別名集合を作るまで既存のキャッシュ欄に WasmGC の `i31ref` で ID を格納する。フィールドは増えない。`aliases()` を呼ぶと同じ欄に集合を保存し、以降の変換は従来の経路を通る。独自サブクラスには同じ名前でも ID を付けない。`bash tests/compare-runtime.sh --charset-id` で[動的な指定](../tests/fixtures/CharsetIdProbe.java)と[定数名の復号](../tests/fixtures/ConstantDecodingProbe.java)を検査する。

`tests/measure-lowering.sh` の開発版ランタイムで UTF-16LE の短い入力を2,000回ずつ変換した。CPU を固定し、新旧の順序を入れ替えた3組の中央値で、`charset-id-encode` は19.40 µsから10.33 µs、`charset-id-decode` は20.35 µsから10.15 µsになった。アプリ Wasm はそれぞれ134 B、142 B増えた。`charset-after-aliases` は組によって優劣が変わり、高速化は見込まない。

定数名の復号 `encoding-decode-name` は別名 `UnicodeLittleUnmarked` を指定した6バイトの範囲で15.91 µsから4.95 µsになった。比較したアプリ Wasm は123,391 Bと123,309 B。通常経路と直接変換で範囲検査を共通化し、範囲外は `StringIndexOutOfBoundsException` を返す。Java 8・11・17・21・25 の5世代で上記2件の出力が一致した。

1. **定数と動的な Charset を分ける。** `StandardCharsets` の定数と対象 JDK で組み込みと確定する名前・別名は、[既存の文字コード ID](../third_party/encoding_rs/src/java/charset_decoder.rs) に解決する。動的な Charset でも組み込みインスタンスに ID を保持し、解決を一度にする。独自実装を名前だけで置換しない。プロバイダーの呼び出しとキャッシュ、既定文字コード、クラス初期化、引数の評価順、null・範囲・未対応名の例外を保つ。
2. **変換規則を共有する。** まず UTF-8、UTF-16、UTF-16BE、UTF-16LE、US-ASCII、ISO-8859-1 を対象にする。ASCII と Latin-1 は範囲検査後に一括で幅を変換する。UTF-8 は [encoding_rs の変換関数](https://docs.rs/encoding_rs/latest/encoding_rs/mem/) と3バイト文字の連続区間を使い分ける。UTF-16 系はペアを検証し、必要なバイト順に直接書く。UTF-16 の BOM、空入力、固定エンディアンでの先頭 U+FEFF、単独サロゲートに対する符号化先ごとの置換を照合する。第44節の修正 UTF-8 は別形式として扱う。Java 22 で定数が加わった UTF-32 系は、対応するリリースでのみ定数を公開する。[Charset の BOM 規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/charset/Charset.html) · [StandardCharsets](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/charset/StandardCharsets.html)
3. **一括変換と逐次変換を区別する。** `String` 用には正しい長さの新規配列を返す。[Encoder](../src/runtime_cli/archive/decoder/encoder.rs) と [Decoder](../src/runtime_cli/archive/decoder/step.rs) は入力範囲と出力の空き容量を渡し、消費量と出力量を受け取る。変換可能な連続区間を共有し、`REPORT`・`REPLACE`・`IGNORE`、独自の置換列、`position`・`limit`・`capacity`、読み取り専用バッファ、分割入力、BOM 状態、`flush` と `reset` は各 API が管理する。アプリが途中のバッファを観測できないと証明できた場合だけ、変換と取り出しを一つにまとめる。[CharsetEncoder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/charset/CharsetEncoder.html) · [CharsetDecoder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/charset/CharsetDecoder.html)

**✅ 実装済み** 組み込みの `CharsetDecoder` は一括・逐次ともに WasmGC の入力範囲を直接参照する。例えば 1 MiB の ASCII 入力を 1 Ki 文字ずつ取り出すとき、各回の残り全体をコピーすると累計 512.5 MiB になる。今回の変更でこの入力用コピーは不要になる。出力配列と、Java 側でバッファを準備するコストは含めていない。`CharsetEncoder` は置換バイト列の妥当性検査時にその配列を直接参照する。

**✅ 逐次符号化の入力コピー削減** [CharsetEncoderStep と canEncode](../src/runtime_cli/archive/decoder/encoder.rs) は [with_i16_range](../third_party/wasmtime/src/runtime/gc/enabled/arrayref.rs) で WasmGC の `char[]` を参照する。参照は GC を停止したコールバック内に限定し、非整列またはビッグエンディアン環境ではコピーする。置換列は8バイトまでスタックに退避する。文字配列を持たないバッファビューでは Java 側で入力範囲を準備する処理が残る。

開発版の同じ Wasm で ASCII 65,536文字を UTF-8 に変換し、出力256バイトごとに再開した。入力の累計コピー量は計算上 16,842,752 B から 0 B になり、7回の中央値は 70.13 ms から 7.99 ms に短縮した。16文字を1,000回変換した中央値は 27.32 ms から 23.74 ms になった。変更前後を順に測った参考値で、累計コピー量は保持メモリとは異なる。[再測定用スクリプト](../tests/measure-utf16-transfer.sh) では進捗とエラーの確認を加え、予熱2回後の5回の中央値を出す。

**✅ バッファ境界の比較** [CharsetBoundaryProbe](../tests/fixtures/CharsetBoundaryProbe.java) は標準6種類、UTF-32 系3種類、BOM 付き3種類の符号化・復号について、入力分割、出力の空き、エラー処理3種類、再開、消費位置、出力内容を比較する。OpenJDK 8・11・17・21・25 で各6,678通りが一致した。ISO-8859-1 は入出力とも配列を公開する場合だけ、出力満杯時に次の不正文字の判定より `OVERFLOW` を優先する。文字列入力と直接バッファ出力も個別に照合した。

**✅ 登録済みの全文字コードの逐次変換** [CharsetStreamSweep](../tests/fixtures/CharsetStreamSweep.java) を `tools/low-load bash tests/compare-runtime.sh --charset-conversion` に追加した。出力の空き0・1・2・4・8、エラー処理3種類を組み合わせて、入力を途中で区切ったとき、再開したとき、`flush` 後の変換結果・入出力位置・内容を比較する。復号専用の2種類では符号化を行わない。OpenJDK 8 は170種類で5,070件、11・17・21・25 は各173種類で各5,160件が一致した。Java 8 の未登録の `x-COMPOUND_TEXT` は対象外。全種類に共通の入力例であり、文字コードごとの全状態や不正列の網羅は意味しない。Java 25 で差が出た102種類の単バイト変換器にも ISO-8859-1 と同じ配列経路の判定順を適用した。

逐次復号では入力と書き込み可能な出力にそれぞれ16要素以上残っているとき、Latin-1 または UTF-8・US-ASCII・Windows-1252 の ASCII 連続部分を `encoding_rs` でまとめて UTF-16 に変換する。読み取り専用の出力と、不正入力・容量不足の判定には従来の処理を使う。[逐次復号の比較試験](../tests/fixtures/IncrementalCharsetDecoderProbe.java) で変換の境界、置換後の再開、入出力位置を OpenJDK 21・25 と照合した。

### 4. アプリの Wasm サイズと検証範囲

UTF-8 定数だけを使う小さな Java メソッドを個別にコンパイルし、生成 Wasm から独自 Charset 用の分岐を除いた。両版とも Binaryen 130 で再アセンブルし、未使用要素を削除した。`getBytes` は46,722 Bから17,320 B、`new String` は48,078 Bから16,853 Bになった。さらに名前の取り出しを省いた削減量はそれぞれ30 Bと41 Bだった。主な効果は到達しなくなった変換器と NIO 関連コードを除けたことにある。別の呼び出しで必要な場合はこの削減量を見込まない。3方式、2メソッド、6入力の戻り値を OpenJDK と照合した。

リポジトリ外の試作で、6文字コードそれぞれ符号化2,017件、復号4,042件を OpenJDK 21.0.2 と 25.0.2 に照合した。全 UTF-16 コード単位、全バイト値、BOM、不正入力、乱数列を含む。既存の String 用 Rust 関数では各 JDK につき復号1,747件に差があり、試作の一括変換関数では各36,354件の出力全体が一致した。これは不正入力を多く含む比較用データである。

時間は x86-64 Linux、Wasmtime 51.0.1、copying GC、`encoding_rs` 0.8.44、Rust の release ビルドで計測した。javawc で AOT 実行用に用意した各アプリ Wasm の接続先を切り替え、CPU を固定し、順序を交替して予熱5回、計測15回の中央値を3組取り、その中央値を示した。入力は作成済みで、結果の長さと中央・末尾の値を集計した。[残課題「文字コード変換」](#todo-charset)。Java 25 では [独自変換器](../tests/fixtures/CustomCoderProbe.java)、[プロバイダー](../tests/fixtures/CharsetProviderProbe.java)、[名前指定](../tests/fixtures/CharsetStringProbe.java) とバッファ境界ごとの消費位置が一致した。定数名と組み込みインスタンスの比較では生成 Wasm に既知 ID 用のインポートがあることも確認した。

### 5. <a id="charset-retention"></a>フォーム送信の文字コード変換と保持メモリ

[比較アプリ](../tests/fixtures/CharsetRetentionMeasure.java) は Apache Commons Codec 1.17.1 の `URLCodec` を使い、フォームの値にページ番号を付けて128件ずつ符号化・復号する。各値が元に戻ることと、符号化結果のハッシュが OpenJDK 25 と一致することを確認した。Linux で `tools/low-load bash tests/measure-charset-retention.sh` を実行する。Maven のローカルリポジトリ以外にある JAR は `COMMONS_CODEC_JAR` で指定する。

文字コードごとに開発版 CLI を3回起動し、それぞれ UTF-8 で2組予熱した後、対象の文字コードを2組実行した。表は各128件の処理時間と、前の組からの GC 後の匿名常駐メモリ増分の中央値。GC と計測用の入出力は処理時間に含めない。入力文字列と符号化後の長さが異なるため、文字コード間の速度比較には使わない。

| 文字コード | 初回 ms | 再実行 ms | 初回増分 KiB | 再実行増分 KiB |
| --- | ---: | ---: | ---: | ---: |
| UTF-8 | 42.90 | 41.85 | 0 | 0 |
| Shift_JIS | 38.91 | 37.82 | 80 | 0 |
| windows-31j | 39.46 | 36.57 | 92 | 0 |
| EUC-JP | 39.17 | 38.09 | 136 | 0 |
| EUC-KR | 40.50 | 39.07 | 136 | 0 |
| Big5 | 33.36 | 30.94 | 156 | 0 |
| GB2312 | 34.64 | 31.34 | 144 | 0 |
| x-windows-949 | 42.43 | 43.33 | 148 | 0 |
| x-windows-950 | 36.45 | 36.34 | 128 | 0 |
| GBK | 35.31 | 31.05 | 192 | 0 |
| GB18030 | 43.55 | 42.15 | 220 | 0 |

`System.gc()` 後の `totalMemory() - freeMemory()` の増分は全種類で初回64 B、再実行32 B と対照の UTF-8 と同じだった。`/proc/<pid>/smaps_rollup` の `Anonymous` はホスト側の表、アロケータが保持する領域、ゲストのページを含む。ファイル由来の共有ページは含めない。再実行時に追加の常駐ページは観測されなかったが、初回増分を表そのもののサイズとはみなせない。

## 50. BigDecimal の演算列を Wasm の整数演算にインライン化する

**最初の対象は、固定の scale で金額を合算するループと、各明細を乗算・丸めしてから合算するループ。** JAR・WAR の変換時に、途中の `BigDecimal` の参照が不要な区間を特定する。たとえば `12.34` は整数 `1234` と scale 2 で表せる。整数を Wasm の `i64` ローカルに置き、scale が定数なら区間内でその値を持ち回る変数も省く。任意精度演算、汎用の丸め、例外処理は共有ランタイムに残す。

**✅ 既存の BigDecimal の加減算と比較** [ランタイム](../src/runtime_cli/archive/big_decimal.rs) は同じ scale の加減算で入力2個の複製を省く。異なる場合も桁合わせが必要な非ゼロの側だけを変換する。同一 scale の比較は符号付き整数を直接比較する。開発ビルドで `1.23` を1万回足す例は CPU 固定で1件4.94→5.60 µs。複製の削減を確認したが、実行時間の改善は確認できていない。

**✅ 生成直後の読み取り** [一時値の変換](../src/wasm/bytecode/link/immediate.rs) は `valueOf(long)` と `valueOf(long, int)` の直後の `scale` と `signum`、前者の `longValue`・`longValueExact`・`intValue`・`floatValue`・`doubleValue` で整数を直接使う。浮動小数点数は符号付き整数から目的の精度へ一度だけ丸める。引数の副作用とクラス初期化を残す。

**✅ 固定桁数の合算** [ループの変換](../src/wasm/bytecode/lower/decimal_sum.rs) は静的メソッドで `int[]` を順に読み、同じ定数 scale のゼロから加算し、同じ桁数の `scaleByPowerOfTen` と `longValueExact` で返す命令列を認識する。要素の絶対値は最大2³¹、要素数は2³¹未満なので、部分和を含めて i64 で表現できる。null、スレッドの切り替えが必要な場合、桁数が異なる場合、呼び出し先を確定できない場合は通常の処理を使う。

[DecimalSumProbe](../tests/fixtures/DecimalSumProbe.java) で OpenJDK 8・11・17・21・25 と照合した。[計測スクリプト](../tests/measure-lowering.sh) で Java 25 向けに同じ JAR を変換し、同じ開発ビルドで順序を逆にして2回、各8組の先頭2組を除いた中央値を比較。符号・桁数・整数値の読み取りは13.45 µs→17 ns、1,024件の合算は9.47 ms→2.03 µs（Wasm は125,633→125,724 B）。以下の試作値とは測定条件が異なる。

**✅ 明細ごとの乗算と丸め** 上記のループで、定数の倍率（小数桁数1〜9、絶対値2以下）を掛け、元の桁数に丸めてから足す形にも対応した。積は最大 2³¹ × 2 × 10⁹、丸め後は最大 2³² なので合計まで i64 に収まる。積の scale が int を超える場合や、丸めが必要な明細で例外を投げる `UNNECESSARY` は従来の計算を残す。空配列では RoundingMode の初期化を行わない。5世代で負の倍率、偶数・奇数への丸め、範囲外の倍率と HALF_UP への切り替えを比較。上記スクリプトの `decimal-round`（1,024件、倍率1.07）は22.77 ms→3.68 µs、129,503→129,665 B。

`HALF_EVEN` は商の偶奇と余りで判定する。ほかの6種類は、積の符号と丸め規則に応じた値を足してからゼロ方向に整数除算する。例えば除数100で `HALF_UP` なら絶対値を50、`HALF_DOWN` なら49、`UP` なら99増やす。`DOWN` は補正しない。`CEILING` と `FLOOR` はそれぞれ正または負の積だけを補正する。補正量は最大でも10⁹未満なので積と合わせて i64 に収まる。

[DecimalSumProbe](../tests/fixtures/DecimalSumProbe.java) で正負の端数と中間値、割り切れる場合、`UNNECESSARY` の例外、整数から浮動小数点数へ変換した結果のビット列を5世代で照合した。開発版ランタイムで新旧のアプリを交互に実行した3組の中央値は、`decimal-half-up`（1,024件、倍率1.07）が25.60 msから2.56 µs、`decimal-float`（float と double への変換各1回）が14.90 µsから13.36 ns。アプリ Wasm はそれぞれ132,542 Bから132,667 B、121,923 Bから121,919 B。いずれも対象の式だけを繰り返す測定で、アプリ全体の短縮率は処理の内訳による。

**✅ long 配列の加算・減算と桁あふれ後の復帰** 同じ scale で `long[]` の各要素を足すか引く場合、符号付きの桁あふれを毎回検査する。初めてあふれたときに直前の累計と読み取り済みの要素を実体化し、その演算だけを多倍長で計算して、次の要素から通常ループに復帰する。途中の桁あふれが最終結果で相殺される場合も扱う。`int[]` の減算も追加した。上記スクリプトの `decimal-wide` で1,024件の加算は6.59 ms→2.28 µs、125,823→126,525 B。増分には例外の発生位置を再現する処理を含む。

`DecimalSumProbe` で7種の境界値の3要素の組み合わせ343通りを加減それぞれで試し、途中・末尾での桁あふれ、空配列、null、負の scale を OpenJDK 8・11・17・21・25 と照合した。`longValueExact()` の桁あふれ時に、整数部19桁なら `BigDecimal$LongOverflow.check`、20桁以上なら `BigDecimal.longValueExact` から始まる呼び出し順を復元した。比較対象は例外の型、算術例外のメッセージ、クラス名とメソッド名、呼び出し元アプリの行番号。JDK 内部の行番号は配布物によって異なる。

### 1. 何を省くと速くなるか

[現在の表現](../src/wasm/bytecode/crypto.rs) は OpenSSL の多倍長整数を指す `externref` と符号付きの `i32` の scale。[Wasm の生成処理](../src/wasm/bytecode/crypto/big_decimal.rs) では `scale()` は既にフィールド読み出しで済む。変更前の `sum.add(BigDecimal.valueOf(cents, 2))` は毎回、整数の生成と加算で2回 Rust を呼び、入力と結果の WasmGC オブジェクトを作る。[Rust の binary](../src/runtime_cli/archive/big_decimal.rs) では両辺の scale が同じでも `scale_up(value, 0)` で両方の整数を複製していた。

リポジトリ外で同じ Java のループを5通りに変換して比較した。正負の明細1,024件、初期値は `0.00`。単純合算と、各明細に `1.07` を掛けて `setScale(2, HALF_EVEN)` してから合算する場合を測った。どちらも最後に `scaleByPowerOfTen(2).longValueExact()` で最小通貨単位の合計を返す。

| 方式 | 単純合算 | 乗算・丸め・合算 | アプリ Wasm のバイト数（単純／丸めあり） |
| --- | ---: | ---: | ---: |
| 現行の多倍長演算 | 329.37 µs | 1,132.95 µs | 8,734／10,826 |
| Wasm の関数だけをインライン化 | 315.94 µs | 1,089.62 µs | 9,223／11,668 |
| 同じ scale の加減算で入力の複製を省く | 273.76 µs | 1,055.71 µs | 8,734／10,826 |
| 整数で保持し、明細ごとに共有 Rust 関数を1回呼ぶ | 2.71 µs | 5.73 µs | 887／940 |
| 整数で保持し、演算を Wasm 内に展開 | 1.80 µs | 2.74 µs | 867／992 |

関数だけを展開した短縮幅は約4%で、コード量は増えた。短縮の大半は途中の多倍長整数と Java オブジェクトの生成を省いた段階で得られた。さらに整数演算を Wasm 内に展開すると、共有 Rust 関数を呼ぶ版に対して単純合算で約1.5倍、丸めありで約2.1倍の速度になった。丸めありでは52 B増える。複数箇所に同じ丸め処理が現れる場合は、頻繁に実行する短いループだけを展開し、他は第43節の共有関数を使う。

### 2. 変換の順序と多倍長演算への復帰

1. **既存のオブジェクトにも効く変更を先に入れる。** 同じ scale の加減算なら両方の `BigNumRef` をそのまま [整数演算](../src/runtime_cli/archive/big_integer.rs) に渡す。異なる場合も桁合わせが必要な側だけを複製する。既存のオブジェクトのレイアウトと公開 API は維持する。
2. **生成から消費までを追う。** `valueOf(long, scale)`、定数、ループの初期値から非スケール値の範囲と scale を伝播する。呼び先が組み込み実装に確定し、途中の参照が外から見えない区間で、同じ scale の `add`・`subtract`・`compareTo`・`signum` を整数命令に変える。結果を `BigDecimal` として返す場合は出口で一度だけ実体化する。既存の `BigDecimal` を受け取る場合は値の取り出し費用も含めて判断する。[OpenJDK の intCompact](https://github.com/openjdk/jdk25u/blob/master/src/java.base/share/classes/java/math/BigDecimal.java) も参考にする。
3. **範囲が不明なときは各演算で検査する。** 加算前を `a`、加数を `b`、Wasm の加算結果を `r` とすると、符号付きで `((a ^ r) & (b ^ r)) < 0` なら桁あふれ。元の `a` と評価済みの `b`、それぞれの scale から当該加算を多倍長で行い、以降の反復も多倍長で続ける。入力の読み出しや副作用を繰り返さない。`Long.MIN_VALUE` も有効値として使う。
4. **乗算と丸めを組にする。** 例の非スケール値は `x = cents * 107`、積の scale は4。ゼロ方向の商 `q = x / 100` と余りの絶対値を求め、余りが50超、または50かつ商が奇数なら、商に `x` の符号を加える。各明細でこれを行う。`0.50` が2件なら結果は `1.08` で、まとめてから丸めると `1.07` になる。積が `i64` に収まると証明できなければ、共有 Rust 関数で `i128` の積から丸めまで行い、結果が収まらなければ多倍長へ移す。[HALF_EVEN の規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/math/RoundingMode.html#HALF_EVEN)

**桁あふれ検査の費用。** 初期値を任意の `long` に変え、途中で多倍長へ戻れる別の合算ループも試した。結果を一度 `BigDecimal` に戻してから同じ変換を行う。1,024件、初期値0で321.29 µsから3.81 µsになった。初期値が `Long.MIN_VALUE` で最初の加算から範囲を外れると338.40 µsから322.62 µsで、効果は小さい。復帰先を持つ Wasm は9,192 Bから9,723 Bに増えた。範囲を証明できる場合だけ復帰処理ごと除去する。

### 3. 互換性と検証範囲

- [BigDecimal の演算規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/math/BigDecimal.html) に従い、正確な加減算の scale は両辺の最大値、乗算は和とする。負の scale と値がゼロの場合の scale も保つ。scale の和は `i64` で求め、`int` の範囲を超えたらゼロの場合を含めて既存処理へ戻す。`1.0` と `1.00` は `compareTo` で同値、`equals` で別値。末尾のゼロを勝手に落とさず、浮動小数点に変換しない。
- サブクラスのオーバーライド、参照比較、同期、キャッシュされた定数の同一性が観測される場合は元の参照を保つ。クラス初期化、引数の評価順、null 検査、例外の発生位置を維持する。`MathContext` 付き演算、`UNNECESSARY`、非終端小数の正確な除算、極端な桁合わせは当初は既存経路に残す。[丸め](../tests/fixtures/BigDecimalRoundingProbe.java)・[除算](../tests/fixtures/BigDecimalDivideProbe.java)・[MathContext](../tests/fixtures/MathContextProbe.java) で照合する。

試作では Java の `int` で `seed = seed * 1664525 + 1013904223`、`cents = seed >> 10` とした。計測時の種は1,234,567。絶対値は最大2²¹で、乗算と丸めを経ても1件あたり2²²未満、件数が `int` の正の範囲なら合計も `i64` に収まる。OpenJDK 21.0.2・25.0.2 でこの入力範囲の全4,194,304値について明細の丸めを整数式と照合した。両 JDK と Wasm で、表の各方式の2処理それぞれ30ケースと、桁あふれ検査版の343ケースの戻り値が一致した。後者は最終的に `longValueExact()` が失敗した場合は符号を返す試験で、両 JDK 上では復帰前後の実装の `BigDecimal.equals` も比較した。

x86-64 Linux、Wasmtime 51.0.1、copying GC、Rust release ビルドで、javawc の生成物を Binaryen 130 で再アセンブルし、未使用要素を削除した。関数展開のみの版は `--always-inline-max-function-size=90 --inlining` を使用。AOT コンパイルと初期化を除き、CPU を固定して順序を交替し、予熱5回、計測15回の中央値を5組取り、その中央値を示した。この表は Java と生成 Wasm を手作業で変更した試作の値。現行の自動変換の範囲は本節冒頭を参照。表のサイズは他に多倍長演算を使わない単独メソッドのモジュールである。実アプリでは既存のオブジェクトを読む場合も含め、Wasm と AOT 後のサイズ、境界呼び出し数、割り当て量、GC 時間を別途測る。

## 51. 正規表現と DateTimeFormatter をビルド時にコンパイルする

**定数の式と書式は JAR・WAR の変換時に解析し、用途が確定する箇所では実行手順まで決める。** この変換は Java の呼び出しと定数を識別できる javawc が Wasm の生成前に行う。毎回 `String.matches` や `DateTimeFormatter.ofPattern` を呼ぶコードでは、パターンの読み出しと再解析を省ける。`static final` などで既に再利用している場合、事前解析だけで短縮できるのは主に初回の処理である。繰り返しの処理には、真偽だけを返す照合、固定幅の出力、戻り値の型に合わせた日付の読み取りが効く。

**✅ 定数の全体一致と日時10書式を実装・比較済み。** [リンク時の選択](../src/wasm/bytecode/link.rs) で組み込みの呼び先と文字列定数を確認する。新しい Wasm は使用箇所に応じて共有ランタイムの `regex-compact-match` または `zoned-pattern-preset` を要求する。実行側も同時に更新する。

- [固定長の String.matches](../src/wasm/archive_runtime/regex/compact.rs) は ASCII 英数字、一部の区切り、英数字を両端とする単一区間、`\d`、正の固定回数を最大8区間・全長255まで3個の i64 に格納する。入力は UTF-16 のまま照合し、Pattern と Matcher の生成を省く。可変長では `(?:WARN|ERROR|INFO):[0-9]+` のように、非捕捉の英数字の選択肢（区切りの `|` を含め20文字以内）、単一の区切り文字、1文字以上の同じ範囲が続く形も3個の i64 で渡す。入力は255文字ごとに読み、末尾まで検証する。その他のグループ、フラグ、不正な構文は従来の処理を使う。
- [日時書式](../src/wasm/archive_runtime/zoned_date_time/pattern/preset.rs) は `uuuu-MM-dd` と `yyyy-MM-dd`、各々に空白かリテラル T と `HH:mm:ss` を付けた形、およびその末尾に `.SSS` を加えた形を共通 ID で渡す。ロケールは生成時に決める。標準桁数で妥当な日付・時刻を直接読み書きし、範囲外の日付、24時、厳密な紀元年の解決などは元の処理に戻す。秒の小数部が不正な場合のエラー位置も対象 JDK に合わせた。
- [比較テスト](../tests/compare-runtime.sh) の `--fixed-regex`、`--date-presets`、`--optional-date-parts`、`--temporal-queries` で OpenJDK 8・11・17・21・25 と照合した。

[生成 Wasm の計測](../tests/measure-lowering.sh) は Java 25、同一の dev ランタイム、CPU 固定で行った。2,000件ずつ実行して予熱2回の後の6回を採用し、順序を交替した2実行の中央値を3組測ってその中央値を示す。日時解析だけはばらつきが大きく、順序を交替した追加10実行の中央値を示す。初回の3組では遅くなる回もあり、解析の改善幅は確定していない。

| 処理 | 変更前 | 変更後 | Wasm の増減 |
| --- | ---: | ---: | ---: |
| `fixed-regex` 全体一致 | 24.22 µs | 2.98 µs | −5,851 B |
| `prefix-regex` 選択と反復 | 36.78 µs | 3.53 µs | −5,838 B |
| `date-format` 書式生成と出力 | 47.74 µs | 41.15 µs | −49 B |
| `date-parse` 書式再利用と解析 | 47.70 µs | 44.72 µs | −49 B |

### <a id="pattern-measurement"></a>アプリ固有の式と書式を含む WAR の実測

- 固定長などの専用処理に収まらない `String.matches` では、選択や反復を含む ASCII の定数候補（最大192バイト）を Wasm の `javawc.regex.full-ascii.v1` にまとめる。[配備時の処理](../src/runtime_cli/archive/regex/dfa.rs) はモジュールの登録時に Java の構文を確認し、真偽が等価になる式だけ全体一致用の DFA にする。生成は最大32回、表は各32 KiB、合計256 KiB まで。表はプロセスごとに生成し、AOT ファイルには保存しない。上限超過、構文の対象外、セクション欠落時は従来の処理に戻す。
- [固定幅の日時書式](../src/wasm/archive_runtime/zoned_date_time/pattern/layout.rs) は定番10書式に続いて判定する。年、月、日、時、分、秒、小数秒とリテラルの命令列が24バイト以内なら3個の i64 で渡す。共有する不変の書式はリンカーごとに最大64件。ロケールと Java オブジェクトは生成ごとに扱う。標準桁数から外れる年や不正な日付などは通常の解決処理に戻す。

[測定スクリプト](../tests/measure-patterns.sh) を `tools/low-load bash tests/measure-patterns.sh` で実行する。Java 25、Linux、dev 版で同じ [WAR](../tests/fixtures/PatternDeploymentProbe.java) の Main-Class を実行し、結果を OpenJDK と比較した。今回の2機能を無効にした版と自動選択版を交互に6回起動した。初回は AOT キャッシュ作成後の各プロセスで各処理を1件実行した時間、反復は1,000件ずつ7回のうち最後の5回の1件あたり中央値。各列は6起動の中央値で、起動とモジュール登録の時間を含まない。

| 処理 | 初回 無効 → 自動 (µs) | 反復 無効 → 自動 (µs) |
| --- | ---: | ---: |
| String.matches | 314.37 → 48.53 | 22.75 → 5.05 |
| Pattern を各回に1個作る Matcher.matches | 30.17 → 238.51 | 11.10 → 11.21 |
| ofPattern と日時出力 | 8,848.13 → 8,898.45 | 45.26 → 39.00 |
| 書式を各回に1個作る日時解析 | 616.34 → 508.75 | 40.27 → 38.30 |

上から順に実行した。正規表現2種は選択肢の順を変えてキャッシュキーを分離したが、自動選択時に通常の Matcher を初めて使うのは2行目になる。Matcher 単独の初期化コストは切り分けていない。日時出力の初回と Matcher 反復に短縮は見られなかった。

Wasm は196,801 → 196,991 B、AOT は1,408,944 → 1,409,232 B。ピーク RSS は AOT 生成時の1回で128,620 → 130,340 KiB、以降の中央値で116,806 → 116,592 KiB。プロセス全体の経過時間は初回1.41 → 1.26秒、以降0.92 → 0.74秒。例の DFA の遷移表などは2,752 B、日時書式は配列の確保容量込みで752 B（共有参照や索引を除く）。自動選択版の Wasm は通常の CLI の出力とバイト単位で一致した。

以下は対象を広げる場合の設計と試作結果を含む。

### 1. どこでコンパイルし、何を配布するか

1. **クラスファイルから定数を追う。** 文字列リテラル、定数の連結、初期化式を追える `static final`、引数が定数のヘルパーを対象にする。アプリのクラス初期化はビルド中に実行しない。`DateTimeFormatterBuilder` は外部に渡らず操作順が確定する場合に、各 `toFormatter()` 時点の内容を記録する。後続の変更で以前の書式を変えない。
2. **実行処理は共有 Rust ランタイムに置く。** 既知の定番書式は共通 ID で指定する。アプリ固有の式は同一内容をまとめ、短い命令列だけを単一 Wasm の [カスタムセクション](../src/wasm/bytecode/link.rs) に収める。大きな遷移表は配布 Wasm に含めず、配備先の AOT ビルドで生成してランタイムのキャッシュに置く。アプリ側では呼び出し箇所から ID を渡す。[既存のメタデータ登録](../src/runtime_cli/archive/stack_trace.rs) と同様にモジュール単位で ID を解決する。
3. **互換性と容量を管理する。** 対象 JDK、元の UTF-16 列、フラグ、照合方法や要求する結果、命令形式の版をキーにする。ネイティブの表は生成器の版とバイト順も照合する。読み込み時に長さ・遷移先・命令を検証し、表の欠落や版違いでは元の式から処理できるようにする。式ごとの生成時間・サイズとキャッシュ総量を制限する。共有するのは不変データで、Java の参照の同一性、Matcher の状態、ストアごとのハンドルは分離する。
4. **実行時の振る舞いを保つ。** 不正な定数が未実行の分岐にあってもビルドを失敗させない。元の呼び出し位置で引数評価・null 検査・クラス初期化を保ち、`PatternSyntaxException` の位置や `IllegalArgumentException` を再現する。診断を再現できないものは既存経路で処理する。

### 2. 正規表現は用途と表の大きさで選ぶ

現行の [Pattern の生成](../src/wasm/bytecode/text/regular.rs) は `RegexCompile` を呼び、[Java 用の命令列](../src/runtime_cli/archive/regex/engine.rs) を作る。第47節の Java の構文・フラグ判定を先に行い、次の順で変換する。[Pattern.matches の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) · [Matcher の状態](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html)

- **固定長の検証。** `[A-Z]{2}-[0-9]{4}` の全体一致は、長さ7の確認と「A〜Z が2個、ハイフンが1個、0〜9が4個」の範囲検査にする。各区間を下限・上限・回数の3 Bで表せる。入力が String で結果が真偽だけなら、Matcher、捕捉配列、文字コード変換を省く。
- **選択や反復を含む検証。** ASCII の全体一致は両端を固定し、`regex-automata` で決定性有限オートマトン（DFA）を事前生成する。最終入力の遷移も実行する。表が小さければ [dense](https://github.com/rust-lang/regex/blob/master/regex-automata/src/dfa/dense.rs)、容量を優先するときは [sparse](https://github.com/rust-lang/regex/blob/master/regex-automata/src/dfa/sparse.rs) と第47節の遅延コンパイルを比較する。
- **Java 固有の機能。** 後方参照や先読みも構文解析と既存の `Op` 列の生成はビルド時に行える。ジャンプ先、捕捉番号、名前、繰り返しの上限などを保存し、実行時には Java 用エンジンで評価する。`find` の位置、`group`、`hitEnd`、領域変更が観測される箇所に真偽専用の変換を使わない。可変の `CharSequence` も既存経路に残す。

| UTF-16 入力の全体一致 | 現行で毎回コンパイル | 現行で再利用 | Rust regex を再利用 | 事前生成した dense／sparse | 範囲検査 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `[A-Z]{2}-[0-9]{4}` と `AB-1234` | 491 ns | 87 ns | 14.6 ns | 8.4／33.6 ns | 4.3 ns |
| `(?:WARN\|ERROR\|INFO):[0-9]+` と `ERROR:123456789` | 1,131 ns | 268 ns | 24.3 ns | 13.8／68.6 ns | 対象外 |

上から順に dense は1,112 Bと3,032 B、sparse は862 Bと970 B。最初の式の範囲表は9 Bだった。Rust regex の生成だけで約19／44 µs、メモリ上の dense の検証と読み込みは約0.24／0.36 µsだった。sparse は両例とも再利用した Rust regex より遅い。まず範囲検査を採用し、DFA は初回と繰り返しの利点がサイズに見合う式に絞る。

### 3. DateTimeFormatter は数値の並びと結果型を利用する

[ofPattern](../src/wasm/bytecode/zoned_date_time/formatters.rs) は [ZonedPatternCompile](../src/runtime_cli/archive/zoned_date_time/patterns.rs) で書式を解析し、ロケールの名称表と組み合わせる。既存の [Pattern](../src/wasm/archive_runtime/zoned_date_time/pattern.rs) の不変な部分をビルド時に生成し、`withLocale` でも命令列を共有する。定義済みの ISO 書式は既に別の経路を持つ。

| 操作 | 毎回書式を解析 | 現行の書式を再利用 | 数値用の命令列を事前生成 | 戻り値の型も確定 |
| --- | ---: | ---: | ---: | ---: |
| `uuuu-MM-dd` を出力 | 273 ns | 192 ns | 35 ns | — |
| 同じ日付を読み取り | 153 ns | 73 ns | 71 ns | 11 ns |
| `uuuu-MM-dd'T'HH:mm:ss.SSS` を出力 | 584 ns | 410 ns | 45 ns | — |
| 同じ日時を読み取り | 265 ns | 98 ns | 77 ns | 15 ns |

- **出力。** 年月日と時刻を一度だけ分解し、必要な長さの UTF-16 領域に数字と区切りを直接書く。各フィールドの一時文字列を省く。試作は書式ごとに5 Bと13 Bの命令列を使った。4桁に収まらない年や負の年は元の処理に戻す。小数秒の `SSS` はナノ秒の先頭3桁を使う。
- **読み取り。** 数字と区切りの位置を確定しても、[汎用の日時解決](../src/wasm/archive_runtime/zoned_date_time/pattern/resolved.rs) を通すと日付だけの短縮幅は小さい。`LocalDate` や `LocalDateTime` の取得だけが目的なら、年・月・日と時刻の妥当性を検査し、通算日と日内ナノ秒を直接返す。中間の [TemporalAccessor](../src/wasm/bytecode/zoned_date_time/parsed.rs) が外部に渡る場合や独自の問い合わせでは汎用処理を使う。
- **実行時に残す情報。** `ofPattern(String)` は生成時の既定 FORMAT ロケールを使う。月名、暦、ゾーン、夏時間、DecimalStyle、ResolverStyle をビルド環境で固定しない。`u`・`y`・`Y` を区別する。月末を超える日付、24時、符号付きの年、桁数違いでは元の入力から汎用処理を呼ぶ。たとえば `2023-02-29` は SMART で2月28日、STRICT でエラーになる。[DateTimeFormatter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/time/format/DateTimeFormatter.html) · [ResolverStyle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/time/format/ResolverStyle.html)
- **✅ 省略可能な区間の互換性差を解消。** `uuuu-MM-dd['T'HH:mm]` で日時は `2024-02-29T12:34`、日付だけなら `2024-02-29` を出力する。入れ子・途中失敗時の巻き戻しは `--optional-date-parts` で比較済み。省略可能な区間は引き続き汎用処理を使う。

### 4. 試作と検証範囲

リポジトリ外で対象の2式・2書式を指定し、別プロセスで生成した表を読み込んだ。OpenJDK 21.0.2・25.0.2 と全体一致8,192件、日時出力4,096件、日時解析4,528件を照合した。全角数字、単独サロゲート、年0、負の年、うるう日、3種類の ResolverStyle を含む。日時解析は型別処理が4,117件に適用され、残りは既存処理に戻した。エラー289件の位置を含め、比較した結果は一致した。角括弧の例はこの集計に含めていない。

表は x86-64 Linux、Rust release、`regex` 1.13.2、`regex-automata` 0.4.19 で、現行の Rust 処理を抜き出して測った。CPU を固定して順序を交替し、予熱5回、計測15回の中央値を5組取り、その中央値を示した。日時の出力元は `2024-02-29T12:34:56.123456789`、読み取りは出力された文字列と SMART を使用。表のバイト数は命令や遷移表本体だけである。第47節の計測と異なり、Wasm との転送や Java オブジェクト生成、ロケール取得、ファイル読み込みを含まない。[同一 WAR の実測](#pattern-measurement)を参照。

## 52. JAR・WAR のビルド時にオブジェクトと参照の生存期間を求める

**第13〜16節の変換に共通の寿命解析を導入する。** 各生成箇所について「どの分岐で実物が必要か」「どの参照がいつまで残るか」「同時に何個必要か」を求める。最初はループで大量に作る小さな値と、処理の後半まで残る大きな配列を優先する。観測された寿命や分岐頻度は候補の順位付けに使う。領域を再利用できる根拠は、全経路での証明か、実行時に検査できる条件に限る。

### 1. 生成箇所から最後の読み出しまで追う

1. **Wasm の分岐に変換する前に解析する。** [バイトコードの変換処理](../src/wasm/bytecode/lower.rs) が作る基本ブロック、ループの戻り辺、例外ハンドラーを使う。クラス・メソッド・バイトコード位置で `new` と配列生成を識別し、ラムダ、boxing、可変長引数、SDK が返す新しい配列も記録する。同じ命令の前回と今回の生成物が同時に生きる場合は区別する。
2. **前向きに別名、後ろ向きに必要な参照を求める。** ローカル、オペランドスタック、フィールド、配列要素をたどる。各命令の後で必要な参照は、到達し得る後続経路の和集合を取る。書き込み完了前に例外を送出する辺には古い値を残す。ループは結果が変わらなくなるまで反復する。[非 null 解析](../src/wasm/bytecode/lower/non_null.rs) で使う分岐条件も利用し、片方だけで必要な値を分岐前に捨てない。
3. **メソッド境界を越えて追う。** 各引数について、読み取り・更新、返り値や例外との別名、受信者のフィールドへの格納、外部への保存、コールバックでの保持を要約する。戻り値が新規か借用かも区別する。相互再帰はまとめて反復し、仮想呼び出しは候補全てを調べる。解析不能な動的クラス・リフレクション・外部呼び出しには参照が残り得ると仮定する。実型の検査だけで安全になる場合は、呼び出し前に分岐して未知の型には通常の参照を渡す。
4. **所有者と中身の寿命を分ける。** 親が残っても、後で読まない一時配列まで保持する必要はない。逆に親の利用後もビュー、反復子、ラムダが中身を指す場合はその最後の利用まで保持する。独占が証明できるときだけ、上書きで以前の参照が消えたと扱う。

| ビルド時に分かる性質 | 選ぶ処理 |
| --- | --- |
| 値だけを読む | フィールドを Wasm local に分解する。参照型のフィールドは GC が追える型で残す。第50節の金額計算や第51節の日時解析にも使う。 |
| 特定の分岐でだけ参照が必要 | その分岐で一度だけ実体化し、全ての別名から同じ実体を使う。呼び出しをやり直さない。 |
| 反復をまたぐ同時生存数の上限が K 個 | 現在と直前だけなら2個のように、必要なスロットを循環利用する。外に渡した値を再利用対象から外す。 |
| 大きさは動的だが最後の利用が分かる | まず型付き WasmGC 配列の使い回しを試す。参照を含まない作業領域は第13節の明示返却とも比較する。 |
| 長期間保持される、または寿命の上限が不明 | WasmGC に残す。長寿命オブジェクトから切り離せる一時データを調べる。 |

**✅ 一度だけ読む新規配列** [変換処理](../src/wasm/bytecode/lower/array_temporary.rs) は長さだけを読む場合と、定数長または動的な長さの配列を範囲内の定数添字で読む場合に、割り当てを省いて長さまたは初期値を返す。サイズ式の評価、型解決、負の長さの検査を残す。省略は8,192要素以下に限定し、動的な長さが上限を超えれば元の割り当てを実行する。省略した分のメモリ不足は再現しない。[ローカル変数の整理](../src/wasm/bytecode/lower/local_slots.rs) で削除跡の nop も取り除く。

[ArrayDimensionsProbe](../tests/fixtures/ArrayDimensionsProbe.java) で例外、評価回数、上限前後、外部に渡す配列を OpenJDK 8・11・17・21・25 と照合。Java 25 向け開発ビルドで int 配列（長さ0〜255）と long 配列（長さ32）の長さ、byte 配列（長さ128）の添字3を合算する例は1回3.35 µs→7.14 ns。2万回を8組、実行順を逆にして2回測り各先頭2組を除いた中央値。

**✅ 動的な長さと定数添字** サイズ検査後に `添字 < 長さ ≤ 8192` を満たすときだけ初期値を使う。範囲外では元の配列アクセスで例外を発生させる。直接参照と一度だけ読むローカル経由について、上記5版で `--array-update` の各3件が一致した。`temporary-element` は長さ1〜256の int 配列の先頭を読み、ループ変数に加算する。Java 25 向け開発ビルドで中央値1,876→7.06 ns/回、Wasm は116,264→116,280 B、検算値はともに1,599,920,000。

### 2. 一部の分岐でだけ外部に渡すオブジェクト

```java
Row r = new Row(i, amount);
sum = 31 * sum + (r.id ^ r.amount);
if ((i & mask) == mask) {
    if (r == last) return -17;
    last = r;
    other = r;
}
```

**✅ [分岐先での実体化](../src/wasm/bytecode/lower/scalar_pair.rs)** 第13節の2整数のクラスで、同じ基本ブロック内ではフィールドの読み取りだけを行い、残る参照が前方分岐の片側に収まる場合、クラス初期化と引数の評価を元の位置に残す。公開側に入ると一度だけ生成して元のローカルに入れる。次の反復では前の参照を消す。別経路からの合流や再入、辞書への登録など外部から観測できる処理をまたぐ場合、例外ハンドラーがある場合は元の生成を保つ。確保を省いた分のメモリ不足は再現しない。

[比較試験](../tests/fixtures/ScalarPairProbe.java) では、全件・一部・公開なしの7条件、反復間の参照比較、同じ参照を2か所に格納する操作、分岐後の合流、カウンターの更新を OpenJDK 8・11・17・21・25 と照合した。逆アセンブルで集計に使う `struct.get` が消え、`struct.new_default` が分岐後の参照比較の直前にあることを確認した。

[変換前後の測定](../tests/measure-lowering.sh) で `JAVAWC_MEASURE_CASES="partial-pair@0 partial-pair@1 partial-pair@127 partial-pair@1023"` を指定した。Java 25 向けのデバッグ版で16,384反復を1回とする中央値。各条件で出力を Java と照合した。毎回公開する場合の速度差は小さい。

| マスク | 生成数 | 変換前 | 変換後 |
| ---: | ---: | ---: | ---: |
| 0 | 16,384 | 1,824 µs | 1,742 µs |
| 1 | 8,192 | 1,710 µs | 920 µs |
| 127 | 128 | 1,625 µs | 94.8 µs |
| 1023 | 16 | 1,654 µs | 83.1 µs |

[実行時のヒープ測定](../tests/measure-lifetimes.sh) では同じランタイムで新しいインスタンスを起動し、初期化と明示的な GC の後で自動 GC 回数とヒープ使用量の変化を調べる。引数に比較するコンパイラを並べる。Java 25 向けの512件で128件に1件のみ公開すると、GC は両者0回で、使用量の増加は16,448→192 B。全件公開では両者16,448 B。空の測定に64 B を要した。262,144件で128件ごとに公開すると自動 GC は273→2回になった。途中で GC が発生したときのヒープ差分は累積割り当て量として扱わない。

**✅ 自動変換後の実ヒープと最大 RSS を比較済み** 同じ測定で `JAVAWC_MEASURE_RSS=1` を指定し、変換前後のコンパイラで作った Wasm を同じ開発版ランタイムで実行した。Linux、Java 25、AOT キャッシュ予熱後に順序を交替して 3 組、各実行は別プロセス。全条件で OpenJDK のチェックサムと一致した。

| 入力 | 自動 GC 回数 | GC を挟まないときのヒープ増分 | 最大 RSS 中央値 (KiB) |
| --- | ---: | ---: | ---: |
| 512 件、全件公開 | 0 → 0 | 16,448 → 16,448 B | 114,640 → 115,780 |
| 512 件、128 件に 1 件公開 | 0 → 0 | 16,448 → 192 B | 115,352 → 116,044 |
| 262,144 件、128 件に 1 件公開 | 273 → 2 | — | 114,444 → 114,464 |
| 8 KiB の作業配列を 2 回生成 | 0 → 0 | 16,512 → 64 B | 114,168 → 114,004 |
| 8 KiB の作業配列を 1,024 回生成 | 341 → 0 | — | 114,040 → 114,472 |

公開されないオブジェクトや作業配列の割り当てと GC は減った。プロセス全体の最大 RSS は一定方向に変化せず、この規模では常駐メモリの削減効果を確認できなかった。

**初期の試作と比較条件** `last` と `other` は static フィールド。リポジトリ外で、この形のクラスファイルを対象にフィールドの読み出しを元の整数に置き換え、`new` とコンストラクタ呼び出しを参照比較の直前へ移す試作を行った。対象はクラス初期化に副作用がなく、コンストラクタが2個の整数を代入するだけの final クラス。引数の再代入がなく、ループの各回で新しい個体が必要なことも確認した。[部分エスケープ解析の例](https://cr.openjdk.org/~cslucas/escape-analysis/EscapeAnalysis.html)

262,144回の反復で実行時の `mask` が127なら、`Row` の生成は262,144個から2,048個、初期 GC ヒープ1 MiBで自然に発生した GC は16回から0回になった。Wasm は6,685 Bから6,667 B。全件を公開する `mask = 0` では両版とも262,144個、GC 16回だった。公開頻度の予測を外しても正しい結果を返せる。

一般化するときは、元の位置でクラス初期化と引数評価を行い、副作用や例外を移動しない。コンストラクタからの `this` の公開、同期、同一性、割り当て失敗を含む例外順序を保てない場合は元の確保を残す。

### 3. 明細が残る期間と、元データが必要な期間を分ける

**✅ [固定添字だけを使う作業配列の除去](../src/wasm/bytecode/lower/array_temporary.rs)** 新規のプリミティブ配列が同じ基本ブロック内で使い終わり、全アクセスが範囲内の定数添字であることを検証する。書いた位置だけ型付きローカルに対応付け、未書き込みの値は反復ごとにゼロとする。byte・short・char・boolean の書き込みでは元の格納幅への変換を残す。長さは8,192要素、アクセスは64回、メソッド内の生成箇所は16個まで。添字が `1 + i` のような式の場合、別名、外部公開、例外ハンドラー、範囲外アクセスがある場合には置き換えない。

[比較試験](../tests/fixtures/ScalarArrayProbe.java) は全8型、負のゼロ、上書き、反復ごとの初期化、動的添字、公開、例外を含み、`--array-update` が OpenJDK 8・11・17・21・25 で各4件一致した。`scalar-array` で8 KiB の配列に1バイト書き、隣の未書き込み位置を加算すると、Java 25 向けデバッグ版では30,653→7.35 ns/回、Wasm は115,767→115,623 B。上記のヒープ測定で2回の反復では GC は両者0回でヒープの増加が16,512→64 B、1,024回の反復では自動 GC が341→0回。明細に格納した配列の再読条件を後続ループから推定する処理はこの変換の対象外。

**明細に格納する場合の試作** 1,024件の明細を一度配列に保存してから集計する。全件の集計キーを後で読むが、各8 KiBの元データを再読するのは128件に1件だけとした。元の処理、再読する明細だけに配列を格納する版、さらに他の1,016件で作業配列1個を再利用する版を手書きで比較した。各反復で書いた1バイトを再利用前にゼロに戻し、隣のバイトも読んで前回の値が混ざらないことを確認した。

| 初期 GC ヒープ1 MiB | 対象の配列生成数 | 自動 GC 回数 | GC の累計時間 | 集計直前の GC 後の使用量 |
| --- | ---: | ---: | ---: | ---: |
| 全明細に配列を保持 | 1,024 | 9 | 6.73〜11.18 ms | 8,458,624 B |
| 再読する8件だけに保持 | 1,024 | 17 | 0.11〜0.19 ms | 103,040 B |
| 8件を保持し、他は1個を再利用 | 9 | 0 | 0 ms | 111,264 B |
| さらに集計前に作業用の参照を外す | 9 | 0 | 0 ms | 103,040 B |

**GC 回数だけで判断すると、2行目の改善を見落とす。** 確保数は同じでも、コピー対象として残るデータが減った。初期ヒープを16 MiBにすると上から順に GC は1、1、0、0回で、集計直前の GC 後の使用量は変わらなかった。全件の元データを再読する条件では、1行目と最終行の使用量は同じである。アプリのコードから明細が外に出る場合や、後で読む条件を副作用なしに確定できない場合には保持を省略しない。

### 4. GC が追う参照をいつ外すか

**✅ 読まれない保存の除去と同型ローカルの再利用** [変換処理](../src/wasm/bytecode/lower/local_slots.rs)はメソッド全体に読み出しがない追加ローカルの `local.set` を `drop`、`local.tee` を `nop` にし、値を作る処理と命令位置を維持する。書き込みから始まる直線区間内で生存期間が重ならないローカルは最後の使用後に同型のスロットを再利用する。引数、既定値からの読み出し、制御構造をまたぐ値は再利用しない。

**✅ 読み取り前に上書きされる保存を除去** 同じローカルへのアクセスがすべて一つの直線区間に閉じている場合、次のアクセスも書き込みなら最初の `local.set` は `drop` に置換し、`local.tee` は省く。値を生成する処理は必ず実行する。例外ハンドラーやループをまたぐ変数は対象外。[LocalSlotsProbe](../tests/fixtures/LocalSlotsProbe.java) で呼び出し回数や最初の代入時の例外を含めて OpenJDK 8・11・17・21・25 と一致した。Java 25 向け `local-overwrite` では65回の不要な保存を取り除き Wasm は115,841→115,776 B。中央値は16.43→16.41 ns/回で、速度差は確認できなかった。

**✅ 保存直後の読み戻しを除去** 同じ番号の `local.set` と `local.get` が隣接したときは `local.tee` にまとめ、ほかに読み出しがなければ追加ローカルへの保存も取り除く。命令の削除に合わせてソース行、メソッド入口、スケジューラーのループ位置を更新する。Java 25 向けに直前の変数を使う整数加算を300段並べた比較で121,574→120,236 B。下記の160組の例では再利用後の134,271 Bから133,948 Bになった。例外を投げた行の位置を含め5つの JDK と照合した。

Java 25 向けに `new int[32]` の長さの加算と戻り値を使わない副作用付き呼び出しを異なる変数で160組並べた。全関数の追加ローカルは645→326個、Wasm は135,384→134,271 B。例外と finally のある [LocalSlotsProbe](../tests/fixtures/LocalSlotsProbe.java) では393→390個、128,304→128,302 B。`bash tests/compare-runtime.sh --local-slots` は OpenJDK 8・11・17・21・25 と一致した。Java 25 で `--null-flow`、`--null-detail`、`--uncaught-launch` の計13件も一致した。実ヒープと GC 回数の変化は未測定。

- **生成した Wasm のローカル。** 現行の変換では複数ブロックを `loop` と `br_table` で実行し、Java のローカル、スタックの値、一時変数に Wasm local を割り当てる。上の再利用版で再読が0件の場合、作業用変数を null にしても最後の反復で使った別名が残り、集計直前の GC 後は45,472 Bだった。逆アセンブルした Wasm でこの別名1個にも `ref.null` を代入すると37,248 Bになった。別の64 KiB配列で、後で読む命令がない場合は null 代入の有無にかかわらず352 B。まず元の制御フローで死んだ参照を求め、次の大量確保、ホスト呼び出し、長い待機をまたぐ別名に絞って外す。
- **Rust が保持する参照。** 同期の変換中に使う参照は短い [RootScope](https://docs.wasmtime.dev/api/wasmtime/struct.RootScope.html) に閉じる。[OwnedRooted](https://docs.wasmtime.dev/api/wasmtime/struct.OwnedRooted.html) は参照先も生かすため、保持する処理と最後に手放す処理を対で記録する。[非同期 Servlet](../src/runtime_cli/binary_servlet/asynchronous.rs) では dispatch、完了、取消、タイムアウト後も実行中のタスクやリスナーが残り得る。[セッション](../src/runtime_cli/binary_servlet/sessions.rs)・ThreadLocal・共有キャッシュ等をリクエスト終了時に一律に解放しない。
- **到達可能性が観測される場合。** [弱参照](../src/wasm/bytecode/references.rs)、[finalization](../src/runtime_cli/finalization.rs)、Cleaner、モニター、`finally`、[reachabilityFence](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/Reference.html#reachabilityFence(java.lang.Object)) を考慮する。観測順を保証できない箇所は変更しない。WasmGC の参照を外すと回収可能になるだけで、個別の解放や回収時刻は保証されない。最適化のための `System.gc()` は挿入しない。[JLS 12.6](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.6)

### 5. 導入と効果の判定

**✅ [ビルド時の寿命解析レポート](../src/wasm/bytecode/lower/lifetime.rs)** `compile --lifetime-report FILE` を指定すると、最適化の対象となる生成位置ごとに、変換・見送り理由、取得できた範囲で最終使用位置、参照回数、保持フィールド、配列添字、実体化位置、同時生存数の上限を JSON に出す。不明な上限は未確定として扱う。対象は先行する変換後に残った `new`、`anewarray`、`newarray`。SDK 内部の割り当てや実行回数は含めない。[比較テスト](../tests/check-lifetime-report.sh) で CLI と設定ファイル、出力 Wasm の同一性、入出力とのパス衝突を確認する。

1. **解析結果を先に出す。** ビルド時の診断に生成位置、最後に必要な経路、外部に渡す箇所、保持するフィールド、同時生存数の上限、選んだ変換と見送り理由を出す。計測版だけで生成数、サイズ分布、公開率を取り、確保の累計と GC 後の保持量の両方で優先順位を決める。観測用の強参照を追加しない。
2. **小さく導入する。** 単一メソッドでの不要な参照の除去、単純な値の分岐別の実体化、プリミティブ配列の再利用、呼び出し先をまたぐ変換の順に進める。解析の上限を超えた場合は WasmGC を使う。既存の [弱参照](../tests/fixtures/WeakReferenceProbe.java)・[Cleaner](../tests/fixtures/CleanerProbe.java)・[finalization](../tests/fixtures/FinalizationProbe.java) に、ループでの前回値、例外時の別名、再入、非同期中断を加える。
3. **実アプリで比較する。** [管理 API の計測値](../src/runtime_cli/archive/management/memory.rs) で GC 回数、累計時間、使用量の最大値と回収直後の値を区別する。現在の使用量を累計割り当てバイトと混同しない。Rust 側の保持量、ピーク RSS、応答時間の p95、ビルド時間、Wasm と AOT 後のサイズも比較する。

試作は OpenJDK 21.0.2・25.0.2 と javawc で生成した Wasm の戻り値を、分岐別の生成224条件、配列の保持と再利用168条件で照合した。x86-64 Linux、Wasmtime 51.0.1、copying GC、計測用 Rust ホストで AOT 済みの各メソッドを新しい Store で実行した。事前初期化と測定前の GC を除き、CPU を固定し、実行順を交替して予熱5回・計測15回の中央値を3組取った。表の時間はその範囲。最終列だけは別実行で集計直前に明示的に GC を1回行い、[回収直後の使用量](../third_party/wasmtime/src/runtime/store/gc.rs) を測った。表は試作の結果。上記の部分的な実体化と固定添字配列の自動変換は本体に導入済み。呼び出し先をまたぐ一般化と実際の WAR の測定は未実施。

## 53. web.xml と同梱設定ファイルの読み込みをビルド時に済ませる

**設定値と利用方法が確定した箇所では、実行時のリソース検索、ストリーム生成、構文解析、設定オブジェクトの構築をまとめて省く。** ファイルの内容だけが確定する場合も、解析済みのデータを配布できる。固定値を参照するアプリには値か ID を渡し、検索や更新を扱う処理は共有 Rust ランタイムに置く。

### 1. web.xml で起動時に残っている仕事

WAR の [registrations](../src/wasm/bytecode/servlet/deployment.rs) は既にビルド時に `WEB-INF/web.xml` を読み、[配備情報の統合](../src/wasm/http/servlet/descriptor.rs) で `web-fragment.xml`、アノテーション、初期化処理の候補を扱う。生成 Wasm の `javawc-archive-servlet` セクションには [ServletMappings](../src/wasm/archive_runtime/servlet.rs) が JSON で入る。[起動時](../src/runtime_cli/binary_servlet.rs) にはこれを復号し、[Routing::new](../src/runtime_cli/binary_servlet/dispatch.rs) が URL を UTF-16 に変換して索引を作る。通常のリクエストで XML を再解析する費用は既にない。

URL 表の配布形式と検索方式を別々に評価した。1個の Servlet に完全一致パスを1,024件登録した WAR を変換し、実際の配備情報を使って比較した。準備時間は配備情報の復号と URL 索引の準備、検索時間は登録済みパス1件の照合を示す。

| 完全一致 URL の処理 | 準備 | 検索 | 配備情報 |
| --- | ---: | ---: | ---: |
| 現行の JSON と UTF-16 索引 | 230.0 µs | 66.5 ns | 20,939 B |
| JSON のまま起動時に UTF-8 のハッシュ表を構築 | 177.6 µs | 19.1 ns | 20,939 B |
| URL だけを整列済みのバイナリ表に変換 | 30.0 µs | 69.0 ns | 19,928 B |
| 同じ表に事前生成したハッシュ索引を追加 | 46.4 µs | 26.4 ns | 24,024 B |

**✅ バイナリ WAR の URL 検索で毎回の UTF-16 変換を削除。** [静的な登録と検索](../src/runtime_cli/binary_servlet/dispatch.rs)・[動的登録](../src/runtime_cli/binary_servlet/dispatch/registration.rs) は UTF-8 を使用する。[マッピングの優先順位判定](../src/runtime_cli/servlet_routing.rs) は UTF-16 のコンポーネントと共通化し、Java の孤立サロゲートを保持する。`tests/compare-servlet.sh` の `--default-mapping`・`--dynamic-servlets`・`--dynamic-filters` は両形式で各計11リクエストが Tomcat と一致した。

検索部分だけを Rust の最適化ビルドで比較した。ASCII の完全一致と不一致を半数ずつ、各回131,072回検索し、順序を交替して予熱4回、計測15回の中央値を取った。8件の登録で UTF-16 変換込み58.18 ns、UTF-8 ハッシュ検索13.80 ns、整列済み文字列の二分探索12.65 ns。1,024件ではそれぞれ57.97 ns、13.04 ns、62.87 ns。大きな表の検索が遅くなるため、整列済み表の二分探索は採用しない。上の表は変更前の試作値。

**✅ [URL 表のバイナリ化](../src/wasm/archive_runtime/servlet.rs)** バイナリ WAR の登録が8件以上で登録先と UTF-8 バイト長が各16ビットに収まる場合、登録順に格納する。ランタイムが版、件数、レコード長、UTF-8、登録先、JSON との二重登録を検査し、UTF-8 ハッシュ表を構築する。検索用索引は配布しない。小規模な表や範囲外の値には JSON を使う。旧形式の JSON 配列・オブジェクトも引き続き読み込める。新形式には対応ランタイムが必要。

同一の登録内容で復号・ハッシュ表構築・破棄を Rust release ビルドで交互に測定した。各回32,768件分を処理し、予熱4回、計測15回の中央値を表1個当たりで示す。WAR 全体の起動時間は含まない。

| 登録件数 | JSON | 新形式 | JSON 処理時間 | 新形式の処理時間 |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 628 B | 613 B | 3.39 µs | 2.79 µs |
| 32 | 1,156 B | 1,069 B | 7.60 µs | 5.98 µs |
| 128 | 3,268 B | 2,893 B | 23.96 µs | 14.45 µs |
| 1,024 | 22,980 B | 19,917 B | 161.29 µs | 92.54 µs |

[8件の静的登録](../tests/fixtures/ServletAddProbe.web.xml) に動的登録を追加する `bash tests/compare-servlet.sh --dynamic-servlets` と `--legacy-servlets`、少数登録の `--default-mapping` と `--dynamic-filters` を比較した。通常の Wasm とコンポーネントの各18リクエストが Tomcat 11・9 の参照結果と一致した。

- **起動時の変更を反映する。** 初期化処理が設定を変更しない場合はそのまま使う。[動的登録](../src/runtime_cli/binary_servlet/dispatch/registration.rs) がある場合は起動中の照会にも変更を反映し、完了時に影響する索引だけを更新する。完全一致・最長パス・拡張子・既定の優先順位、重複登録の失敗、フィルターの順序とディスパッチ種別、アクセス制御との整合を保つ。Servlet の生成、リスナー、`init()` は元のタイミングで実行する。[Jakarta Servlet 6.1](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1)
- **原文の取得を独立に扱う。** 試験 WAR では XML 内のコメントも Wasm に残っていた。`ServletContext.getResourceAsStream("/WEB-INF/web.xml")` や URL 経由の読み出しに備え、原文が必要なら元のバイト列を返す。配備のためには開かない。リソースの列挙も含めて観測されないと証明できた場合だけ削除する。

### 2. 同梱の .properties は使い方に合わせて変換する

[Properties.load](../src/wasm/bytecode/collections/map/properties/text.rs) は現在、8,192要素のバッファを作り、[PropertyLoadChunk](../src/runtime_cli/archive/properties.rs) で解析して順番に `put` する。この処理と同じ [Lines::feed](../src/java/properties.rs) をビルド時に呼び、対象 JDK の規則で解釈する。

| アプリ側の利用 | ビルド時の処理 | 実行時に残すもの |
| --- | --- | --- |
| 定数キーを読み、型変換した値だけを使う | 最後に設定された値を選び、整数・真偽値・文字列長などへ変換する。値による分岐も簡略化する。 | 設定取得そのものを省く。初期化や例外が観測される場合はその位置を保つ。 |
| キーは実行時に決まるが読み取り専用 | キーの索引、値の位置と長さを生成し、同じ資源の複数の利用箇所から共有する。 | キーを検索し、必要な値だけを Java の文字列にする。参照の同一性が必要ならロード単位で保持する。 |
| 既存の `Properties` に追加・変更する | 重複を含むキーと値の列を順序どおり保存する。 | ロード先ごとに同期と `put` の順を守り、既存値、`defaults`、ロード後の独立した変更を保つ。 |
| 外部ファイル、独自ローダー、任意の Reader、オーバーライドされた処理 | 由来や挙動を確定できない部分は変換しない。 | 既存の読み込みを使い、例外時の部分更新、ストリームの位置、開閉、サブクラスの副作用を保つ。 |

同じ名前のファイルが複数ある場合は、[アーカイブ内の検索順と出所](../src/java/binary_archive.rs)、呼び出し元のローダー、モジュールの可視性、対象リリースまで確認する。上書きされる可能性のある値を定数にしない。例えば Spring Boot の `application.properties` は同梱分を既定値の表にし、プロファイル、外部設定、環境変数、システムプロパティ、引数による選択と置換にはフレームワークの規則を適用する。通常の `Properties.load` にこれらの優先順位を追加しない。配備先の秘密情報をビルド環境から取り込まない。[Spring Boot の外部設定](https://docs.spring.io/spring-boot/reference/features/external-config.html)

**✅ [固定キーと値に依存する分岐](../src/wasm/bytecode/lower/fixed_properties.rs)** 検証済みのメソッドの冒頭で新しい `Properties` に自クラスの `getResourceAsStream` から一度だけ読み込む形を対象とする。直接渡す形と、`javac` が生成する単一ストリームの try-with-resources の正常・例外経路を識別する。メイン JAR に候補が一つだけあるファイルを ISO-8859-1 で解析し、重複キーは最後の値を採用する。定数キーの `getProperty` は文字列リテラルの既定値にも対応する。`Integer.parseInt`・`Long.parseLong`・`Boolean.parseBoolean` の ASCII 入力と UTF-16 の `String.length` を定数にし、結果が確定する前方分岐は実行される側だけを残す。全利用を変換できた場合だけ、ストリーム・辞書・読み込み処理を消す。

**✅ ローカル変数と読み取り専用メソッドを経由する参照** 読み込み前後でのローカル変数へのコピーを追い、同一クラスの `private static` メソッドがキーを1件読み取って整数・長整数・真偽値を返す場合と、同じ引数を転送する場合を対象に加えた。循環、同期、例外ハンドラー、変更や公開がある呼び出しは消さない。OpenJDK 8・11・17・21・25 と各5件が一致した。`JAVAWC_MEASURE_CASES=properties-alias` で Java 25 向けの同一 JAR を比較したところ、Wasm は265,396→115,850 B、デバッグ版での中央値は1,402,569→18.5 ns/回、検算値はともに416,000だった。毎回同じ設定ファイルを開く処理が整数式まで縮む例で、起動時に一度だけ読む場合の短縮率には換算できない。

[固定キーの試験](../tests/fixtures/FixedPropertiesProbe.java) では `limit` の更新前後で同一パスの JAR を再ビルドし、各出力を OpenJDK と比較する。Wasm に設定の識別用コメントと `property-load-chunk` が残らないことも検査する。[更新・参照比較・桁あふれ・不正エスケープ](../tests/fixtures/MutablePropertiesProbe.java) は実行時の変更や例外が失われないことを確認する。分割配布、名前付きモジュール、Spring Boot の別ローダー、実行時定義クラス、曖昧なパスも対象外。

**✅ [実行時キーの検索](../src/java/properties/index.rs)** 新しい辞書を外部に渡さず、引数で1回だけ検索して結果を返す形では、重複を解消した整列済みのキーと値、各エントリーの位置を格納する。全てが Latin-1 に収まる表は1バイト、それ以外は UTF-16 単位で保持する。同じ表は Wasm 内の1つの関数と初回に生成した配列を共有し、[ランタイム](../src/runtime_cli/archive/properties.rs) の `property-lookup` が二分探索して一致する値だけを新しい Java 文字列にする。[比較試験](../tests/fixtures/IndexedPropertiesProbe.java) では未登録・空・日本語・null のキーと文字列の参照比較を含めた。

**✅ [変更可能な辞書の初期化](../src/wasm/bytecode/collections/map/properties/text.rs)** 作成直後でまだ共有されていない `Properties` は、読み込み後に変更・公開する場合も、重複を残した設定をビルド時に解析し、通常の読み込みと同じ順で `put` できる。既定値の辞書を渡すコンストラクターと、読み込み前に文字列リテラルを使う `setProperty` も保持する。既存の値への上書きと、読み込み後に既定値を変更した場合を比較した。サブクラスや解析に失敗するファイルでは従来のストリーム処理を保つ。[比較試験](../tests/fixtures/PreparedPropertiesProbe.java) で別々に生成した辞書の独立性と値の参照を確認した。以上の比較は `bash tests/compare-runtime.sh --properties-load` で OpenJDK 8・11・17・21・25 各5件が一致した。

実装前後の Java 25 向け Wasm をデバッグ版 CLI で実行した。各10回を12組、実行順を替えて3回ずつ測り、各回の先頭2組を除いた中央値を示す。入力は小規模な設定ファイルで、いずれも変更前は呼び出すたびに読み込む。時刻取得の費用も含み、固定キーの変更後は単純な整数式の時間である。

| 操作 | 変更前 | 変更後 |
| --- | ---: | ---: |
| 固定キー2件を用いた整数式 | 521 µs | 31 ns |
| 2種類のキーを交互に指定し文字列長を取得 | 399 µs | 14.4 µs |
| 変更可能な辞書を返して件数を取得 | 403 µs | 121 µs |

### 3. 固定キーだけを読む場合の試作

JAR に `settings.properties` を入れ、入力 `x` に対して次の式を評価した。重複する `limit` の最終値は173で、Unicode エスケープと継続行を含む `label` は `日本-west` になる。設定の参照がこの式に限られると確認できれば、計算は `x * 173 + 7` になる。

```java
return x * Integer.parseInt(p.getProperty("limit"))
       + p.getProperty("label").length();
```

| 1回の処理 | 32キー | 512キー |
| --- | ---: | ---: |
| 毎回 `getResourceAsStream` と `Properties.load` を実行 | 2.30 ms | 36.33 ms |
| ビルド時に解析したキー・値を毎回新しい `Properties` に入れる | 337 µs | 4.68 ms |
| 一度ロードした `Properties` を再利用し、キー検索と整数変換を実行 | 37.7 µs | 40.2 µs |
| 型変換まで済ませた整数式のみ | 4.8 ns | 5.0 ns |

毎回読み直すコードでは、事前解析だけでも処理時間が約7分の1になった。既に起動時に一度だけロードしている場合は3行目が比較対象になる。最終行は単純な整数計算の時間であり、設定が動的に変わる場合には適用できない。

試作でキーと値を全て Java リテラルとして展開すると、単独メソッドの Wasm が32キーの45,065 Bから512キーの164,327 Bに増えた。整数式だけの版はどちらも5,508 Bだった。どちらの版でも元ファイルの識別用コメントと `property-load-chunk` の import は消えた。一般の辞書にはデータ表とランタイムの共通処理を使い、各キーに対応するコード生成を避ける。外部へ返す String を一律にインターンしない。

### 4. ResourceBundle と文字コードの互換性

**✅ [同梱バンドルの事前解析](../src/wasm/bytecode/collections/resource_bundle/load.rs)** ビルド時に [Properties の共通パーサー](../src/java/properties.rs) でキーと値を登録順に表にする。Java 8 は ISO-8859-1、Java 11 以降は UTF-8 と ISO-8859-1 で結果が一致する ASCII 入力が対象。不正なエスケープ、実行時の文字コード選択が必要な入力、原文より2バイト以上大きくなる表は従来の読み込みを使う。原文のリソース取得、親バンドルの探索、クラス形式との優先順位は維持する。新しい Wasm は [ランタイム](../src/runtime_cli/archive/properties.rs) の `packed-bundle-entries` を使い、キャッシュミス時に新しい文字列と辞書を作る。クラス初期化時に文字コードの指定も保持する。

[比較テスト](../tests/fixtures/PackedBundleProbe.java) はキーのエスケープ、継続行、重複キー、空の値、孤立サロゲート、親の値の上書き、キャッシュ解除後の参照、文字コード設定変更、不正なエスケープを含む。`bash tests/compare-runtime.sh` の `--bundle-cache`、`--bundle-encoding`、`--bundle-control`、`--bundle-language`、`--bundle-loader` で OpenJDK 8・11・17・21・25 各10件と一致した。

Java 25 向けに同一 JAR の変換前後で生成した Wasm を同じデバッグ版ランタイムで実行した。毎回 `clearCache()`、`getBundle`、先頭キーの文字列長取得を行い、20回の平均を10組、各版3回実行した。各回冒頭の2組を除いた中央値は8キーで326 µsから224 µs、128キーで2.33 msから2.14 msになった。生成サイズは8キーで410,492 Bから408,076 B、128キーで413,605 Bから411,189 Bになった。通常のキャッシュヒットは計測に含まない。

- [Properties.load(InputStream)](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html) は ISO-8859-1、`load(Reader)` は Reader が返した文字を解釈する。`PropertyResourceBundle(InputStream)` は対象 JDK と文字コード設定に従う。同じバイト列でも読み方が異なれば表を共有しない。入力に不正なエスケープがあれば初版は元の読み込みに戻し、未実行の分岐でビルドを失敗させない。
- **✅ PropertyResourceBundle の文字コード固定を実装・比較済み** Java 11 以降はクラス初期化時に `java.util.PropertyResourceBundle.encoding` の未指定を含む設定を保持する。Java 8 のバイト入力は ISO-8859-1 を使う。`bash tests/compare-runtime.sh --bundle-encoding` で Java 8・11・17・21・25 の各 4 ケースを照合した。ストリーム、Reader、初期化あり・なしの Class.forName を区別し、設定変更後の読み取りも比較した。

### 5. 検証範囲と導入順

リポジトリ外の試作で、設定ファイルは現行パーサーの出力から比較用の Java コードを生成し、同じ JAR から javawc で作った Wasm を実行した。OpenJDK 21.0.2・25.0.2 と結果を照合し、解析済みの全エントリを適用した表と通常ロードした表の一致も確認した。計測は初期化後のループを `System.nanoTime()` で囲み、1回あたりに換算した。起動時間、キャッシュ初期構築、GC 後の保持量は含めていない。

URL 表は生成 Wasm から取り出した配備情報を用い、Rust release ビルドで完全一致の準備と照合だけを測った。8件と1,024件の表で一致・不一致の計4,128入力を照合した。バイナリ版も URL 以外の設定は JSON のままで、表の検証を含む。両試作とも x86-64 Linux で CPU を固定し、実行順を交替して予熱5回・計測15回の中央値を3組取り、その中央値を示した。

**✅ [既存の辞書への読み込み](../tests/fixtures/SharedPropertiesProbe.java)** `static void load(Properties p)` の本体が自クラスの固定リソースを開き `p.load(...)` するだけの場合、実行時に型が厳密に `Properties` なら辞書のモニターを取得して解析済みの全項目を元の順に適用する。例外時もモニターを解放する。null とサブクラスはストリーム生成を含む元の処理を通る。再入、上書き、既定値、別名、サブクラスでの `load` と `put`、null を含む `--properties-load` が OpenJDK 8・11・17・21・25 と各6件一致した。Java 25 向けの `properties-shared` で同じ辞書に繰り返し読み込む中央値はデバッグ版で1,300,790→671,479 ns/回。通常経路も残すため Wasm は270,105→270,616 B に増えた。

任意の呼び出し先で変更や公開が起こり得る場合は辞書の参照を保持する。[Properties](../tests/fixtures/PropertiesProbe.java)・[バンドル](../tests/fixtures/PropertyResourceBundleProbe.java)・[動的登録](../tests/fixtures/ServletDynamicMappingProbe.java)・[フィルター](../tests/fixtures/ServletFilterMappingProbe.java) の比較試験に加え、設定だけを変更した再ビルドで古い結果が残らないことを確認する。実際の WAR で起動時間、初回利用、定常時の応答、GC 時間、原文と索引を合わせたサイズを測る。

## 54. JAR・WAR のリソースを LZ4 HC 9 で格納し、仮想クラスを要求時に生成する

**採用方針。** 同梱リソースの圧縮は LZ4 HC レベル9に統一する。圧縮器と展開器は共通の Rust ランタイム側に置く。アプリごとに生成する Wasm は1ファイルで、元の `.class` や生成済みの仮想 `.class` を格納しない。実装を含む元の JAR・WAR をそのまま退避する経路も廃止する。

### 1. クラスの扱い

| 用途 | Wasm に保持する情報 | 実行時の処理 |
| --- | --- | --- |
| 通常のメソッド呼び出し | 変換済みの Wasm コードと実行に必要なメタデータ | コンパイル済みの関数を呼ぶ。 |
| 標準クラスとモジュール記述子 | Java リリース、モジュール名、クラス名、長さ、CRC | Rust ランタイムに登録した宣言から仮想クラスを生成する。 |
| アプリと依存ライブラリのクラス取得 | 定数の種類と値、型階層、フィールド、メソッド宣言、属性、実装を識別するダイジェスト | [宣言情報](../src/java/classfile/image.rs)から仮想クラスを生成する。元のメソッド本体をリソースとして返さない。 |
| 遅延リンク、別ローダーでの再定義、署名の照合 | 必要な場合に命令とオペランド、例外表、検証用の情報を保持する。複数のキーから同じ実装を参照できる。 | 既存のリンカーや検証器に渡す実装をメモリ上で再構成する。動的定義ではダイジェストと宣言の両方を照合する。 |

`javawc.archive-classes` と `javawc-class-bindings` にクラスを ZIP で保存する従来の出力をやめた。これらを持つ既存 Wasm の読み込みは維持する。遅延リンク用の情報からは実装を復元できるため、配布形式を機密保護の手段として扱わない。

[JarURLConnection](../src/wasm/bytecode/resource/url/jar.rs) と [ServletContext](../src/wasm/http/servlet/binary_resources.rs) が参照する入れ子の JAR でも、クラスの部分を[仮想エントリー](../src/wasm/archive_runtime/resources/archive.rs)として管理する。JAR 全体をバイト列として取得したときの配置やハッシュは元の JAR と異なる場合がある。署名付きの `JarFile` は元の署名対象を検証してから署名者を公開する。外部ファイルとして開いた JAR、通常の ZIP・gzip API の形式は変更しない。

### 2. 圧縮と読み出し

**✅ 組み込み JAR の範囲読み取りを実装・比較済み** `JarURLConnection` の ZIP 読み取りを共通のブロックキャッシュに接続した。コンパイル時は開いている配備物からルート JAR の仮想ビューを作る。[48 MiB の格納エントリを 2 本のストリームで読む比較](../tests/measure-jar-range.sh) は OpenJDK 8・11・17・21・25 と一致した。この環境の開発ビルドで Java 25 の最大 RSS はコンパイル時 207,184 → 167,644 KiB、初回実行時 174,960 → 127,724 KiB、再実行時 163,316 → 110,900 KiB。署名あり・なしの仮想クラス、相対 URL、Spring Boot の入れ子探索も Java 25 で比較した。

- [リソース表](../src/wasm/archive_runtime/resources.rs)を `javawc.resources.lz4.v1` カスタムセクションに格納する。クラスパスと Web 側の URL、アクセス権、列挙順、MIME、時刻を個別に保ち、同じ種類・内容の本体を共有する。
- 通常のリソースは最大256 KiB の独立ブロックに分ける。64 B 未満のデータや圧縮しても小さくならないブロックは無圧縮で格納する。クラス用レコードは1件ずつ扱う。圧縮方式の選択をアプリに持ち込まない。
- [ストリーム](../src/wasm/bytecode/resource/stream.rs)からは論理位置と長さを渡す。ランタイムは該当するブロックを展開して原長と CRC を照合する。展開済みの不変データはストアごとに最大4 MiB まで共有し、各ストリームの位置と Java の変更可能な配列は分ける。組み込み JAR を開く場合も `ResourceFile::read_at` で必要な範囲を読む。
- [静的配信](../src/runtime_cli/binary_servlet/static_files.rs)ではビルド時に長さと ETag 用のハッシュを記録する。通常の GET や Range は指定範囲のみ、HEAD や 304 は本文の展開なしで扱う。内部の LZ4 圧縮によって HTTP の `Content-Encoding` は変えない。

### 3. 圧縮時間をかける価値がある形式

採用前の試作で Bootstrap 5.3.9 と Font Awesome 4.7.0 の WebJars 260件、および Tomcat Embed Core 11.0.27 のクラス以外の139件をファイル単位で比較した。サイズは索引を除く WebJars の本体合計、時間は全件を1回ずつ処理した値。原本の DEFLATE は実際の ZIP 内のバイト列を両実装に渡した。

| 方式 | WebJars の格納量 (B) | 圧縮 (ms) | 展開 (ms) | Tomcat 139件の展開 (ms) |
| --- | ---: | ---: | ---: | ---: |
| 無圧縮のコピー | 10,994,036 | — | 0.81 | 0.18 |
| 原本の DEFLATE を zlib-rs で展開 | 2,464,722 | — | 11.18 | 2.31 |
| 原本の DEFLATE を libdeflate で展開 | 2,464,722 | — | 6.51 | 1.42 |
| LZ4 通常 | 4,053,400 | 15 | 2.27 | 0.49 |
| **LZ4 HC 9** | **3,028,263** | **206** | **1.93** | **0.38** |
| LZ4 HC 12 | 2,998,759 | 496 | 1.85 | 0.38 |
| zstd 3 | 2,584,927 | 26 | 6.07 | 1.44 |
| **zstd 9** | **2,323,000** | **135** | **5.29** | **1.33** |
| zstd 19 | 2,170,740 | 2,409 | 6.47 | 1.35 |
| Brotli 6 | 2,268,535 | 175 | 15.00 | 3.37 |
| Brotli 11 | 2,010,694 | 11,285 | 17.65 | 3.96 |

AMD Ryzen AI 9 465、x86-64 Linux、Rust release、1 CPU 固定。liblz4 1.9.4、libzstd 1.6.0、libbrotli 1.1.0、libdeflate 1.19、zlib-rs 0.6.9 を使用。全出力を原文と照合した。圧縮は3回の中央値。展開は確保済みの出力先へ書き、順番を入れ替えて予熱3回・計測15回の中央値を3組取り、その中央値を示した。I/O、索引探索、CRC、Wasm 境界、HTTP、GC は時間に含めていない。

[LZ4 HC](https://github.com/lz4/lz4) レベル9は、WebJars で zstd 9 より約705 KB 大きく、展開時間は約36%だった。レベル12は圧縮時間が2倍以上になり、削減量は約30 KB にとどまった。比較に用いた他の圧縮器は追加しない。上表はコーデック単体の試作値で、起動時間やアプリ全体の処理速度は別に評価する。

### 4. 実装後の配布サイズと互換性

同じ入力を Java 25 向けに CLI で変換し、索引・コードを含む Wasm 全体を比較した。数値には LZ4 HC 9、重複排除、クラスの格納方法の変更および比較時点間の他のコード生成の変更が含まれる。実行時間や常駐メモリの削減率を示すものではない。

| リポジトリ外の試験入力 | 変更前 (B) | 変更後 (B) | 削減率 |
| --- | ---: | ---: | ---: |
| Servlet と WebJars 2個を含む WAR | 26,899,534 | 6,578,501 | 75.5% |
| Tomcat のリソース139件を読む JAR | 5,266,381 | 2,092,385 | 60.3% |

- 上記2件のデータセグメントと全リソースレコードを展開して検査した。旧クラス格納セクションもクラスファイルのマジック値も検出されなかった。139件の読み出しは OpenJDK 25 と件数、総量（2,405,745 B）、連結 CRC32 が一致した。
- [JAR のクラス取得](../tests/fixtures/JarClassResourceProbe.java)で署名の有無と独自ローダーによる再定義、[バージョン付きクラス](../tests/fixtures/VersionedClassResourceProbe.java)で元の実装の呼び出しを確認した。標準型とアプリ型の仮想クラス読み出しを Java 8・11・17・21・25 のターゲットで確認した。
- [Servlet のライブラリ比較](../tests/fixtures/ServletLibraryProbe.java)は通常の Wasm と WASI HTTP Component の各11要求で Tomcat と一致した。さらに 682,034 B の CSS ソースマップで、全件、HEAD、304、ブロック境界をまたぐ単一・複数範囲の 206、範囲外の 416 を照合した。
- 回帰試験は `cargo test --lib -- archive_runtime::resources::tests classfile::image::tests war_class_resources_are_generated_from_declarations`、`bash tests/compare-runtime.sh --jar-class-resources --signed`、`bash tests/compare-servlet.sh --libraries` で実行する。

## 55. リソースの格納位置をそろえ、アプリごとの索引と読み出し時のコピーを減らす

第54節の LZ4 HC 9、単一 Wasm、`.class` 非同梱を維持する。第1～5項は設計と採用前の試算。第6項に実装範囲と生成物の比較結果を記す。

### 1. ZIP の無圧縮エントリーをクラスパスと同じ位置で区切る

[仮想 JAR の組み立て](../src/wasm/archive_runtime/resources/archive.rs)では、クラスや入れ子の JAR の前後でブロックを切る。通常の `STORED` エントリーは直前の ZIP ヘッダーと続けて256 KiB ごとに区切るため、クラスパス側でファイル先頭から区切ったブロックと一致しにくい。今回の例では先頭が38 B ずれ、8 MiB 分の32ブロックすべてが重複した。

ビルド時にエントリーのデータ開始位置と長さを使い、ヘッダー、本文、後続の領域を分ける。本文には[既存のブロック共有](../src/wasm/archive_runtime/resources.rs)を適用する。ZIP のバイト列、順序、圧縮方式、CRC、署名検証、各ストリームの位置は維持する。ヘッダーの分割で増えるレコードと参照も数え、総量が小さくなる場合に採用する。`DEFLATED` の圧縮列は展開後の本文と共有できない。

| 8 MiB の `STORED` エントリーの内容 | 現行 Wasm (B) | 境界をそろえた Wasm (B) | 削減率 |
| --- | ---: | ---: | ---: |
| 疑似乱数列 | 17,735,287 | 9,346,156 | 47.3% |
| 第54節の WebJars の CSS・JS・ソースマップを連結した先頭8 MiB | 4,641,025 | 2,798,981 | 39.7% |

[JAR の範囲読み出し試験](../tests/fixtures/JarRangeProbe.java)に、`JarFile` と `Class.getResourceAsStream` の両方で全文を読んだ CRC32 と、ZIP の格納方式・圧縮後サイズの出力を追加した。先頭、末尾へのスキップ、EOF、独立した2本のストリーム、次のエントリーの結果も OpenJDK 25.0.2 と一致した。どちらも同一の大きなファイルが両経路で読めるようにした試験で、一般の JAR の削減率には換算しない。

### 2. リソース検索表のうちアプリに固有の部分だけを生成する

1 B の `one.txt` を `One.class.getResourceAsStream("/one.txt")` で読むプログラムでも、937,968 B の Wasm に[名前・検索行・エントリー・URL の4表](../src/wasm/bytecode/resource.rs)が564,576 B あった。さらに、Java 25 向けの5成果物で、標準クラスなどの仮想リソースを指定する `PLATFORM` レコード2,075件（129,566 B）が同じ順でバイト単位で一致した。これらへの参照は別に8,300 B ある。

- **定数パスを直接参照する。** 呼び出し先のローダー、名前の解決、モジュールの可視性、選択されるバージョンを確定できれば、ペイロードのキー、位置、長さから毎回独立したストリームを作る。動的な検索や列挙が残れば必要な表も残す。見つからない場合の `null`、例外、独自ローダーの副作用を維持する。
- **動的検索用の共通部分をランタイムに置く。** Java リリースと宣言の版ごとに共通の名前・URL・長さ・CRC を引けるようにし、Wasm には有効なモジュール、追加・上書き、探索順の差分を持たせる。標準クラスの仮想生成は現行のまま。版の照合、同名リソースの列挙順、`module-info.class`、親子ローダー、複数 Wasm の分離を確認する。
- **表を残す場合の比較案。** 4表をそれぞれ最大256 KiB に区切って HC 9 で圧縮すると、上の1 B の例で計104,165 B、Tomcat の139件で611,244 → 111,225 B だった。これは表の本体だけの試算。ランタイムで必要な表だけを初回に展開する案と共通索引案を、起動時間、初回検索、定常時の検索、保持量で比較する。両案の削減量は重なる。

### 3. JAR として開かれないことを証明できる場合は ZIP 用の表を生成しない

通常の `DEFLATED` エントリーでは、クラスパス用の HC 9 本文に加え、[仮想 JAR](../src/java/binary_archive.rs)用に元の圧縮列が残ることがある。AOT で[アーカイブを開く処理](../src/wasm/bytecode/resource/url/jar.rs)への到達性をアーカイブ単位で調べ、参照するコードと専用データを一緒に除去する。呼び出し元に `JarFile` が現れないという条件だけでは不十分。外部に渡る URL、独自ハンドラー、署名の検証、反射・動的ロード、Spring Boot の探索、Servlet からの JAR 取得などで判断できない場合は保持する。

第54節の Tomcat の139件をストリームで読む例から、試験用にルート JAR の表と専用ブロックだけを取り除くと、2,093,964 → 1,628,546 B（22.2% 減）。件数、総量2,405,745 B、連結 CRC32 は OpenJDK と一致した。同じ操作を `JarURLConnection.getJarFile()` を呼ぶ試験に適用すると表の参照で失敗した。この試算では参照コードが残っており、特定の実行で成功したことを削除の根拠には使わない。

自分自身の `Read.class` をストリームで読む例では、元のクラスが602 B、仮想クラスは表の削除前後とも620 B だった。第54節の仮想化で元のクラスと長さが変わり得るため、この経路では現行ランタイムの仮想クラスを互換性の比較対象とする。

### 4. 小さなファイルをまとめる効果を入力ごとに判定する

隣り合う単独参照の小ファイルを連結して HC 9 に渡す。各ファイルの論理位置と長さは保ち、クラス、共有済みブロック、頻繁に単独で読むファイルを分離する。今回の形式では単独のレコードごとにヘッダー17 B と参照4 B がかかる。64 B 未満のファイルもまとめると圧縮対象になる。

| 入力 | 現行 Wasm (B) | 4 KiB まで連結 (B) | 16 KiB まで (B) | 64 KiB まで (B) |
| --- | ---: | ---: | ---: | ---: |
| ID と名前が異なる設定ファイル4,096件、計206,676 B | 2,211,736 | 1,957,823 | 1,954,687 | 1,953,434 |
| Tomcat 139件のうち4 KiB 以下を候補にした場合 | 2,093,964 | 2,089,084 | 2,080,770 | 2,079,954 |

設定ファイルでは4 KiB と64 KiB の差は4,389 B。Tomcat でも単体8 KiB 以下、連結後64 KiB 以下まで広げた場合の削減は1.68% だった。まず4 KiB を候補にし、全件走査に加えてキャッシュが空のときに1件だけ読む時間と展開量を測る。まとめた領域に破損がある場合の影響範囲も確認する。

### 5. 実行時の割り当てとキャッシュの見直し

| 対象 | 変更案 | 検証方法 |
| --- | --- | --- |
| 起動時の登録 | `Records::register` のレコードごとの `Bytes::copy_from_slice` を、所有権を持つリソースセクションからの範囲参照に変更する。Wasm 全体を保持し続けない。 | 小ファイル多数の WAR で確保回数、起動時の最大 RSS、登録後とアンロード後の保持量を比較する。 |
| Java の配列への読み出し | [ResourceBytes と ResourceCopy](../src/runtime_cli/archive/filesystem/zip_file.rs)で、複数ブロックを一時 `Vec` に連結する処理を省く。範囲と各ブロックを検証したうえで、変更可能な Java 配列に順に転送する。 | 境界をまたぐ読み出しでコピー量と最大 RSS を測る。後続ブロックの CRC 不一致時に既存の宛先配列が部分更新されないことを確認する。 |
| 展開済みデータの保持 | 無圧縮の通常レコードは不変な原本の検証成功を記録し、同じ領域を指す参照で4 MiB の展開キャッシュを消費しない。大きな順次読み出しでのキャッシュへの登録抑制も比較する。 | 繰り返し読む設定ファイルと大きな静的ファイルの走査を交互に実行し、再展開回数、CRC 計算量、応答時間を測る。 |

**試作の範囲。** Java 25 向けに同じ開発版 CLI で生成した Wasm を基準とした。第1・4項では `javawc.resources.lz4.v1` 内のブロックと参照を組み直し、各表の展開後の内容と仮想クラス用レコードを元と照合した。新規ブロックと表の圧縮試算には liblz4 1.9.4 の HC 9 を使用した。試作では生成コード内の表キーを固定し、元の JAR を置かないディレクトリで現行ランタイムを実行した。実装時はブロック確定後にキーを再計算し、参照側にも反映する。第4項の全件読み出しも総量と連結 CRC32 が OpenJDK と一致した。速度と RSS の改善幅は未測定。

### 6. 実装範囲と比較試験

- [格納処理](../src/wasm/archive_runtime/resources/archive.rs)は通常の `STORED` 本文を256 KiB 以上なら先頭から区切る。4 KiB 以上256 KiB 未満では既存ブロックと共有できる場合に区切る。クラスパスと Web の各表では、4 KiB 以下の小ファイルを合計4 KiB までまとめ、同じ表で繰り返すファイルは独立させる。閾値は固定で、全配置の圧縮結果を比較する処理は入れていない。
- [名前・検索行・エントリー・URL](../src/wasm/bytecode/resource.rs)も HC 9 の対象にした。最初の3表は必要になった時点で初期化し、URL は要求された範囲を取得する。`resource-index` が検証済みのリトルエンディアンの値を Wasm の16・32ビット配列へ転送する。生成物にはこのインポートと新しいレコード種別に対応するランタイムが必要。従来の名前形式のレコードも読み込める。
- [標準クラスの仮想リソース](../src/wasm/archive_runtime/resources.rs)は、モジュール名とクラス名から求めた8 B のキーをリリース別のランタイム共通表で解決する。モジュール記述子は従来の名前形式を保つ。Wasm は長さと CRC を引き続き保持する。探索順やアクセス権を含む検索表はアプリごとに圧縮して保持する。
- [呼び出しの変換](../src/wasm/bytecode/lower.rs)は、通常の名前なしモジュールで自クラスのリテラルから呼ぶ `Class.getResourceAsStream` を対象にする。一意な定数パスは範囲から新しいストリームを生成する。動的な名前はパッケージと先頭のスラッシュを処理して組み込みローダーの検索を呼ぶ。他の呼び出しから JAR が必要なら引き続き生成する。独自ローダーで定義されたクラス、Spring Boot の分離ローダー、名前付きモジュールは従来経路に残す。
- [リソースの出力](../src/wasm/archive_runtime/resources.rs)では、ブロック数を先頭に書き戻し、圧縮済みのバッファに索引を追記する。[分割時](../src/wasm/split/emit.rs)は各レコードを元の Wasm から参照し、分割先のセクションに直接書き出す。入力 JAR の SHA-256 はリソースの照合と分割レポートで共用する。
- Linux の開発版 CLI で 32 MiB の乱数ファイルを無圧縮で収めた依存 JAR を `--split-jar` で分割した。変更前後を交互に各3回測定し、コンパイル時の最大 RSS の中央値は 241,512 KiB から 231,496 KiB に減少した。単一出力、分割した本体とライブラリ、分割レポートはそれぞれ変更前とバイト単位で一致した。
- [分割時の参照解析](../src/wasm/split/emit.rs)では、移動する関数の参照先を分割先ごとに集約する。本体に残る関数は必要なデータセグメントだけを記録する。複数のライブラリが使う文字列は関数番号順で最初の参照元に配置する。例外の行番号は命令と行番号表を順に読み、再符号化後の位置に更新する。
- アプリと依存 JAR にそれぞれ 5,000 個の整数演算メソッドを置き、Linux 開発版 CLI で比較した。分割した本体・ライブラリ・JSON は変更前と一致した。コンパイル全体の `malloc`・`calloc`・`realloc` 呼び出し数は 3 回の中央値で 2,105,622 回から 2,064,018 回に減り、要求サイズの累計は約 8.4 MiB 減少した。別途各 5 回測った最大 RSS の中央値は 116,848 KiB から 119,156 KiB に増えた。実行時間の改善は確認していない。
- [分割 JAR のロード](../src/runtime_cli/split.rs)では、本体と各分割ファイルのリソースから所有者番号を除いたサイズを計算し、復元先を一度に確保する。復元したバッファをそのまま登録し、各分割ファイルの読み込み用バッファはリンク後に順次解放する。[比較試験](../tests/compare-split-jar.sh)では、複数ブロックにまたがるリソースの読み出しを OpenJDK と照合する。
- 単一 Wasm の登録時にはリソースセクションを1回コピーしてレコード間で共有する。Java のバイト配列に渡す前に全ブロックを検証し、連結用バッファを介さず順に転送する。無圧縮の通常レコードは検証済み状態だけを保持する。1回の要求が4 MiB を超える場合は読み出したブロックをキャッシュに新規登録しない。小分けの連続読み出しは通常のキャッシュ対象になる。

第1～4項と同じ入力を Java 25 向けに変換し、生成した Wasm 全体を比較した。変更前は第55節の試作時に保存した成果物、変更後は既定の名前変換を有効にした開発版 CLI の出力。並行して進んでいた他のコード生成の変更も含む。

| 入力 | 変更前 (B) | 変更後 (B) | 削減率 |
| --- | ---: | ---: | ---: |
| 1 B のファイルへの定数パス | 937,968 | 295,073 | 68.5% |
| Tomcat 139件のストリーム取得 | 2,093,964 | 944,342 | 54.9% |
| 設定ファイル4,096件 | 2,211,736 | 490,161 | 77.8% |
| 無圧縮の疑似乱数8 MiB を2経路で取得 | 17,735,287 | 8,763,089 | 50.6% |
| 無圧縮の WebJars 由来のテキスト8 MiB を2経路で取得 | 4,641,025 | 2,215,919 | 52.3% |
| Servlet と WebJars 2個を含む WAR | 6,581,950 | 5,929,427 | 9.9% |

先頭3例で `resource-zip-open` が消え、2経路で取得する2例では残ることを確認した。6例と自クラスを読む例について、データセグメントと展開した全レコードを検査し、クラスファイルのマジック値や旧クラス格納セクションがないことを確認した。上表の削減率は配布サイズの値であり、実行時間や最大 RSS の改善率を示すものではない。

[ストリーム専用アプリの比較](../tests/compare-packed-resources.sh)は `bash tests/compare-packed-resources.sh 8 11 17 21 25` で実行する。各ターゲットで不要な ZIP インポートがないことを調べ、元の JAR を移動した後で絶対・相対パス、空ファイル、欠落、null、ストリームの独立性、ブロック境界を越える転送を OpenJDK 25 と照合した。[Servlet の比較](../tests/compare-servlet.sh)は通常の Wasm と WASI HTTP Component の各11要求で Tomcat と一致した。

Java 25 向けの署名付き JAR、相対 URL、バージョン別クラスの再定義、ディレクトリ列挙、ストリーム、[名前付きモジュール](../tests/compare-module-resources.sh)の比較も通過した。第54節と同じ [48 MiB の部分読み出し](../tests/measure-jar-range.sh)で最大 RSS はコンパイル時166,356 KiB、初回実行時126,456 KiB、再実行時108,540 KiB。開発ビルドで各1回の測定であり、第54節との差は小さい。今回の変更による速度と常駐メモリへの効果は引き続き測定する。

## 56. リソースの利用方法に応じて検索表と一時メモリを減らす

第55節に続いて以下の4項目を実装した。リソースは単一 Wasm に同梱し、LZ4 HC 9 で圧縮する。仮想クラスの生成方法は維持する。新しいランタイムは従来のリソースも読める。列差分のレコードや `resource-window` を使う Wasm には対応版のランタイムが必要になる。

### 1. リンク完了後に参照のない表を出力から外す

[Table::build](../src/wasm/bytecode/resource.rs) は名前・検索行・エントリー・URL の4表に内容から求めたキーを付け、格納を保留する。[リンカー](../src/wasm/bytecode/link.rs)は、圧縮済みの関数本体や生成したヘルパーを含めて `i64.const` を調べる。キーへの参照を確認した表だけを[格納処理](../src/wasm/archive_runtime/resources/index.rs)に渡す。別の整数定数が偶然同じ値を持った場合も安全側に倒して表を残す。

削減対象はこの4表に限る。本文、ホストから読む Web・JAR の表、クラスのリンク・再定義用データは独立して保持する。定数パスの例では名前と検索行を削除できた。動的に名前を指定する例では4表とも残った。

同じ入力を Java 25 向けに変換し、Wasm 全体のサイズを比較した。変更後の値は第2項以降の効果も含む。比較に用いた2つの開発版 CLI では、同梱する標準クラスの件数にも小さな差がある。

| 入力 | 変更前 (B) | 変更後 (B) | 削減率 |
| --- | ---: | ---: | ---: |
| 1 B の `one.txt` を定数パスで読む | 295,768 | 225,952 | 23.6% |
| 同じプログラムに未使用の小ファイル4,096件を同梱 | 459,258 | 262,931 | 42.7% |
| 自クラスの仮想 `.class` を読む | 293,462 | 223,488 | 23.8% |
| Tomcat 139件を動的に検索 | 945,001 | 897,330 | 5.0% |
| 設定ファイル4,096件を動的に検索 | 490,762 | 340,582 | 30.6% |
| 無圧縮の疑似乱数8 MiB を2経路で取得 | 8,763,795 | 8,719,612 | 0.5% |
| Servlet と WebJars 2個を含む WAR | 5,930,103 | 5,850,484 | 1.3% |

### 2. 動的検索に残る整数表を列ごとに差分化する

[検索行とエントリー](../src/wasm/bytecode/resource.rs)は1行9個の32ビット整数である。行を分断しない最大256 KiB のブロックごとに、列内の隣接値の差を32ビットの循環演算で取り、下位から同じ位置のバイトを集める。行の後ろの参照番号列は独立して差分化する。名前と URL の文字列には適用しない。

[変換と逆変換](../src/wasm/archive_runtime/resources/index.rs)はブロック単位で完結する。元データの無圧縮・HC 9 圧縮と比較し、行数4 B 込みで小さくなる場合にだけ差分形式を採用する。ランタイムでは展開長と行数を検査し、元のバイト配置に戻してから CRC32 を照合する。Wasm 内の検索ロジックや論理オフセットは変わらない。

| 2つの整数表の格納量（固定ヘッダーを除く） | 変更前 (B) | 変更後 (B) |
| --- | ---: | ---: |
| Tomcat 139件 | 68,348 | 20,403 |
| 設定ファイル4,096件 | 171,305 | 20,831 |

### 3. 組み込みリソースの連続した `read()` をまとめて転送する

[ArchiveInputStream](../src/wasm/bytecode/resource/stream.rs) は不変の本文を指す64ビットのキーを保持する。継承できない内部クラスなので、[仮想呼び出し](../src/wasm/bytecode/link.rs)では Wasm 内で型が一致すれば直接メソッドを呼べる。別のモジュールに渡した場合も、ストリームを開いた側の本文キーを使う。

- 最初の読み出しや連続しない位置でのキャッシュミスでは1 B を取得する。次の位置が続けば最大4 KiB に広げる。モジュール内で作業配列を共有し、本文キーと絶対位置で照合する。ストリームへの参照は保持しない。
- [ランタイムによる補充](../src/wasm/archive_runtime/resources.rs)はファイル末尾と現在の圧縮ブロック末尾で止める。次のブロックに破損があっても、その部分を要求するまでエラーは生じない。読み取り位置は成功した `read()` ごとに1 B 進む。
- 一般の `InputStream`、独自実装、ファイル、ソケットの読み方は変えない。`BufferedInputStream` の明示的なバッファサイズや `mark`・`reset` の動作を保つ。

Tomcat の properties の先頭64 KiB を1 B ずつ読み、順序に依存するハッシュを計算した。単一ブロックを先頭から走査する場合、本文の転送は65,536回から17回に減る。ストリームの開閉を含む走査時間は変更前の Wasm で470.767 ms、変更後で0.696 ms だった。変更後に Java 側で明示的に4 KiB ずつ一括読みした場合は0.236 ms だった。

x86-64 Linux、同じ開発版ランタイム、1 CPU 固定。予熱3回・計測15回の中央値を3組取り、その中央値を示す。全方式のハッシュが OpenJDK 25 と一致した。デバッグビルドではホストへの移行コストが大きいため、本番の高速化率には換算しない。

### 4. 大きな配列への転送は公開前と公開済みで分ける

[Store::transfer](../src/wasm/archive_runtime/resources/transfer.rs) は4 MiB を超える通常の本文を対象に、最大256 KiB の作業領域を再利用する。無圧縮の部分は原本を参照する。全ブロックの展開結果を同時に保持せず、既存の展開キャッシュにも追加しない。

- **新規配列を返す `ResourceBytes`** は要求範囲を検査し、[未公開の Java 配列](../src/runtime_cli/archive/filesystem/zip_file.rs)に1ブロックずつ検証して書く。破損時に配列は返さず、ストリームの位置も進めない。配列確保に失敗した場合も本文の破損を先に報告する従来の順序を保つ。
- **既存配列を受け取る `ResourceCopy`** は宛先と本文の全範囲を検証した後、不変の圧縮データを同じ作業領域に再展開して書き込む。追加の展開コストと引き換えに、後続ブロックの破損による部分更新を防ぐ。
- 4 MiB 以下の要求と、仮想クラスの生成など再実行時に失敗し得る処理を含む範囲には従来の `Store::parts` を使う。

**ブロック単位の転送を導入した時点の測定。** 後述する一括初期化の導入前に、32 MiB の本文を異なる128ブロックに分けた同一 Wasm を、変更前後の開発版 CLI で実行した。`readAllBytes()` で新規配列を取得する場合と、あらかじめ4 KiB ごとに書き込んだ配列に `readNBytes` で転送する場合を比較した。

| 宛先 | 変更前の最大 RSS (KiB) | 変更後の最大 RSS (KiB) | 変更前の時間 (秒) | 変更後の時間 (秒) |
| --- | ---: | ---: | ---: | ---: |
| 新規配列 | 164,868 | 134,868 | 7.27 | 7.69 |
| 既存配列 | 164,644 | 134,588 | 0.33 | 0.33 |

Linux で1 CPU に固定し、毎回別プロセスを起動した。実行順を交互に入れ替え、初回を除く5回の中央値を示す。時間は CLI の起動と CRC32 の計算を含む。最大 RSS はいずれも約29 MiB 減った。新規配列で観測した時間差の原因を調べるため、次に配列の初期化と圧縮設定を個別に比較した。全出力は OpenJDK 25 と一致した。

#### 新規バイト配列の一括初期化

複数ブロックを返す `ResourceBytes` は書き込み先の Java 配列をゼロで初期化する。従来の [Wasmtime の ArrayRef::new](../third_party/wasmtime/src/runtime/gc/enabled/arrayref.rs) は同じ初期値でも、全要素を順に型検査し、さらに各要素を書き込んでいた。32 MiB ではそれぞれ33,554,432回になる。この処理は分割転送の導入前から共通していたため、上の0.42秒の差だけから圧縮や分割の負荷を推定することはできない。

同梱する Wasmtime で、要素型が `i8`、初期値が `i32` の場合に、初期値の下位8ビットを `fill` で一括設定するようにした。配列全体と同じ長さのホスト側バッファは確保しない。GC 後の確保再試行、要素型・長さの検査、参照配列への書き込み、転送時の破損検査は維持する。既存の Wasm にもランタイムの更新だけで適用できる。

上記と同じ32 MiB の本文を HC 9 で格納した。今回の比較では両方の CLI でブロック単位の転送を有効にし、[同一の Wasm](../tests/fixtures/ResourceTransferProbe.java) を実行した。

| 開発版ランタイム | `readAllBytes()` | CLI 全体 | 最大 RSS |
| --- | ---: | ---: | ---: |
| 要素ごとに初期化 | 7,400.2 ms | 7,591.8 ms | 133,088 KiB |
| 一括初期化 | 129.3 ms | 316.6 ms | 133,620 KiB |

Linux で1 CPU に固定し、毎回新しいプロセスで実行した。変更前後の順序を交互に入れ替え、予熱1回と計測5回の中央値を示す。`readAllBytes()` の計測区間にはストリームの取得と Java 側の CRC32 計算を含めない。最大 RSS の差は532 KiB だった。型検査や個別の書き込みの負荷が大きい開発版での結果であり、リリースビルドでの短縮率は未測定。

#### 本文の圧縮設定の比較

LZ4 HC 9 を維持する。Bootstrap 5.3.9 と Font Awesome 4.7.0 の WebJars から JavaScript、CSS、ソースマップなどのテキストを連結・反復し、先頭32 MiB を使った。Wasm の本文128ブロックだけを liblz4 1.10.0 で再圧縮した。全方式で復元内容と OpenJDK 25 の出力を照合した。

| 格納方法 | 本文の格納量 (B) | 展開のみ (ms) | `readAllBytes()` (ms) | 最大 RSS (KiB) |
| --- | ---: | ---: | ---: | ---: |
| LZ4 HC 9 | 7,512,094 | 6.02 | 132.5 | 151,448 |
| LZ4 HC 3 | 8,021,418 | 6.44 | 148.0 | 152,848 |
| LZ4 Fast（加速係数1） | 10,787,410 | 7.08 | 139.3 | 157,960 |
| 無圧縮 | 33,554,432 | 展開不要 | 129.1 | 202,260 |

展開のみの列は、256 KiB の作業領域を再利用して `LZ4_decompress_safe` を128回呼ぶ試験の中央値（予熱3回、計測21回）。同じ条件で確保済みの32 MiB をゼロで埋める操作は1.28 ms、256 KiB ごとに全量をコピーする操作は2.15 ms だった。これらの単体測定には Wasmtime の配列確保や CRC32 の検査は含まない。

右2列は一括初期化後の開発版 CLI を方式ごとに別プロセスで実行した中央値（予熱1回、計測9回）。いずれも Linux で1 CPU に固定した。無圧縮での読み出し時間の差は小さく、本文の格納量は HC 9 の約4.5倍になった。この入力では圧縮レベルを下げる利点を確認できなかった。

**検証方法**

- [新規配列の計測](../tests/measure-resource-transfer.sh)は Linux で `bash tests/measure-resource-transfer.sh` を実行する。引数に旧 CLI のパスを指定すれば同じ Wasm で比較できる。毎回、長さ・CRC32・終端の戻り値を OpenJDK と照合する。
- `cargo test --offline --bin javawc-cli -- guest_byte_array_fill_preserves_packed_values_across_gc` で空配列、初期値の下位8ビット、変更可能・変更不可の配列、型不一致、GC 後の内容を確認する。
- `bash tests/compare-packed-resources.sh 8 11 17 21 25` で元の JAR を移動し、[単発・連続・一括読みの混在、独自実装、明示的なバッファリング](../tests/fixtures/PackedResourceProbe.java)を OpenJDK と比較する。11 以降では [5 MiB を超える配列への転送](../tests/fixtures/LargeResourceProbe.java)も比較する。
- `cargo test --offline --lib -- archive_runtime::resources::` で未参照表、複数ブロックの差分復元、不正な行数、圧縮しても縮まない場合の選択、破損ブロックの直前で止まる読み出し、既存配列の書き込み前の検証を確認する。

### 標準パッケージの追加検証

<a id="scope-preferences"></a>

**✅ Preferences の階層操作・永続化・XML・独自ストアを比較済み**　Java 8・11・17・21・25 で[階層・型変換](../tests/compare-preferences-tree.sh)、[イベント](../tests/compare-preferences-events.sh)、[XML 入出力](../tests/compare-preferences-xml.sh)、[AbstractPreferences の派生クラス](../tests/compare-abstract-preferences.sh)を比較した。XML は固定の DTD をローカルで扱い、文書全体を検査してから変更を適用する。パーサーの詳細なエラーメッセージと位置情報には差がある。

[永続化の比較](../tests/compare-preferences-storage.sh)では Linux 版 OpenJDK と javawc が同じユーザー用・システム用ストアを交互に更新し、非 ASCII ノード名、削除、終了時の保存を 5 バージョンで確認した。保存先は [WASI マウント内](COMPATIBILITY.md#preferences)で解決する。保存先の指定も利用可能な既定のルートもない場合はメモリ内に保持する。明示的な保存先にアクセスできない場合は `flush()` が `BackingStoreException` を投げ、保留中の変更を維持する。Linux では各ノードの書き込みと削除をルートのロックで保護し、Java 25 の試験で別プロセスとの競合も確認した。明示的な `flush()`、`sync()` と CLI の正常終了でも保存する。

**✅ 変更通知を非同期化**　最初のリスナー登録で配送用のデーモンスレッドを起動する。ノード変更と値の変更は共通のキューで順序を保ち、配送時点のリスナーに通知する。[イベントの比較](../tests/fixtures/PreferencesEventsProbe.java)では、呼び出し元と異なる同じデーモンスレッドが両方のイベントを処理し、コールバック中の書き込みで再帰呼び出しが起きないことを 5 バージョンで確認した。Java 25 でリスナーを使わず `put`、`sync`、`get` を呼ぶアプリの Wasm は 157,522 バイトから 155,373 バイトになった。拡張したイベント試験の Wasm は 406,153 バイト。

**✅ 定期同期**　マウントされた保存先を使う場合、Rust ランタイムがユーザー用とシステム用の両方を既定で 30 秒ごとに同期する。`java.util.prefs.syncInterval` は秒単位で最小値は 1。外部で変更されたノードの内容は次の参照時に Wasm のキャッシュに反映し、同期後のローカル変更を優先する。Java 8・11・17・21・25 で、API を呼ばない間の保存と外部更新の反映を確認した。ユーザールートの `put`・`sync`・`get` を使う小規模な Java 25 アプリで、保存済みの明示同期版は 155,373 バイト、定期同期版は 155,475 バイトだった。

<a id="scope-spi"></a>

**✅ java.text.spi の探索順序と提供ロケールを比較済み**　[ファクトリーの比較](../tests/compare-text-spi-selection.sh)で OpenJDK 21・25 の `SPI,CLDR`、`CLDR,SPI`、未指定、`SPI` を照合した。[ランタイムの候補探索](../src/runtime_cli/archive/locale/text_spi.rs)は要求ロケールから親へ順に候補を作り、候補ごとに設定順で提供元を選ぶ。CLDR に完全一致すれば、SPI に親ロケールがあってもそちらへ移らない。CLDR が提供しない BreakIterator と Collator は別に扱う。[Wasm 側の呼び出し](../src/wasm/bytecode/text/spi.rs)は親で選択したプロバイダーにも要求されたロケールを渡す。対応するサービス宣言のないアーカイブと Java 8 向けではアプリのプロバイダー探索を生成しない。

`Locale` と書式・記号・境界・照合の6クラスの `getAvailableLocales()` はアプリの提供分を重複なく結合する。比較では全件を言語・文字体系・地域・変種・拡張の有無で整列した。OpenJDK 21 で CLDR と SPI を指定したとき、組み込み分は `Locale` が1,063件、日付・数値の書式と記号が1,069件、境界と照合が166件。OpenJDK 25 ではそれぞれ1,158件、1,158件、166件。Java 8・11・17 向けは4設定で Wasm を実行し、8のアプリ側プロバイダー除外と11・17の親ロケールへの切り替えを確認した。今回の追加ケースで参照 JVM と直接比較したのは21・25。

**✅ java.text.spi の 6 プロバイダーを比較済み** Java 8・11・17・21・25 で[アプリ側の実装](../tests/compare-text-spi.sh)からの呼び出しと `ServiceLoader` による探索、`LocaleServiceProvider.isSupportedLocale` が要求側と提供側の両方から拡張を取り除く処理を確認した。Java 17・21・25 ではコンパクト数値書式の既定例外も照合した。

**✅ 暗号ファクトリーの仮想呼び出しを比較済み** Java 8・11・17・21・25 の[ファクトリー単独の比較](../tests/compare-crypto-factory-dispatch.sh)で、`AlgorithmParameters.getInstance` と `SecureRandom.getInstance` で生成したインスタンスが仮想呼び出しの対象になることを確認した。

**✅ 数値ファクトリーと独自鍵の仮想呼び出しを比較済み** Java 8・11・17・21・25 の[数値ファクトリー比較](../tests/compare-number-factory-dispatch.sh)で、コンストラクターの呼び出しがない JAR でも `BigInteger.valueOf(long)` と `BigDecimal.valueOf(double)` の戻り値を仮想呼び出しの対象に含めた。[鍵インターフェイス比較](../tests/compare-crypto-interfaces.sh)では独自の DH・PBE 鍵と反射用の定数、Java 25 の `AsymmetricKey` によるパラメーター取得も確認した。

<a id="scope-keys"></a>

**✅ DH 鍵生成と SunJCE の SecretKeyFactory を Java 8・11・17・21・25 で比較済み**　[鍵ファクトリーの比較](../tests/compare-crypto-key-factory.sh)では既定値と 512～8192 ビットの 9 種の DH 群、明示した `DHParameterSpec`、指定した `SecureRandom` の再試行、公開値と秘密値の関係、鍵仕様からの再構築、PKCS #8 と X.509 の復元後の指数長を検証した。

`SecretKeyFactory` は Java 25 の SunJCE にある 30 方式（DES・DESede、PBE 21 方式、PBKDF2 7 方式）を実装した。DES の弱鍵判定とパリティ補正、PBE のパスワードの符号化、PBKDF2 の導出値、別名と OID、独自の `PBEKey` からの変換、配列の防御的コピーを比較した。検証した JDK では SHA-512/224・256 を使う 6 方式は 21・25 で利用でき、PBE の非 ASCII パスワードは 25 で受理される。

## 57. 全 API 実装後にホスト関数を依存関係ごとにサブグループ化する

**未着手・最終工程**　対象となる全 API の実装が完了してから着手する。実装済みの共通ランタイム初期化の分離を維持し、`javawc-cli native` が生成する実行ファイルから、使用中のグループ内に残る未使用処理を除去する。あわせて Rust ソース構成としても肥大化したモジュールのサブモジュール化を実施する。

- `link_base()`、`link_system()`、各サービスのホスト関数を、共有する処理や状態への依存関係に基づいてサブグループに分ける。
- ホスト関数のサブグループ分割とあわせて、Rust としてのサブモジュール化（機能・依存境界ごとのファイル分割、および [link.rs](../src/wasm/bytecode/link.rs) などの大規模ファイルのサブモジュール分割・定型クラス定義の整理）を実施する。
- Wasm の import を起点に、間接依存を含めて必要なサブグループと初期化処理をビルド時に決定する。
- [単体実行の検証](../tests/check-native.sh)で Hello World、標準入力、リフレクション、Servlet WAR の動作を確認し、同じ AOT コードとビルド設定で分割前後の実行ファイルサイズを比較する。
