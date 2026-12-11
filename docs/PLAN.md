# javawc のアーカイブコンパイラと標準ランタイムの計画

**✅ 完了** は、実装と動作確認を終えた項目の目印とする。

## 現行方針

javawc のコンパイラは JAR・WAR 内のクラスファイルを入力とする。旧ソースコンパイラで得た実験結果は設計資料として残している。以下のソースコンパイルやソース版の実装への記述は、その時点での試作を指す。

アプリケーションの入力はビルド済みの JAR または WAR とする。既存の Java ビルドで生成される `.class`、リソース、マニフェスト、Web 配備情報を読み込み、アーカイブ一式を一つの WasmGC 最適化単位として扱う。Spring Boot の実行可能 JAR では `BOOT-INF/classes`、`BOOT-INF/lib`、起動クラスを認識する。実行可能 WAR では `WEB-INF/lib-provided` を含む組み込み起動と、外部コンテナに配備する場合の依存関係を区別する。入れ子の JAR は起点と検索順を保持し、クラスとリソースの検索に使う。リリース依存のクラスとリソースは、各 JAR のマニフェストに従って選ぶ。[Spring Boot のアーカイブ仕様](https://docs.spring.io/spring-boot/specification/executable-jar/nested-jars.html) · [JAR ファイル仕様](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html)

通常 JAR の起動では、マニフェストの `Class-Path` にあるローカルアーカイブを再帰的にたどる。末尾にスラッシュが付いたローカルディレクトリの通常ファイルも、同じ検索順でクラスとリソースに加える。ディレクトリ走査では内部のシンボリックリンクをスキップする。依存 JAR のマニフェストを後続の項目より先に調べ、重複と循環を除きながら検索順を保つ。依存 JAR でもマルチリリースの対象を選ぶ。[マニフェストの依存解決](../src/java/binary_archive/class_path.rs) · [JAR の比較](../tests/fixtures/ManifestClassPathProbe.java) · [ディレクトリの比較](../tests/fixtures/ManifestDirectoryClassPathProbe.java)

Java 25 を基準とし、Java 8・11・17・21 も対象にする。クラスファイルのバージョン、定数プール、属性、スタックマップ、例外テーブルを読み、検証済みの JVM 命令を WasmGC に下げる。クラスの同一性には定義ローダーを含め、委譲、リンク時エラー、初期化の順序、`invokedynamic`、反射によるアクセスを保つ。ライブラリをまたぐインライン化や到達不能コードの除去は、その前提が実行時にも成立する箇所に適用する。Spring のプロキシなど実行時に生成・取得されるクラスにも、検証と実行を行う汎用経路を用意する。JVM 互換モードはクラスファイルの型名を保持する。Servlet の `javax.servlet` 移行は配備時の設定として扱う。[JVMS §4 クラスファイル形式](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html) · [JVMS §5 ロード・リンク・初期化](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html)

標準 SDK の全実装はランタイムが提供する設計とする。標準ライブラリはヘッドレス OpenJDK を互換性の基準とし、公開 API のクラス名、メソッド記述子、Java から観測できる動作をリリースごとに揃える。数値・文字列・コレクションなどの処理は Rust で実装し、アプリと同じ Wasm 側に組み込める処理はそこで実行する。ファイル、ネットワーク、WASI HTTP 0.2、Servlet コンテナなどの外部機能は、Wasmtime を組み込んだ Rust ランタイムから提供する。JNI ライブラリのバイナリ互換性は、ホストの OS・CPU と JNI 呼び出し境界を含めて個別に検証する。検証には OpenJDK との差分テストと、同じ JAR・WAR を Wasmtime 上で動かす試験を用いる。[JNI 仕様](https://docs.oracle.com/en/java/javase/25/docs/specs/jni/)

`java.se` が集約する標準モジュール全体を互換性の対象とする。`java.desktop` の動作はヘッドレス OpenJDK と比較する。標準 API の `javax.xml` などはパッケージ名を保持する。DOM の解析には fastxml を用い、Jakarta Servlet と Jakarta JSON Processing は組み込み API とする。JSON Processing の構文解析・出力には sonic-rs を用い、移行設定が有効なときは `javax.servlet` と `javax.json` のクラスファイル参照を対応する Jakarta API に解決する。[Java SE のモジュール構成](https://docs.oracle.com/en/java/javase/25/docs/api/java.se/module-summary.html)

JAXP の DOM は fastxml のイベントから可変ツリーを構築する。`newDocument()`、ノードの作成・移動・置換・削除、文書フラグメント、名前空間付きの検索を扱う。既存の `NodeList` と `NamedNodeMap` はツリーの変更に追随し、同じノードの Java オブジェクトを再利用する。`Attr` は所有要素と編集可能なテキスト子ノードを持ち、明示的に登録した ID 属性は `getElementById()` で検索できる。文字データのオフセットは UTF-16 コード単位とし、`splitText()` と `normalize()` を扱う。`cloneNode()` と `importNode()` は浅いコピーでも要素の属性とその値を複製する。`adoptNode()` は既存の参照と一覧の関連を保ったまま、対応するノードとその子孫・属性の所有文書を変更する。DTD・スキーマによる属性の既定値と型、DOM ユーザーデータのコールバック、JAXP の残りのファクトリと設定は実装途上。[DOM ランタイム](../src/runtime_cli/archive/structured/dom.rs) · [DOM Level 3 Core](https://www.w3.org/TR/DOM-Level-3-Core/core.html)

JAXP の SAX は Java の `Reader` または `InputStream` を順次読み、fastxml のイベントから `SAXParser` と `XMLReader` のハンドラーを呼び出す。名前空間のスコープと属性の検索を扱い、Java の読み取り例外とハンドラーの例外を呼び出し元に伝える。XML の構文エラーは `fatalError` に通知する。バイト入力は `InputSource` の文字コード指定を優先し、指定がなければ UTF-8・UTF-16 の目印と ASCII 互換の XML 宣言から判定する。宣言が読み取り境界をまたぐ場合も対応し、未対応の文字コード名は `UnsupportedEncodingException` として返す。`LexicalHandler` をプロパティで登録すると、文書全体のコメントと空のセクションを含む CDATA の開始・終了を通知する。UTF-32・EBCDIC の自動判定、DTD とエンティティの通知、外部エンティティ、その他の機能とプロパティの設定、StAX は実装途上。[SAX ランタイム](../src/runtime_cli/archive/structured/sax.rs) · [ストリーミングの比較](../tests/fixtures/SaxStreamingProbe.java) · [字句イベントの比較](../tests/fixtures/SaxLexicalProbe.java)

JAXP の SAX ファクトリとリーダーは `namespaces`、`namespace-prefixes`、`xmlns-uris` の参照と設定を提供する。リーダー側の変更は以降のコールバックに反映し、`SAXParser.reset()` は生成時の設定とハンドラーの初期状態を復元する。入力の名前空間の整形式性は、どちらの名前空間モードでも fastxml が検査する。[SAX の名前空間設定](../src/wasm/bytecode/documents/sax/features.rs) · [OpenJDK 比較用フィクスチャ](../tests/fixtures/SaxFeaturesProbe.java)

StAX の `XMLStreamReader` は、Java の `Reader`・`InputStream` から fastxml のイベントを取得する。現在のイベント、名前空間のスコープ、属性、文書宣言、UTF-16 単位の部分テキストを参照できる。要素と属性の `QName` はカーソルとは独立した値で、`NamespaceContext` は現在のスコープを参照する。`Location` は取得時の行・列、明示されたシステム ID、文字入力の UTF-16 オフセットを保持し、構文解析例外にも使う。`nextTag()`、`getElementText()`、テキストの結合を扱う。カーソルごとのワーカースレッドは次の要求まで待機し、Java の読み取りは Wasm ストアを所有する側で呼び出す。`close()` はワーカーを解放し、入力の管理は呼び出し側に残す。バイトオフセット、相対システム ID の解決、DTD・エンティティイベント、残りのファクトリ設定、`XMLEventReader` と書き込み API は実装途上。[StAX ランタイム](../src/runtime_cli/archive/structured/stax.rs) · [名前と位置の比較](../tests/fixtures/StaxMetadataProbe.java)

JAXP の恒等変換は `DOMSource` とストリーム付きの `StreamSource` を受け付ける。`DOMResult` には新規文書を返すか、指定先の既存ツリーへ複製したノードを挿入する。`StreamResult` は `OutputStream` または `Writer` に出力する。XML の名前空間、コメント、処理命令、CDATA を保ち、文字エンコーディングや XML 宣言の出力設定を扱う。署名済み DOM をこの経路で出力し、OpenJDK と javawc の間で相互検証する。XSLT、出力設定の一括操作、システム ID のみを指定する入出力は実装途上。[JAXP 変換ランタイム](../src/runtime_cli/archive/structured/dom/transform.rs) · [Java TransformerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/TransformerFactory.html)

`javax.crypto`、`javax.net.ssl`、`java.xml.crypto` の暗号処理は Rust ランタイムから `openssl` クレートを通じてプラットフォームの OpenSSL を使う。JAR 経路で `MessageDigest` と HMAC の状態を OpenSSL に保持し、バイト配列の範囲や NIO バッファーから順次読み込めるようにした。[OpenSSL ランタイム](../src/runtime_cli/archive/crypto.rs) · [Java XML 暗号 API](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/module-summary.html)

`XMLSignatureFactory` は fastxml ベースの DOM に XML 署名を追加し、既存の署名を検証する。埋め込み署名の変換、同一文書内の参照、包括的・排他的正規化を扱い、参照のダイジェストと署名値は OpenSSL で処理する。`KeyInfo` は RSA・EC・DSA の公開鍵のほか、`X509Data` の証明書チェーン、CRL、サブジェクト名、SKI、発行者名とシリアル番号を元の順序で読み書きする。検証鍵は Java が渡した鍵または `KeySelector` で選ぶ。外部 URI、`KeyInfo` の拡張要素、追加の変換は実装途上。[DOM 署名ランタイム](../src/runtime_cli/archive/structured/dom/signature.rs) · [XML Signature Syntax and Processing](https://www.w3.org/TR/xmldsig-core/)

証明書のシリアル番号は OpenSSL BIGNUM に保持し、Java 側に `BigInteger` として渡す。`BigInteger` は文字列・符号付きバイト列との変換、整数演算、剰余演算、ビット演算、整数平方根を扱う。`X500Principal` は文字列の識別名と DER を読み込み、CRL は DER と PEM から読み込み、発行者と失効の有無を照会できる。[BigInteger ランタイム](../src/runtime_cli/archive/big_integer.rs) · [CRL ランタイム](../src/runtime_cli/archive/crypto/trust.rs)

`Cipher` は OpenSSL EVP で AES の ECB・CBC・CTR・CFB・CFB8・OFB・GCM を処理する。ECB と CBC は PKCS#5 パディングに対応する。バイト配列と NIO バッファーを使った分割処理、IV と GCM パラメーターの指定、秘密鍵のラップとアンラップを扱う。`AlgorithmParameters` で AES と GCM のパラメーターを ASN.1 DER に変換し、読み直したパラメーターを `Cipher.init` に渡せる。GCM の復号はタグの検証に成功してから出力を書き込み、同じインスタンスでの暗号化用の鍵と IV の再利用を拒否する。その他の暗号方式と JCE のプロバイダー API は実装途上。[Cipher ランタイム](../src/runtime_cli/archive/crypto/cipher.rs) · [Java Cipher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/crypto/Cipher.html)

`Signature` は OpenSSL で RSA PKCS#1、RSA-PSS、ECDSA、DSA、Ed25519、Ed448 の署名と検証を行う。鍵ペアを生成し、PKCS#8 の秘密鍵、X.509 形式の公開鍵、X.509 証明書から得た公開鍵を扱う。RSA-PSS はハッシュ、MGF1 のハッシュ、ソルト長を設定できる。ECDSA と DSA は P1363 の固定幅表現を扱う。鍵生成と署名の乱数は OpenSSL から取得する。[署名ランタイム](../src/runtime_cli/archive/crypto/signature.rs) · [Java Signature](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/Signature.html)

`SSLContext` はプラットフォームの信頼ストアを読み込み、TLS 1.2 と 1.3 のクライアント・サーバー用 `SSLEngine` を作成する。NIO バッファーを通じてハンドシェイク、TLS レコードの暗号化と復号、終了通知を処理する。名前の照合は `SSLParameters` の `HTTPS` 設定で有効にする。暗号スイートと ALPN の設定を OpenSSL に渡し、ネゴシエーション結果を Java から参照できる。[TLS レコードの実装](../src/runtime_cli/archive/crypto/engine.rs) · [Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html)

`SSLEngine`、`SSLSocket`、`HttpClient` の `SSLSession` から、接続で交換した証明書チェーンと主体名を取得できる。チェーンは末端証明書を先頭にし、配列を呼び出しごとに作る。相手の証明書がなければ `SSLPeerUnverifiedException` を返し、自分の証明書を送っていなければ `null` を返す。`X509Certificate` の主体・発行者は、DER と RFC 2253・RFC 1779・正準形式で参照できる。[証明書チェーンの取得](../src/runtime_cli/tls/session.rs) · [Java SSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSession.html)

`SSLSessionContext` は各 `SSLContext` のクライアント・サーバー別にセッションを管理する。Java から ID、作成時刻、最終利用時刻、検索、列挙、容量、期限を扱える。OpenSSL は同じネイティブコンテキストと互換性のある設定で TLS 1.2・1.3 を再開し、最終利用時刻を更新する。サーバーは TLS 1.2 のセッション ID と TLS 1.3 のステートフルなチケットを使う。無効化、期限切れ、容量超過でキャッシュから外れたセッションは再開されず、確立済みの接続は通信を続けられる。[セッション管理](../src/runtime_cli/tls/session.rs) · [TLS の再開](../src/runtime_cli/tls/resumption.rs) · [Java SSLSessionContext](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionContext.html)

`SSLSession` は `putValue`・`getValue`・`getValueNames`・`removeValue` で Java オブジェクトを保持する。キャッシュからの取得や TLS 再開後のセッションで値を共有する。値の追加・置換・削除は `SSLSessionBindingListener` に通知する。HTTPS 応答からも同じ値を読み取れる。すでに取得したセッションは無効化後も値を保持する。[値の保持](../src/runtime_cli/archive/crypto/session/values.rs) · [Java SSLSessionBindingListener](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionBindingListener.html)

`ExtendedSSLSession` は OpenSSL のハンドシェイクで交換した署名方式、SNI のサーバー名、添付された OCSP 応答を公開する。クライアント証明書を要求しないサーバーは OpenSSL が求めた双方共通の署名方式をローカル側の候補として返す。HTTPS 応答も読み取り専用の拡張セッションを公開する。[TLS メタデータ](../src/runtime_cli/tls/metadata.rs) · [Java ExtendedSSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/ExtendedSSLSession.html)

Java 25 の `SSLEngine` と `SSLSocket` は TLS 1.2・1.3 の鍵素材をバイト配列または `SecretKey` として取得できる。導出に OpenSSL の HMAC と HKDF を使う。再開した接続は接続固有の鍵素材を保持し、同じセッション ID の検索結果は最新の接続を指す。HTTPS 応答経由のエクスポートは OpenJDK と同様に `UnsupportedOperationException` を返す。[TLS エクスポーター](../src/runtime_cli/tls/exporter.rs)

`SSLParameters.setServerNames` はリストをコピーする。クライアントのエンジンやソケットで `host_name` を明示したり、空リストで SNI を無効にしたりできる。`HttpClient` は URI の DNS 名を優先し、IP リテラルでは設定した名前を使う。セッション再開時は実際に送る名前も照合する。SNI の独自タイプの送信は実装途上。[OpenSSL の設定](../src/runtime_cli/tls.rs) · [Java SSLParameters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLParameters.html)

サーバー側の `SSLParameters.setSNIMatchers` は Java のマッチャーを保持する。OpenSSL は ClientHello の処理を中断し、`SSLEngine` の委譲タスクまたは `SSLSocket` の接続処理で判定を実行してから再開する。再開接続も判定する。正規表現によるマッチャーは Rust の regex を使う。Java の `Pattern` 構文全体への対応は実装途上。[SNI コールバック](../src/runtime_cli/tls/matcher.rs) · [Java SNIMatcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SNIMatcher.html)

サーバー側の `SSLEngine` と `SSLSocket` は `setHandshakeApplicationProtocolSelector` で Java の ALPN セレクターを登録できる。接続オブジェクトとクライアントの提示順を保った変更不可リストを渡す。提示された名前を返すと選択し、空文字列を返すと ALPN を省略する。`null` または未提示の名前を返すと `no_application_protocol` で接続を拒否する。エンジンでは委譲タスク、ソケットではハンドシェイクを開始した操作が呼び出す。選択結果はサーバー側のセッション再開条件に含める。[ALPN コールバック](../src/runtime_cli/tls/alpn.rs) · [Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html) · [Java SSLSocket](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSocket.html)

エンジンとソケットで `getHandshakeSession()` を実装した。OpenSSL の交渉が進むにつれてプロトコル、暗号スイート、SNI、署名方式、証明書チェーンを Java 側のセッションへ反映する。完了時には同じ Java オブジェクトを `getSession()` から返し、登録済みの値を引き継ぐ。TLS 1.2 の ALPN コールバックは OpenJDK より早い段階で動作する。この時点で複数の暗号スイートが候補にある場合、OpenSSL が選択するまで暗号スイートは未確定となる。[交渉中のセッション](../src/runtime_cli/tls/session.rs) · [OpenSSL の暗号スイート取得](https://docs.openssl.org/master/man3/SSL_get_current_cipher/)

`KeyStore` は PKCS#12 の信頼済み証明書を読み込む。`CertificateFactory` で単一の DER・PEM 証明書を読み込み、初期化したストアへ登録することもできる。`TrustManagerFactory` の `PKIX` と `SunX509` は初期化時点の証明書を保持する。`SSLContext.init()` にそのマネージャーを渡すと、`SSLEngine` と `HttpClient` が指定したアンカーで検証する。空の信頼ストアは接続相手を拒否する。[信頼ストアの実装](../src/runtime_cli/archive/crypto/trust.rs) · [Java TrustManagerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/TrustManagerFactory.html)

PKCS#12 の秘密鍵はエントリー単位で保持し、`KeyStore.getKey()` または `KeyManagerFactory.init()` でパスワードを検証して復号する。`SSLContext.init()` に組み込みの鍵マネージャーを渡すと、`SSLEngine` と `HttpClient` が相互 TLS に使える。OpenSSL は相手が要求した認証局と署名方式に合う証明書チェーンを選ぶ。サーバー側 `SSLEngine` はクライアント証明書を要求または必須にできる。[鍵ストアの実装](../src/runtime_cli/archive/crypto/trust/keys.rs) · [TLS 証明書の選択](../src/runtime_cli/tls/identity.rs)

`SSLContext.init()` で Java 定義の `X509ExtendedKeyManager` を登録し、`SSLEngine` と `SSLSocket` のサーバー認証やクライアント認証に使える。ソケットは `X509KeyManager` も受け付ける。OpenSSL の証明書選択を中断し、接続、鍵種別、認証局を Java に渡す。Java が選んだエイリアスの鍵と証明書チェーンを OpenSSL に設定して再開する。OpenSSL にある鍵を再利用し、他の Java プロバイダーからは DER の証明書と PKCS#8 の鍵を取得する。エクスポートできない鍵は実装途上。[Java 鍵選択の実装](../src/runtime_cli/tls/identity/selection.rs) · [Java X509ExtendedKeyManager](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/X509ExtendedKeyManager.html)

クライアント・サーバー双方の `SSLEngine` と `SSLSocket` は、Java 定義の `X509TrustManager` と `X509ExtendedTrustManager` で接続相手の証明書を検証できる。OpenSSL の検証を一時停止し、チェーンと認証方式を Java に渡す。拡張マネージャーには接続も渡すため、交渉中のセッションを参照できる。エンジンでは委譲タスク、ソケットではハンドシェイクを開始する操作で検証し、拒否時には元の Java 例外を原因として保持する。通常の信頼マネージャーには、JSSE がコールバック後に `SSLParameters` で指定された HTTPS の接続先照合を適用する。独自の拡張マネージャーは照合を担当し、接続を受け取る組み込みの検証メソッドにも委譲できる。サーバーはクライアント証明書を要求するとき、`getAcceptedIssuers()` が返した証明書のサブジェクトを認証局一覧として提示する。[Java 証明書検証の実装](../src/runtime_cli/tls/verification.rs) · [OpenSSL 3.0 の検証再試行](https://docs.openssl.org/3.0/man3/SSL_set_retry_verify/)

バイナリアーカイブで TCP の `Socket` と `ServerSocket` を開き、ストリームから読み書きできる。`SSLContext` のファクトリは `SSLSocket` と `SSLServerSocket` を作成し、鍵・信頼ストア、暗号スイート、ALPN、クライアント認証を TCP 上の TLS に反映する。接続、読み取り、受け付けにタイムアウトを適用する。接続済みの TCP ソケットにはクライアントとサーバーの両方で TLS を重ねられる。サーバーはファクトリ呼び出し時に先読み済みの有限ストリームを読み切って閉じ、TCP の続きと合わせて TLS に渡す。読み取りタイムアウトは元のソケットと共有し、`autoClose=false` で TLS が正常に終了すれば元の接続を平文で再利用できる。TLS の多重化と独自ソケットへの対応は実装途上。[ソケットの実装](../src/runtime_cli/archive/crypto/socket.rs)

`Socket` と `SSLSocket` は入出力を個別に終了し、その状態を取得できる。TCP と TLS 1.3 では送信終了後も応答を受信できる。TLS 1.2 は相手の `close_notify` に応答して自分の送信側を閉じる。`autoClose=false` の TLS では終了通知を TLS 層で処理し、元の TCP 接続を再利用できる。[Java Socket](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/net/Socket.html#shutdownOutput())

バイナリアーカイブの `HttpClient` は、構築時の既定 `SSLContext` またはビルダーで指定したインスタンスを使う。ビルダーから受け取る `SSLParameters` はコピーし、指定された TLS バージョンと暗号スイートで接続する。同期・非同期送信とも、独自の信頼マネージャーや拡張鍵マネージャーが必要なときは OpenSSL のハンドシェイクを中断し、Java オブジェクトを所有する Wasmtime ストアで呼び出す。拡張マネージャーは接続ごとに同じ `SSLEngine` から交渉中のセッションを参照できる。既定の信頼設定では HTTPS の接続先名を照合する。リダイレクト前の応答も含め、`HttpResponse.sslSession()` で交渉結果を取得できる。WASI HTTP ホストの HTTPS 接続と CONNECT トンネルも OpenSSL を使う。[HTTPS トランスポート](../src/runtime_cli/http_tls.rs) · [Java へのコールバック](../src/runtime_cli/archive/http/handshake.rs) · [Java HttpClient.Builder](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.Builder.html)

バイナリ経路の HTTPS は ALPN で HTTP/2 を優先し、必要に応じて HTTP/1.1 を選ぶ。平文 HTTP では、HTTP/2 を優先する場合に最初の要求で `h2c` を提示し、受理後のストリーム 1 で同じ要求の応答を受け取る。サーバーが HTTP/1.1 で応答した場合は、その応答を返す。クライアントとリクエストの両ビルダーから優先バージョンを設定でき、応答と `BodyHandler` の `ResponseInfo` は実際のバージョンを返す。HTTP/2 接続は同じクライアントと接続先の間で再利用し、本文のフロー制御とキャンセルをストリームごとに扱う。サーバープッシュと、外部 WASI コンポーネント経路からの HTTP/2 は実装途上。[平文 HTTP/2 の実装](../src/runtime_cli/archive/http/cleartext.rs) · [h2c アップグレード](https://www.rfc-editor.org/rfc/rfc7540.html#section-3.2) · [HTTP/2 over TLS](https://www.rfc-editor.org/rfc/rfc9113.html#section-3.2)


### 実装順

1. `javawc-cli inspect` とアーカイブ入力で JAR・WAR・Spring Boot の構成、クラスファイルのバージョン、依存関係の順序を確認する。ここまで実装済み。
2. クラスファイルのデコード・検証と、基本命令から WasmGC へのコンパイルを通す。現時点では `compile --entry` が `tableswitch` と `lookupswitch` を含む分岐の型をスタックマップで検証し、WAR や Spring Boot の依存 JAR も含めて到達可能な呼び出しをリンクする。一つのゲストスレッドで `ConstantValue`、スーパークラスと対象インターフェースの初期化順序、`<clinit>` の再入と失敗を扱う。WasmGC 上でコンストラクター、インスタンスフィールド、継承、クラスとインターフェースへのキャスト、仮想呼び出しを実行する。インターフェースの既定メソッド、`Interface.super`、静的・非公開メソッド、ジェネリクスのブリッジをリンクする。例外テーブルに従って例外オブジェクトを受け渡す。プリミティブ配列と参照配列の読み書き、多次元配列、配列の共変性、`clone`、`System.arraycopy` を実装した。アーカイブ内の依存先が欠落または変更された場合に、フィールドアクセス、メソッド呼び出し、クラスリテラルから捕捉可能なリンク例外を送出する。その他のシンボル解決箇所、ランタイム生成メッセージの残り、Rust ランタイム内のフレーム、クラス初期化を待つ複数スレッドの処理は実装途上。[バイトコードコンパイラ](../src/wasm/bytecode.rs)
3. Rust 標準ライブラリのブートストラップと動的なクラス定義・リンクを接続する。バイナリ経路に UTF-16 の `String` とその基本コンストラクター、引数配列、標準出力・標準エラー、`System.exit` を接続した。リンク済みの型に対してメソッド・コンストラクター・フィールドの検索と列挙を実装した。リフレクションは通常の呼び出しと同じ実装とフィールドを使い、アクセス制御、ボックス化、拡大変換を行う。互換性と性能の基準を個別に記録する。[バイナリ経路のリフレクション](../src/wasm/bytecode/reflection.rs)
4. 通常 WAR と Spring Boot の起動経路を接続し、Servlet、HTTP クライアント、クラスパスリソース、サービスプロバイダーの統合を確認する。通常 JAR の `Main-Class` と Spring Boot の `Start-Class` を起点にアプリをコンパイルし、`javawc-cli run` の埋め込み Wasmtime で起動できる。`ClassLoader` と `Class` のストリーム API は、入れ子のライブラリ、親ローダーの優先、マルチリリースを反映したリソースを Wasm から読み取る。`.class` は仮想クラスとして提供する。`ClassLoader.loadClass` が配備物を名前で検索し、直接呼び出しと `Method.invoke` は対応する Rust ランタイムまたは WasmGC の本体を実行する。Servlet コンテナ、Spring Boot フレームワークの起動、動的クラス定義は実装途上。

**✅ 完了** `ClassLoader.defineClass` で定義したクラスのフィールドの検索・列挙と基本的な読み書きを実装した。`Field` は定義ローダーを含めて宣言元と型を識別し、通常のバイトコードが使う WasmGC のインスタンスフィールドと静的フィールドにアクセスする。公開フィールドとアクセス制限を解除したフィールドについて、継承、プリミティブの拡大変換、参照型の検査、静的フィールドの初期化と失敗を Java 8・11・17・21・25 の OpenJDK と照合した。[コード生成](../src/wasm/bytecode/reflection/defined/fields.rs) · [比較用フィクスチャ](../tests/fixtures/DefinedFieldProbe.java)

**✅ 完了** 実行時に定義した record は `Class.isRecord()` が真になり、`setAccessible(true)` の後もコンポーネントの `final` フィールドへの書き込みに `IllegalAccessException` を返す。Java 17・21・25 で確認した。[record の比較用フィクスチャ](../tests/fixtures/DefinedRecordFieldProbe.java)

**✅ 完了** `Lookup.defineClass` で名前付きモジュールに追加したクラスのフィールドに、コンパイル時に解決した公開・開放規則を適用する。Wasm に格納した設定をランタイムが読み取り、`Field.canAccess` とアクセス検査、`trySetAccessible`／`setAccessible` の可否を判定する。閉じたパッケージ、開放されたパッケージ、同一モジュール内からのアクセスを、Java 25 の OpenJDK と生成 Wasm の単独実行で照合した。[比較用フィクスチャ](../tests/fixtures/dynamic-field-module/DefinedFieldModuleAccessProbe.java)

**✅ 完了** 動的フィールドの `canAccess` と読み書きは、パッケージ名と定義ローダーで実行時パッケージを比較する。別パッケージのサブクラスから `protected` のインスタンスフィールドへアクセスするときは、レシーバーの型も確認する。Wasm イメージ間で `Field` とプリミティブ型の `Class` を共有する。Java 11・17・21・25 で、別ローダー、親子間の `Field` の受け渡し、`int.class` の参照同一性とアクセス検査を OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/DefinedFieldAccessProbe.java)

**✅ 完了** `Class.getNestHost`、`getNestMembers`、`isNestmateOf` は、アーカイブ内と実行時定義のクラスのネスト属性を定義ローダーに従って解決する。ホストとメンバーの両方の宣言を照合し、ネスト照会はクラスを初期化しない。非公開フィールドのリフレクションと VarHandle のアクセス判定で同じ解決結果を使う。メンバーが欠けたときの Java 11 と Java 17 以降の違いを含め、Java 11・17・21・25 の OpenJDK と照合した。[比較用フィクスチャ](../tests/fixtures/DynamicNestProbe.java) · [Java 11 の Class](https://docs.oracle.com/en/java/javase/11/docs/api/java.base/java/lang/Class.html#getNestMembers()) · [Java 25 の Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getNestMembers())

比較用 JAR では `DefinedFieldParent.class` と `DefinedFieldModule.class` を同名の `.bin` に、`DefinedFieldRecord.class` を `record.bin` に改名し、JAR のルートへ格納する。各フィクスチャの `Probe` クラスとその内部クラスは通常どおり格納する。

アクセス判定の比較用 JAR では `DynamicFieldAccessTarget.class`、`DynamicFieldAccessPeer.class`、`DynamicFieldAccessChild.class` を同名の `.bin` に改名し、JAR のルートへ格納する。

名前付きモジュールの比較では `dynamic-field-module` の `module-info.java` とパッケージ内の型を別の JAR にまとめる。`ClosedMember.class` と `OpenMember.class` は `closed-member.bin` と `open-member.bin` としてその JAR のルートへ格納する。`Probe` の JAR を起動するときは、名前付きモジュールの JAR を `--module-path` に渡し、`--add-modules fieldaccess.fixture` を指定する。

ネストの比較用 JAR では `DynamicNestFixture` とその内部クラスの `.class` を同名の `.bin` に改名し、JAR のルートへ格納する。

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

**✅ 完了** 同一の Wasmtime ストアにリンクした Wasm インスタンス間で、`System.in`・`System.out`・`System.err`、`Locale` の既定値とカテゴリ別既定値、`Charset.defaultCharset()` を共有する。標準入出力はそれぞれ初期化済みかを保持し、`null` への差し替えも共有する。差し替えたストリームと標準フィルターの接続先には、作成元の Java クラスを保持する。`Locale` と `StandardCharsets` の定数も共有する。Java 8・11・17・21・25 の OpenJDK と双方向の差し替え、読み書き、定数の参照同一性を照合し、共有状態を使う Servlet コンポーネントも HTTP で確認した。比較用 JAR では `SharedBuiltinStateProbe$Body.class` をルートの `state-body.bin` にも格納する。Java 8・11 の比較では `ClassLoader.defineClass` で準備する。[比較用フィクスチャ](../tests/fixtures/SharedBuiltinStateProbe.java) · [Java の System](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html)

**✅ 完了** 同一の Wasmtime ストア内で、配備物と実行時定義クラスがラムダを双方向に受け渡し、標準およびアプリ定義の関数型インターフェースから呼び出せる。レシーバーの Java の型を確認して作成元の Wasm 関数を呼び、捕捉した値、作成元クラスの静的状態、戻り値、Java 例外を保持する。Java 25 では隠しクラスと戻り値型が異なるブリッジを照合した。Java 8・11・17・21 では `ClassLoader.defineClass` で定義したクラスとの双方向の呼び出しを OpenJDK と照合した。比較用 JAR には `CrossImageLambdaProbe$Body.class` をルートの `lambda-body.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageLambdaProbe.java) · [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

**✅ 完了** Wasm インスタンス間で受け渡したラムダが継承する既定メソッドを、実クラスのインターフェース階層から選び、作成元で実行する。サブインターフェースのオーバーライド、`Interface.super`、交差型に含まれる追加インターフェース、標準の `Function.andThen` を Java 8・11・17・21・25 の OpenJDK と照合した。Java 25 では隠しクラスとの受け渡し、インターフェースを更新した場合の `AbstractMethodError` と `IncompatibleClassChangeError`、未呼び出しの既定メソッドだけが使う依存クラスの欠落も照合した。比較用 JAR では `CrossImageLambdaDefaultProbe$Body.class` をルートの `lambda-default.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageLambdaDefaultProbe.java) · [JVM のメソッド選択](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.6)

**✅ 完了** 同一の Wasmtime ストアで、単一または空のインターフェース列から生成した動的プロキシを Wasm インスタンス間で受け渡せる。インターフェースのメソッドと `equals`・`hashCode`・`toString` を作成元の `InvocationHandler` に転送する。ハンドラーを取得して直接呼び出すときも作成元で実行する。ハンドラーに渡す `Method` は宣言元とシグネチャを保持し、プロキシの `Class` から直接実装するインターフェースを取得できる。システムとプラットフォームのクラスローダーはストア内で共有する。Java 8・11・17・21・25 の OpenJDK と双方向の転送、ハンドラーの参照同一性、検査例外のラップを照合した。Java 25 では隠しクラスも使った。比較用 JAR では `CrossImageProxyProbe$Body.class` をルートの `proxy-body.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyProbe.java) · [Java Proxy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html)

**✅ 完了** コンパイル時に判明した順序付きのインターフェース列から複数インターフェースのプロキシを生成する。同じ Wasm インスタンスと定義ローダーでは同じ列の `Class` を再利用し、逆順の列には別のクラスを使う。重複するメソッドは先に指定されたインターフェースから `Method` を選ぶ。共変の戻り値ごとに呼び出し口を生成し、同じ呼び出し口の検査例外は各宣言が許可する型に絞る。Java 8・11・17・21・25 の OpenJDK と、宣言元、検査例外、クラスの同一性、非公開インターフェースのパッケージ、および無効な列の扱いを照合した。Java 25 ではブートストラップ・プラットフォーム・システムローダーの区別と、別の Wasm インスタンスに渡したプロキシでインターフェースの順序とハンドラーが保持されることも確認した。[比較用フィクスチャ](../tests/fixtures/MultiProxyProbe.java) · [Java Proxy の重複メソッド](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html#methods-duplicated-in-multiple-proxy-interfaces)

**✅ 完了** 同一の Wasmtime ストアで、同じ定義ローダーと同じ順序のインターフェース列から別々の Wasm インスタンスが生成したプロキシの `Class` を共有する。プロキシの呼び出しは作成元のハンドラーに届き、リフレクションで各インスタンスにリンクされたプロキシのメソッドを検索できる。Java 8・11・17・21・25 の OpenJDK と、`Class` の参照同一性、メソッド検索、インスタンス間の受け渡し、順序や定義ローダーが異なる場合を照合した。Java 25 では生成順を入れ替えた場合と隠しクラスも確認した。比較用 JAR では `CrossImageProxyClassProbe$Body.class` をルートの `proxy-class.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyClassProbe.java) · [Java Proxy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Proxy.html)

**✅ 完了** プロキシが `InvocationHandler` に渡す `Method` は、同一の Wasmtime ストアにある別の Wasm インスタンスでも `invoke` できる。呼び出し元のクラスでアクセス権を判定し、実際のレシーバー型から呼び先を選ぶ。実行時にリンクしたコードが JAR 側のクラスを呼ぶ場合は、そのクラスとインターフェースを遅延リンクする。Java 8・11・17・21・25 の OpenJDK と、双方向の呼び出し、オーバーロード、引数の拡大変換、例外のラップ、アクセス制御を照合した。Java 25 では隠しクラスでも確認した。比較用 JAR では `CrossImageProxyMethodProbe$Body.class` をルートの `proxy-method.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageProxyMethodProbe.java) · [Java Method.invoke](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))

**✅ 完了** JAR 内で宣言されたメソッドをリフレクションで取得し、その `Method` を同一の Wasmtime ストアにある別の Wasm インスタンスから `invoke` できる。作成元から宣言クラスと戻り値型まで含むシグネチャを取得し、実際の呼び出し元のアクセス権を確認する。実行時定義クラスがリンク済みの JAR 内クラスを検索するときは、そのクラスの型番号を現在の Wasm インスタンスに合わせて変換する。Java 8・11・17・21・25 の OpenJDK と、双方向の呼び出し、静的状態の共有、継承とブリッジ、引数変換、例外、アクセス制御を照合した。Java 25 では隠しクラスでも確認した。比較用 JAR では `CrossImageReflectiveMethodBody.class` をルートの `reflect-method.bin` として格納する。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodProbe.java) · [動的定義側](../tests/fixtures/CrossImageReflectiveMethodBody.java) · [Java Method.invoke](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))

**✅ 完了** 同一の Wasmtime ストア内で、別の Wasm インスタンスに渡した `Method` から、宣言クラス、名前、戻り値型、引数型、引数名、宣言された例外、修飾子、文字列表現を取得できる。作成元がメタデータを読み出し、`Member`・`Executable`・`Object` 経由でも同じ結果を返す。`Method.equals` は宣言クラス、名前、引数型、戻り値型を比較し、戻り値型が異なるブリッジメソッドを区別する。Java 8・11・17・21・25 の OpenJDK と、引数型の配列を変更した場合や、`hashCode` を含む比較の結果を照合した。Java 25 では隠しクラスとの受け渡しと、静的メソッドの `accessFlags` および `isDefault` も確認した。比較用のクラスは `javac -parameters` でコンパイルする。[比較用フィクスチャ](../tests/fixtures/CrossImageReflectiveMethodProbe.java) · [Java Method](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html)

コンパイル時に列を特定できずメタデータにも登録されていないプロキシの実行時生成と、ランタイム組み込みクラスで宣言された `Method` の Wasm インスタンス間での呼び出しは引き続き対応する。ほかにも、組み込みクラスの静的状態の共有、転送した `Method` のジェネリック型と注釈、動的フィールドのジェネリック型と注釈が残っている。

バイナリ経路では `ClassLoader.getResource`、`getResources`、システムローダー向けの静的メソッド、および `Class.getResource` が同梱リソースの URL を返す。列挙には同名のリソースをクラスパスの検索順で含め、各 URL の `openStream()` は対応する埋め込みバイト列を独立に読み取る。URL は成果物内の `jar:javawc:` アドレスを使う。カスタムクラスローダーは親ローダーを先に検索し、`findResource` と `findResources` を仮想呼び出しする。動的に定義したクラスはパッケージから相対名を解決し、定義ローダーに委譲する。`ClassLoader.resources` はストリーム評価時に検索し、`IOException` を `UncheckedIOException` で包む。汎用 URL 接続は実装途上。[リソース委譲の実装](../src/wasm/bytecode/resource/loader.rs) · [ClassLoader の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#getResources(java.lang.String))

名前付きモジュールの `Class.getResource*` と `Module.getResourceAsStream` は、所有モジュールのリソースを検索する。対象パッケージの `opens` と `--add-opens` を呼び出し元ごとに判定する。クラスローダーによる一覧検索では `.class`、モジュールのパッケージ外のリソース、記述子が無条件に開放するパッケージのリソースを公開する。無名モジュールの `getResourceAsStream` は、そのローダー自身の `findResource` を使う。Spring Boot 配備のアプリの無名モジュールも、アプリと依存 JAR の範囲で検索する。システムモジュール内の内容取得は実装途上。[モジュールのリソース検索](../src/wasm/bytecode/resource/module.rs) · [Module.getResourceAsStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html#getResourceAsStream(java.lang.String))

バイナリ経路の `ServiceLoader` は、クラスパス検索順に `META-INF/services` を取り込み、入れ子の JAR も含めたプロバイダー一覧をコンパイル時に作る。スレッドのコンテキストローダーと明示指定されたローダーの範囲を使い、イテレーターや `findFirst()` が必要とした時点でプロバイダーを生成する。インスタンスは同じローダーのイテレーター間で共有する。`stream()` は型を初期化前に取得できるプロバイダー記述子を返し、`reload()` で両方のキャッシュを破棄する。[プロバイダー一覧の実装](../src/wasm/bytecode/services/catalogue.rs) · [ServiceLoader の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html)

Java 11 以降では、`javawc-cli compile` と `run` の `--module-path` で通常の JAR を名前付きモジュールとして起動できる。必須依存とサービス宣言をたどって配備対象を選ぶ。`Class.getModule()` はアーカイブのモジュールを返す。`ServiceLoader.load` の直接呼び出しはサービス型へのアクセスを確認し、明示モジュールでは `uses` も確認する。`provides` に列記されたコンストラクターまたは静的 `provider()` は必要になった時点で呼ぶ。レイヤーを指定するオーバーロードはブートレイヤー内の名前付きプロバイダーを検索し、空レイヤーでは空の結果を返す。`jdk.compiler` が解決された場合は Rust 製の `JavaCompiler` も取得できる。[モジュールパスの解決](../src/java/binary_archive/modules.rs) · [Java ServiceLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html#load(java.lang.ModuleLayer,java.lang.Class))

モジュール記述子を持たないモジュールパス上の JAR は、`Automatic-Module-Name` またはファイル名で識別する。自動モジュールを一つ解決すると同じパス上の自動モジュールも配備する。サービス宣言は `META-INF/services` から読み、公開コンストラクターで生成する。[Java ModuleFinder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleFinder.html)

アプリケーションの型参照とクラス階層の解決では、アーカイブとシステムモジュールを対象に可読性と公開・開放範囲を確認する。可読性は直接・推移依存と、配備に含まれた静的依存から求める。システムモジュールは対象リリースの記述子を使い、クラスパス起動には同じリリースの既定のブート構成を適用する。解決されなかったシステムモジュールの型は `Class.forName` の検索対象からも外す。実行中のアクセス変更、動的モジュールレイヤー、追加のシステムサービスと動的に定義されたプロバイダーは実装途上。[JVM のアクセス制御](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.4)

`javawc-cli compile` とアーカイブを指定した `run` は、`--add-modules` で解決の起点を追加し、`--add-reads`、`--add-exports`、`--add-opens` を Wasm の生成に反映する。`setAccessible` と `trySetAccessible` は呼び出し元のモジュールを使って判定する。公開の追加は公開クラスの公開メンバーに作用し、開放の追加は非公開メンバーへのリフレクションにも作用する。[Java の起動オプション](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html#extra-options-for-java)

`Module.canRead`、`canUse`、`isExported`、`isOpen` は、バイナリ変換とリフレクションのアクセス判定に使う情報を Java コードから照会する。読み取りとパッケージアクセスに起動オプションを反映し、名前付きモジュールのパッケージには `ModulePackages` が宣言するリソース専用パッケージも含める。[Java Module](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html)

`ModuleLayer.boot()` は起動時に解決したモジュールと定義ローダーを `modules`、`findModule`、`findLoader` で返す。`Class.getModule()` と同じ `Module` オブジェクトを再利用し、ブートレイヤーの親は `ModuleLayer.empty()` とする。`configuration()` は解決済みのモジュールを `ResolvedModule` として返し、`reads()` で解決時の読み取り関係を照会できる。`--add-reads` は実行時の `Module.canRead()` に反映する。`ModuleReference` と `Module.getDescriptor()` は記述子を共有する。記述子から名前、open・automatic 属性、パッケージとサービスの `uses` を取得できる。配置先はシステムモジュールが `jrt:`、組み込みアーカイブが `javawc:` になる。動的な解決と残りの記述子 API は実装途上。[Java ModuleLayer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ModuleLayer.html) · [Java Configuration](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/Configuration.html)

アーカイブの名前付きモジュールと解決済みのシステムモジュールは、`ModuleReference.open()` で検索、列挙、ストリーム、`ByteBuffer` 用の `ModuleReader` を作る。クラスローダーと同じ埋め込みリソース表を使い、モジュール ID と対象リリースでエントリを選ぶ。標準型の仮想 `.class` は Rust ランタイムが登録した型とメンバーの宣言から生成し、Java 11 以降は `jrt:` URL を返す。`find()` が返した URI を URL に変換すると、そのエントリを開ける。システムモジュールの `module-info.class` はバージョン、修飾子、依存、公開・開放パッケージ、サービス宣言を保持する。クラス以外の標準リソースと汎用 URL ハンドラーは実装途上。[Java ModuleReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleReader.html) · [JVMS の Module 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.25)

`ModuleDescriptor.read` は `InputStream` と `ByteBuffer` からモジュール記述子を Rust で読み取る。`ModulePackages` がない場合は、指定されたパッケージ供給元を呼び出す。読み取った記述子と解決済みの記述子から、依存・公開・開放・サービス提供を型付きのオブジェクトとして取得できる。修飾子、公開・開放の相手先、サービス提供クラスの順序を保持し、バージョン解析と比較を Rust で行う。Java 21・25 では記述子と依存・公開・開放の `accessFlags()` を実装し、対象リリースとクラスファイル版ごとのフラグ定義を OpenJDK と照合した。記述子のビルダーは実装途上。[Java ModuleDescriptor](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleDescriptor.html) · [Java AccessFlag](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AccessFlag.html)

例外のメッセージ、原因、抑制例外は同じ WasmGC オブジェクトに格納する。`getLocalizedMessage()` と `toString()` はアプリのオーバーライドを呼び出す。`initCause` は明示的な null も設定済みとして扱い、抑制を無効にした例外でも自己抑制と null を検査する。整数のゼロ除算、欠落したアーカイブクラス、初期化に失敗したクラスの再利用はメッセージを保持する。[例外の実装](../src/wasm/bytecode/exceptions/throwable.rs) · [Throwable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Throwable.html)

アーカイブのクラス初期化に失敗すると、初回は元の `Error`、または元の例外を原因とする `ExceptionInInitializerError` が伝わる。後続の `NoClassDefFoundError` は Java 17・21・25 ではクラスごとに原因オブジェクトを共有し、初期化スレッド名、元の例外型・詳細メッセージ・スタックを保持する。Java 8・11 では原因を未設定のままにする。親クラスの初期化失敗、待機スレッドへの伝播、`getStackTrace()` を上書きした例外を OpenJDK と照合した。[初期化処理](../src/wasm/bytecode/link.rs) · [OpenJDK の初期化失敗の保持](https://raw.githubusercontent.com/openjdk/jdk/jdk-25%2B36/src/hotspot/share/classfile/javaClasses.cpp)

バイナリ経路の `getStackTrace` は Wasmtime の呼び出しフレームを、コンパイル時に取り込んだクラスファイルの `SourceFile` と `LineNumberTable` に対応付ける。作成時に取得したスナップショットは再送出でも保持される。`fillInStackTrace` で更新でき、`setStackTrace` と取得時は配列をコピーする。コンパイル済み Java メソッドのフレームを扱う。Rust ランタイムが実装するメソッドのフレームは実装途上。[フレーム取得](../src/runtime_cli/archive/stack_trace.rs) · [クラスファイル仕様](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.12)

バイナリ経路の `printStackTrace` は、標準エラー、Java の `PrintStream`、Servlet 応答の `PrintWriter` に出力する。抑制例外と原因の順序を保ち、共通する末尾フレームと参照が循環する箇所を OpenJDK と同じ形式で表示する。コマンドの未捕捉例外は標準エラーに出力し、終了コード 1 を返す。[例外の出力](../src/wasm/bytecode/stack_trace/print.rs) · [OpenJDK の Throwable](https://raw.githubusercontent.com/openjdk/jdk/jdk-25%2B36/src/java.base/share/classes/java/lang/Throwable.java)

バイナリ経路の文字列連結は Java 9 以降の `StringConcatFactory` と Java 8 の `StringBuilder` を扱う。レシピの定数をコンパイル時にまとめ、実行時は演算項を順番に変換して UTF-16 の結果配列を一度だけ割り当てる。既定の `Object.toString` は実装途上。[文字列連結の変換](../src/wasm/bytecode/concat.rs) · [StringConcatFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/StringConcatFactory.html)

浮動小数点の十進表記は対象リリースで切り替える。Java 8・11・17 の変換は `FloatingDecimal` の丸め境界を Rust で再現し、`Float` と `Double` の文字列化、`Formatter`、連結、コンパイル時の定数評価、Jakarta JSON の数値生成で共有する。`1e23`、非正規数、2 のべき乗とその隣接値を含む274,435個のビットパターンを Java 8・11・17・21・25 の OpenJDK と比較した。[Rust の変換](../src/wasm/strings/legacy.rs) · [OpenJDK 17 の FloatingDecimal](https://raw.githubusercontent.com/openjdk/jdk17u/jdk-17.0.17%2B10/src/java.base/share/classes/jdk/internal/math/FloatingDecimal.java)

`LambdaMetafactory` と `altMetafactory` は、ラムダとメソッド参照をキャプチャ用フィールドを持つ WasmGC クラスに変換する。キャプチャのない呼び出し位置はインスタンスを再利用する。コンストラクター、通常の仮想呼び出し、型消去後の実引数のキャスト、ボックス化、追加インターフェースとブリッジを扱う。ラムダの直列化と任意のブートストラップの実行は実装途上。[ラムダの変換](../src/wasm/bytecode/lambda.rs) · [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

バイナリ経路の `ArrayList` は WasmGC 配列に Java オブジェクトの参照を格納する。添字による取得・更新、挿入・削除、検索、`addAll`、型付き `toArray`、`Iterator` と `ListIterator` を扱う。`subList` は同じ配列を参照する。ルートからの `sort` と `replaceAll` が成功すると、既存のビューやイテレーターは無効になる。`sort` は安定なマージソートを使う。比較器の正確な呼び出し順と例外後の途中状態は実装途上。Java 21 以降は `SequencedCollection` の先頭・末尾操作に対応する。[コレクションの実装](../src/wasm/bytecode/collections/list.rs) · [一括操作の比較](../tests/fixtures/ArrayListBulkProbe.java)

Java 21 以降の `List.reversed()` は添字と走査方向を反転したライブビューを返す。編集は元のリストに反映され、再度 `reversed()` を呼ぶと元のリストを返す。共変戻り値の `LinkedList.reversed()` は `List` と `Deque` の逆順操作を同じビューから公開する。`AbstractList.subList()` は元のリストの仮想メソッドとイテレーターを使い、入れ子の編集に伴う親の範囲と変更カウントを更新する。[逆順ビューの実装](../src/wasm/bytecode/collections/list/reverse.rs) · [LinkedList の比較](../tests/fixtures/ReversedLinkedListProbe.java) · [AbstractList の範囲の比較](../tests/fixtures/AbstractListSubListProbe.java)

`AbstractCollection.toArray()` は `size()` を初期容量の目安に使い、イテレーターの結果に合わせて配列を伸縮する。型付きの配列では要素を読むたびに格納型を検査する。渡された配列に走査中に書き込んだ範囲は、イテレーターや型検査の例外が発生した場合も保持する。[配列化の実装](../src/wasm/bytecode/collections/list/abstract_methods/array.rs) · [比較用フィクスチャ](../tests/fixtures/AbstractCollectionArrayProbe.java)

`List.of` は固定引数と可変引数の各オーバーロードを扱い、配列を受け取ると独立したスナップショットを作る。`List.copyOf` は可変入力をコピーし、同じファクトリーで作成したリストを再利用できる。どちらも null 要素を拒否する。[変更不能リストの実装](../src/wasm/bytecode/collections/singleton.rs) · [比較用フィクスチャ](../tests/fixtures/ImmutableListFactoriesProbe.java)

`ArrayList.removeIf` は述語を評価して削除位置をビット集合に記録し、評価が成功した時点で要素を詰める。`removeAll` と `retainAll` は生存要素を走査中に詰め、`contains` の例外時までに決まった削除を反映する。Java 11 以降のサブリストにもルートの範囲操作を適用し、削除が成功すると親のサイズを更新する。Java 8 のサブリストはイテレーターで要素を削除する。[述語による削除の比較](../tests/fixtures/ArrayListRemoveIfProbe.java) · [包含判定による削除の比較](../tests/fixtures/ArrayListMembershipProbe.java)

`ArrayList` の `Spliterator` は WasmGC 配列の添字範囲を定数時間で二分し、要素をコピーせずに分割する。Java 8 のサブリストは生成時に範囲を固定し、Java 11 以降は利用時にビューの範囲を取得する。`Collection.stream()` と `parallelStream()` は仮想呼び出しで `spliterator()` を取得し、正確な要素数が取れる場合は Java 11 以降の `count()` で使う。[分割の比較](../tests/fixtures/ArrayListSpliteratorProbe.java) · [ストリームの比較](../tests/fixtures/CollectionStreamSpliteratorProbe.java)

`PriorityQueue.spliterator()` は最初の走査やサイズ取得時に範囲を確定し、ヒープの添字範囲をコピーなしで二分する。Java 8 では `tryAdvance()` のコールバック後に構造変更を検査し、Java 11 以降はコールバック前に検査する。Java 11 以降の一括削除は削除位置をビット集合に記録し、評価後に生存要素を詰めてヒープを再構築する。Java 8 の一括削除は継承元のイテレーターを使う。Java 8・11・17・21・25 の各対象向け JAR を OpenJDK と Wasmtime で実行して照合した。[走査の実装](../src/wasm/bytecode/collections/priority_queue/spliterator.rs) · [一括操作の実装](../src/wasm/bytecode/collections/priority_queue/bulk.rs) · [比較用フィクスチャ](../tests/fixtures/PriorityQueueTraversalProbe.java)

`SortedSet` の分割走査は元の比較器を公開する。`Collections.unmodifiableSortedSet()` と `unmodifiableNavigableSet()` は同じ集合を参照し、部分集合を返す場合も変更を拒否する。Java 21 以降の `NavigableSet.reversed()` は `descendingSet()` を呼ぶ。`PriorityQueue` は順序付き集合を受け取る両方のコンストラクターで比較器を保持し、整列済みの要素を再比較せずにヒープへコピーする。一般の `SortedSet.reversed()` は実装途上。[順序付き集合の実装](../src/wasm/bytecode/collections/sorted_set.rs) · [比較用フィクスチャ](../tests/fixtures/SortedSetProbe.java)

`TreeSet` は WasmGC ノードの AVL 木を用いる。検索・挿入・削除は対数時間で、前後の要素の検索、昇順・降順イテレーター、共有ノードへの逆順ビューを扱う。比較器が等しい順序付き入力からは、要素を再比較せずに木を構築できる。OpenJDK の赤黒木とは比較器の呼び出し順が異なり得る。`subSet()`・`headSet()`・`tailSet()` は元の木を参照し、逆順ビューでも境界を保持する。境界までの走査で範囲のサイズを計算し、構造変更まで結果を再利用する。全体の spliterator は最初の走査・分割・サイズ取得まで木を確定せず、既存ノードを境界として分割する。範囲ビューは境界付きのイテレーターを再利用する。AVL 木と赤黒木では分割位置が異なり得る。直列化は実装途上。[TreeSet の実装](../src/wasm/bytecode/collections/tree_set.rs) · [平衡化](../src/wasm/bytecode/collections/tree_set/balance.rs) · [比較用フィクスチャ](../tests/fixtures/TreeSetProbe.java) · [範囲ビューの比較](../tests/fixtures/TreeSetRangeProbe.java) · [分割走査の比較](../tests/fixtures/TreeSetSpliteratorProbe.java)

`LinkedList.spliterator()` は初回利用時に先頭ノードと要素数を取得する。通常の走査はノードをたどり、分割すると先頭の区間を独立した WasmGC 配列に格納する。分割する区間は 1,024 要素ずつ増える。リストの構造変更はコールバック後に検査する。[分割走査の実装](../src/wasm/bytecode/collections/list/linked/spliterator.rs) · [比較用フィクスチャ](../tests/fixtures/LinkedListSpliteratorProbe.java)

バイナリ経路の `HttpClient.send` と `sendAsync` は、WasmGC 上のリクエストとレスポンスを Rust のホスト境界で Wasmtime の WASI HTTP 送信処理につなぐ。組み込みの文字列・バイト配列の送受信と、接続・リクエストのタイムアウトを扱う。`NEVER`、`NORMAL`、`ALWAYS` のリダイレクトポリシー、相対 `Location`、ステータスに応じたメソッドと本文の扱い、オリジン変更時のヘッダーの除外、`previousResponse()` に対応する。リクエストのタイムアウトはホップごとに適用する。[Java 側の型とメソッド](../src/wasm/bytecode/http.rs) · [WASI HTTP 送信境界](../src/runtime_cli/archive/http.rs) · [OpenJDK のリダイレクト処理](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/java.net.http/share/classes/jdk/internal/net/http/RedirectFilter.java)

バイナリ経路の `sendAsync` は、Rust の通信タスクを開始して `CompletableFuture` を返す。複数の通信は並行し、完了結果は呼び出し側の WasmGC ストアで Java オブジェクトになる。`get(timeout, unit)` の待ち時間が切れても通信は続き、`cancel(true)` は進行中の通信を中断する。Java 21 以降の `shutdown()` は新規要求を拒否し、受理済みの通信を完了させる。`shutdownNow()` は未完了の通信を中断する。`awaitTermination(Duration)` の待機中は他の Java スレッドを実行でき、割り込みを処理する。`close()` は割り込み時に未完了の通信をキャンセルし、割り込みフラグを復元する。クライアントは明示的な `ProxySelector` または作成時の既定セレクターを使う。組み込みの既定セレクターはリクエストごとに Java のプロキシプロパティと除外パターンを評価する。HTTP は絶対 URI を送り、HTTPS は通信ごとに CONNECT トンネルを作る。リダイレクトは決定済みのルートを引き継ぐ。HTTP の転送と HTTPS CONNECT は Basic プロキシ認証に対応し、接続先とプロキシの認証情報を別々に管理する。デスクトップ環境のプロキシ検出は実装途上。[非同期送信の Rust 実装](../src/runtime_cli/archive/http/asynchronous.rs) · [Future の実装](../src/wasm/bytecode/concurrent.rs) · [終了処理の比較](../tests/fixtures/HttpClientLifecycleProbe.java) · [プロキシの比較](../tests/fixtures/HttpProxyProbe.java) · [既定のプロキシの比較](../tests/fixtures/HttpDefaultProxyProbe.java) · [プロキシ認証の比較](../tests/fixtures/HttpProxyAuthenticationProbe.java)

リクエストとレスポンスの `HttpHeaders` は名前の大文字小文字を区別せず、同名ヘッダーの値を元の順序で返す。`map()` のマップ、値リスト、エントリーは変更できない。`HttpHeaders.of` は空白を除いた名前と値でフィルターを呼び、採用された値をコピーする。`firstValueAsLong` は Java の数値解析を使い、`stream()` を呼べる `OptionalLong` を返す。[ヘッダーの Rust 実装](../src/runtime_cli/archive/http/headers.rs) · [Java HttpHeaders](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpHeaders.html)

`HttpClient.Builder.cookieHandler()` はアプリケーションで実装した `CookieHandler` を保持する。同期・非同期送信とリダイレクトの各ホップで、送信前に `get()`、応答時に `put()` を呼ぶ。引数のヘッダーは読み取り専用で、コールバックが投げた Java 例外を呼び出し元へ伝える。`CookieManager` はメモリー内の既定 `CookieStore` と `CookiePolicy` を使う。取得した `HttpCookie` はストア内の同じオブジェクトを参照し、Cookie を送るときに接続先のパス、ポート、セキュリティ属性を適用する。`CookieHandler` のグローバル既定値も設定・取得できる。`getCookies()` は追加・置換・削除・期限切れを反映する変更不能なビューを返す。旧式の有効期限表記のうち、2 桁年と数値の GMT オフセットに対応する。`URLConnection` への統合は実装途上。[Cookie の処理](../src/runtime_cli/archive/http/cookies.rs) · [比較用フィクスチャ](../tests/fixtures/HttpCookieHandlerProbe.java) · [CookieManager の比較](../tests/fixtures/HttpCookieManagerProbe.java)

`BodyPublishers.ofString(String, Charset)` と `BodyHandlers.ofString(Charset)` は、指定された文字セットを使う。引数なしの文字列ハンドラーは、応答の `Content-Type` を読んで文字セットを選び、未指定または未対応なら UTF-8 を使う。`BodySubscribers.ofString(Charset)` と `ofByteArray()` は、渡された各 `ByteBuffer` の現在位置から上限までを蓄積し、転送完了後に結果を返す。異常終了時は原因を保持し、完了後は蓄積用バッファの参照を解放する。[購読処理](../src/wasm/bytecode/http/handled/body.rs) · [Java BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)

`BodyHandlers.ofByteArrayConsumer` と `BodySubscribers.ofByteArrayConsumer` は各バッファーを独立したバイト配列として渡し、EOF で空の `Optional` を通知する。`HttpRequest.newBuilder(request, filter)` はヘッダーの値ごとにフィルターを呼び、元のボディーパブリッシャーやタイムアウトを保持する。`Builder.headers(String...)` は名前と値を順番に追加する。`expectContinue(true)` を設定した要求とそのコピーは `Expect` を送る。通信処理は `100 Continue` まで本文を遅延させ、待機中に最終応答を受けた場合は本文を開かない。Java 24 以降では中間応答を5秒待った後に本文を送る。以前の対象バージョンでは中間応答またはリクエストのタイムアウトを待つ。[バイト配列の購読](../src/wasm/bytecode/http/handled/byte_consumer.rs) · [リクエストのコピー](../src/wasm/bytecode/http/request_builder.rs) · [比較用フィクスチャ](../tests/fixtures/HttpRequestCopyAndConsumerProbe.java) · [Expect の比較](../tests/fixtures/HttpExpectContinueProbe.java)

`BodyHandlers.ofInputStream()` は最終応答のヘッダー到着時にレスポンスを返し、本文を WASI HTTP ストリームから必要に応じて読み取る。EOF と `close()` で接続を解放する。`shutdown()` の呼び出し後も既存のストリームは読み続けられ、開いている通信が完了するとクライアントが停止する。`shutdownNow()` は読み取りを中断して接続を閉じる。`InputStream.transferTo(OutputStream)` は一定サイズの配列を再利用し、実際の入出力実装を仮想呼び出しする。[本文の Rust 実装](../src/runtime_cli/archive/http/incoming.rs) · [Java BodyHandlers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofInputStream())

`BodyHandlers.ofPublisher()` もヘッダー到着時にレスポンスを返す。購読者は一つに限り、要求数に応じて読み取り専用の `ByteBuffer` を変更不能な `List` に入れて渡す。ホストは一つの WASI フレームを先読みし、アプリに渡すバッファは最大 16 KiB とする。終端、読み取りエラー、キャンセルをクライアントの終了処理に連携する。独自の `BodyHandler` と `BodySubscriber` は実装途上。[レスポンスの Flow 実装](../src/runtime_cli/archive/http/response.rs) · [Java BodyHandlers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofPublisher())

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

`BodyHandlers.fromLineSubscriber` と `BodySubscribers.fromLineSubscriber` は要求された行数を上限として下流に渡す。任意の区切り文字を連続する UTF-16 コード単位として照合し、入力バッファーをまたぐ部分一致も保持する。要求が残っていない状態で EOF を受け取った場合も、区切り文字のない最終行を後続の要求まで保持する。このケースでは OpenJDK 21・25 との出力差を確認した。[購読処理](../src/wasm/bytecode/http/handled/line_subscriber.rs) · [比較用フィクスチャ](../tests/fixtures/HttpLineSubscriberProbe.java)

バイナリ経路は `thenApply`、`thenAccept`、`thenRun`、`thenCompose`、`exceptionally`、`exceptionallyCompose`、`handle`、`whenComplete` の完了を反復処理する。コールバックは待機中、コンパイル済みのループ入口、Servlet の定期処理で元の WasmGC ストアに戻り、Java の参照と例外を受け取る。非同期 Executor と複数の入力を組み合わせるステージ操作は実装途上。[後続処理の Rust 実装](../src/runtime_cli/archive/stages.rs) · [Java の呼び出し](../src/wasm/bytecode/concurrent/stages.rs) · [CompletionStage](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/concurrent/CompletionStage.html)

WAR は `compile` と `serve` で配備できる。入口 Servlet を指定する場合は `compile --servlet` を使う。`WEB-INF/classes` と対象の `WEB-INF/lib` のクラスファイルから `@WebServlet`、`@WebFilter`、`@WebListener` を読み取り、URL・Servlet 名のマッピング、初期化パラメーター、起動順を配備記述子と統合する。`web.xml` とフラグメントの設定を優先し、順序指定と `metadata-complete` に従って走査対象を選ぶ。`@ServletSecurity` と配備記述子の許可・拒否、ロール、HTTP メソッド別の制約を適用する。同じ URL パターンでは記述子の制約が優先する。BASIC を宣言した WAR は `serve --realm` でロールを照合できる。プログラムからの認証は、ログイン時の既存セッション ID の更新とログアウト時の認証解除を扱う。`deny-uncovered-http-methods` は最もよく一致するセキュリティパターンで制約がないメソッドを 403 にする。`security-role-ref` は現在の配備先 Servlet の `isUserInRole` に適用する。`CONFIDENTIAL` と `INTEGRAL` が要求される平文の HTTP は既定で 403 とし、明示された HTTPS 転送先がある場合は認証前にリダイレクトする。組み込みの Servlet リスナーは `--tls-cert` と `--tls-key` で TLS を終端し、ALPN で HTTP/1.1 または HTTP/2 を選択する。実際の接続状態をリクエスト、ServletConnection、およびセッション Cookie に反映する。[バイナリのアノテーション走査](../src/wasm/http/servlet/binary_annotations.rs) · [Jakarta Servlet の配備メタデータ仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#assembling-the-descriptor-from-web-xml-web-fragment-xml-and-annotations)

`ServletContext` は `web.xml` のリクエスト既定文字コードを返し、起動中の setter で変更できる。フォーム本文のデコードでは、リクエストの上書き、`Content-Type` の charset、アプリケーションの既定値の順に選ぶ。[Servlet の文字コード](../src/runtime_cli/binary_servlet/parameters.rs) · [Tomcat との比較](../tests/fixtures/ServletContextEncodingProbe.java)

`ServletContext` はレスポンスの既定文字コードも起動中に設定できる。`getWriter()` 取得時に本文の文字コードを固定し、`resetBuffer()` では選択を維持する。`reset()` は選択を解除し、次の writer でヘッダーと本文に同じ文字コードを適用する。[レスポンスの文字コード](../src/runtime_cli/binary_servlet/response_encoding.rs) · [比較用フィクスチャ](../tests/fixtures/ServletResponseEncodingProbe.java)

`ServletContext.setInitParameter()` と `setSessionTimeout()` は起動中の設定を反映する。既存の初期化パラメーターの値を保ち、後続の起動コールバックから追加された値を参照できる。既定タイムアウトは新規セッションに適用する。[起動中の設定](../src/wasm/bytecode/servlet/context_settings.rs) · [Tomcat との比較](../tests/fixtures/ServletContextSettingsProbe.java)

`ServletContext` から Servlet とフィルターの登録を照会できる。配備記述子とアノテーションの登録名、クラス名、初期化パラメーター、マッピング、記述子の `run-as` を参照できる。取得したコレクションは配備中の登録情報から独立する。[登録照会の実装](../src/wasm/bytecode/servlet/registration.rs) · [Tomcat との比較](../tests/fixtures/ServletRegistrationProbe.java)

起動中は `Registration.setInitParameter()` と `setInitParameters()` でパラメーターを設定できる。バッチに既存の名前が含まれる場合は競合した名前を返してバッチ全体を適用しない。設定は `ServletConfig` と `FilterConfig` の初期化に反映される。起動後は Servlet とフィルターの両方で `IllegalStateException` を返す。[Servlet 6.1 の仕様](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/registration) · [比較用フィクスチャ](../tests/fixtures/ServletRegistrationInitProbe.java)

`ServletRegistration.addMapping()` は起動時に登録済み Servlet のルートを追加する。別の Servlet が使っているパターンが一つでも含まれる場合はバッチ全体を適用しない。直接のリクエスト、フォワード、`getMappings()` は更新後のルート表を使う。[Servlet 6.1 の仕様](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletRegistration.html) · [比較用フィクスチャ](../tests/fixtures/ServletDynamicMappingProbe.java)

`HttpServletRequest.getCookies` と `HttpServletResponse.addCookie` は、同名のリクエスト Cookie、`Set-Cookie` の有効期限、`SameSite`・`Partitioned` などの属性を扱う。`Cookie` は複製、等価比較、ハッシュ計算に対応する。`getAttributes()` は読み取り専用のライブビューを返し、キーの大文字と小文字を区別しない。[Cookie の変換](../src/runtime_cli/binary_servlet/cookies.rs) · [Tomcat との比較](../tests/fixtures/ServletCookieProbe.java)

`HttpServletRequest` はヘッダー名と同名の値を列挙する。`getIntHeader()` は Java の整数解析を使い、`getDateHeader()` は HTTP の3種類の日付形式と Unix エポック以前の日付を扱う。Wasmtime サーバーではヘッダー名を小文字に正規化する。[ヘッダーの処理](../src/runtime_cli/binary_servlet/request_headers.rs) · [Tomcat との比較](../tests/fixtures/ServletRequestHeaderProbe.java)

Servlet 2.2 と 2.3 の DTD 形式の配備記述子を読み込み、実効バージョンに反映する。リクエストから HTTP バージョン、ホスト、ポート、接続元・接続先のソケットアドレス、ディスパッチ先に応じた URL を取得できる。組み込みサーバーは平文 HTTP を扱う。[Tomcat との比較](../tests/fixtures/ServletOriginProbe.java)

リクエストの `getContentLengthLong()` は宣言された長さを返し、本文を消費しない。長さが不明な場合は `-1` を返す。`getContentLength()` は Tomcat と同様に `Integer.MAX_VALUE` 以上でも `-1` を返す。未認証リクエストの認証種別・ユーザー・プリンシパルは `null`、ロール照会は `false` を返す。[Tomcat との比較](../tests/fixtures/ServletRequestMetadataProbe.java)

`ServletContext.createServlet()`・`createFilter()`・`createListener()` は公開の引数なしコンストラクターを呼ぶ。コンポーネントの登録と初期化はそれぞれのライフサイクル操作で行う。リスナーは対応する Servlet インターフェイスを検査する。[Tomcat との比較](../tests/fixtures/ServletComponentFactoryProbe.java)

`HttpServlet.service` は `GET` と `HEAD` で `getLastModified()` の上書きを呼ぶ。条件付き GET は秒単位で `If-Modified-Since` と比較し、変更がなければ 304 を返す。HEAD は `doHead()` を通常どおり呼ぶ。既存の `Last-Modified` を保ち、`setDateHeader()` と `addDateHeader()` は日時を GMT で書き込む。[条件判定の実装](../src/wasm/bytecode/servlet/conditional.rs) · [Tomcat との比較](../tests/fixtures/ServletConditionalRequestProbe.java)

`HttpServletResponse` は `getHeader()`、`getHeaders()`、`getHeaderNames()` を公開する。名前の列挙には設定時の表記を使い、通常の値は重複を取り除いて追加順のスナップショットとして返す。`setIntHeader()` と `addIntHeader()` は符号付き整数を書き込む。[応答ヘッダーの実装](../src/runtime_cli/binary_servlet/response_headers.rs) · [Tomcat との比較](../tests/fixtures/ServletResponseHeaderProbe.java)

非同期対応の Servlet・フィルターは `startAsync`、`AsyncContext.start`、再ディスパッチ、完了、タイムアウトを使える。再ディスパッチでは `ASYNC` フィルターを選び、新しい非同期サイクルを開始できる。本文とタイムアウトを待つ間は Wasmtime のストアを解放する。`ServletInputStream` の `ReadListener` は読み取り可能時、入力終了時、読み取りエラー時に呼ばれる。[Servlet の非同期処理](../src/runtime_cli/binary_servlet/asynchronous.rs) · [Jakarta Servlet の非同期処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#asynchronous-processing)

`HttpServletRequest.getAttributeNames()` は、有効な forward・include・async の属性名とアプリケーション属性名を返す。入れ子の名前付き include の間は外側の include 属性が隠れ、復帰時に再び見える。属性名と値を同じ WAR で Tomcat と比較する。[Servlet のディスパッチ属性](../src/runtime_cli/binary_servlet/dispatch.rs) · [比較用フィクスチャ](../tests/fixtures/ServletDispatchAttributeProbe.java)

`RequestDispatcher.forward` の転送先が非同期サイクルを開始すると、そのサイクルのタスクや再ディスパッチもレスポンスへ書き込める。同期転送では、転送が成功した時点でレスポンスが確定する。[転送終了時の処理](../src/runtime_cli/binary_servlet/dispatch.rs) · [Tomcat との比較](../tests/fixtures/ServletForwardAsyncProbe.java)

`ServletOutputStream` の `WriteListener` は、出力可能になった初回と、`isReady()` が `false` を返した後に空きができたときに呼び出す。送信処理は Wasmtime のストアを解放した状態でキューの空きを待つ。保留中の `ByteBuffer` は、キューへの引き渡しが済んだ時点で位置を更新する。`close()` と `AsyncContext.complete()` が連続して呼ばれた場合も、受理済みの本文を送ってからレスポンスを終了する。送信待ち中のクライアント切断は `WriteListener.onError` に通知する。[出力バッファーと送信待ち](../src/runtime_cli/binary_servlet/response_output.rs) · [ServletOutputStream](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletOutputStream.html)

組み込みホストでは、バイナリ WAR の `HttpServletRequest.upgrade()` が HTTP/1.1 の接続をアプリケーションのハンドラーに引き渡す。Servlet とフィルターの終了後に `init(WebConnection)` を呼び、ヘッダーと一緒に読み込んだバイトを後続の読み取りに渡す。`WebConnection` はブロッキング I/O と `ReadListener`・`WriteListener` を使える。コールバックの準備待ちは Wasmtime のストアの外で行う。ブロッキング I/O は戻るまで共有ストアを占有する。接続終了時に `destroy()` を呼ぶ。[HTTP アップグレードの実装](../src/runtime_cli/binary_servlet/upgrade.rs) · [Jakarta Servlet のアップグレード処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#upgrade-processing)

`AsyncListener` は登録順に呼び出す。`AsyncEvent` はリクエスト・レスポンスへの参照と、エラー時には元の例外を保持する。再ディスパッチ先でサイクルを開始すると同じ `AsyncContext` を更新し、`onStartAsync` で再登録されたリスナーに次の通知を送る。タイムアウトおよび非同期ディスパッチ中のエラーでは、リスナーによる完了・再ディスパッチをエラーページより優先する。`createListener` は公開された引数なしコンストラクターを呼び出す。Jakarta EE のリソース注入は実装途上。[Java 側のイベントと通知](../src/wasm/bytecode/servlet/asynchronous.rs) · [同じ WAR で比較する試験](../tests/fixtures/ServletAsyncListenerProbe.java) · [Servlet の AsyncEvent](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/AsyncEvent.html)

組み込み Wasmtime ホストは登録された Servlet とフィルターごとにインスタンスを保持する。リクエストのパス・ヘッダー・クエリ、本文のブロッキング読み取り、テキスト応答と終了処理を扱う。直接のリクエストでは URL と Servlet 名に従って WasmGC 上の `FilterChain` を実行する。チェーンはフィルターから受け取ったリクエストとレスポンスを次の呼び出しに渡す。コンテナ初期化子、その他のディスパッチ、セッションの活性化通知、独立した WASI HTTP コンポーネントは実装途上。[バイナリ Servlet の配備処理](../src/wasm/bytecode/servlet/deployment.rs) · [組み込みホスト](../src/runtime_cli/binary_servlet.rs)

クエリと URL エンコードされた POST フォームを `getParameter`、`getParameterValues`、`getParameterNames`、`getParameterMap` で取得できる。重複値はクエリ、フォームの順に保持する。本文はパラメーターを初めて要求されたときに読み、先に `getInputStream()` を選んだ場合はアプリケーションが読める状態に保つ。リクエストや `web.xml` の文字コード設定を反映し、フォームのサイズを 2 MiB、パラメーター数を 1,000 件まで扱う。Java 8・11・17・21・25 の成果物を Tomcat 11 のフォーム処理と比較した。[Rust のフォーム処理](../src/runtime_cli/binary_servlet/parameters.rs) · [Jakarta Servlet のパラメーター仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#when-parameters-are-available)

`@MultipartConfig` と配備記述子の設定に従い、`getParts()` と `getPart()` はアップロードされたパートとヘッダーを返す。ファイル名のない欄は同じパラメーター API から取得できる。`Part.getInputStream()` は独立して読み進められ、`Part.write()` は設定された場所を基準に WASI で事前オープンされたディレクトリに出力する。`getParts()` を先に呼んでも、クエリをフォームより先に返す Servlet 仕様の順序を適用する。[Rust のマルチパート処理](../src/runtime_cli/binary_servlet/multipart.rs) · [Jakarta Servlet のファイルアップロード仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#file-upload)

バイナリ WAR の `RequestDispatcher` は、絶対パス、リクエストからの相対パス、Servlet 名による同期 `forward` と `include` を実行する。渡されたリクエストとレスポンスを対象のフィルターチェーンに渡し、転送先のクエリを優先する。`DispatcherType`、`HttpServletMapping`、元の転送元やインクルード先を示す属性を取得できる。転送は未確定の本文を消去して、成功時に応答を確定する。インクルードは外側のステータスとヘッダーを保って本文を追記する。呼び出しが終了した時点で親リクエストのルート情報を復元する。非同期ディスパッチと転送・インクルード属性の列挙は実装途上。[ホスト側のディスパッチ](../src/runtime_cli/binary_servlet/dispatch.rs) · [Jakarta Servlet の仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#dispatching-requests)

バイナリ WAR の `sendError()`、未マッピング URL の 404、フィルターチェーンから伝播した Java 例外は、`web.xml` のエラーページに接続する。例外は継承階層で最も近い型を選び、必要に応じて `ServletException` の原因を照合する。HTTP ステータス別と既定のページも扱う。エラー Servlet は GET として起動し、元のメソッド・URI・クエリや例外をリクエスト属性で取得できる。`ERROR` にマップされたフィルターが実行される。応答の確定後にエラーページを追記する処理は実装途上。[エラー処理の実装](../src/runtime_cli/binary_servlet/error.rs) · [Jakarta Servlet のエラー処理](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#error-handling)

WAR のルートと `WEB-INF/lib` 内の JAR の `META-INF/resources` から静的ファイルを Wasm 成果物に埋め込む。通常リクエスト、`forward`、`include`、エラーページには同じデータを使い、対象のフィルターを実行する。ウェルカムファイルと MIME 設定を適用する。公開 URL からの `WEB-INF` と `META-INF` へのアクセスは 404 を返す。Servlet を含まない WAR も配信できる。[静的ファイル配信](../src/runtime_cli/binary_servlet/static_files.rs) · [Jakarta Servlet の配備ディレクトリ仕様](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#directory-structure)

静的ファイルのバイト列から強い ETag を作り、ZIP エントリーに更新時刻があれば UTC として `Last-Modified` を返す。条件付きリクエストを先に評価し、GET では単一・複数のバイト範囲を処理する。満たせない範囲には 416 と `Content-Range` を返す。日付だけの `If-Range` では全体を配信する。レスポンスラッパーのステータス・ヘッダー・出力メソッドを経由し、直接配信では既存の応答バッファーと転送待機を使って分割送信する。`include` とエラーページはファイル全体を使う。条件判定にはホストが受信したヘッダーを使う。[静的配信の条件と範囲](../src/runtime_cli/binary_servlet/static_files/semantics.rs) · [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html#section-13)

リクエスト属性は WasmGC 上に Java オブジェクトへの参照を保持する。フィルター、ラッパー、Servlet が同じオブジェクトを参照する。属性名の列挙はスナップショットを使い、列挙中の属性削除を扱える。Servlet とフィルターの初期化パラメーター名も列挙できる。[リクエスト属性](../src/wasm/bytecode/servlet/attributes.rs) · [列挙の実装](../src/wasm/bytecode/collections.rs)

配備記述子で登録された `ServletRequestListener` と `ServletRequestAttributeListener` は、元のリクエストと配備物で共有する `ServletContext` を受け取る。開始と属性の通知は宣言順、終了は逆順に実行する。Servlet またはフィルターが例外を投げた場合は例外をリクエスト属性に保存してから終了通知を行う。[リクエストリスナー](../src/wasm/bytecode/servlet/listeners.rs)

配備記述子で登録されたコンテキストリスナーはフィルターと Servlet の初期化前・破棄後に呼び出される。開始は宣言順、終了は逆順で実行する。コンテキスト属性は配備物内の複数のリクエストで同じ Java オブジェクトへの参照を保持し、属性の追加・置換・削除を宣言順に通知する。起動・終了通知が Java 例外を投げた場合は、残りの通知と後片付けを終えてから最初の例外を報告する。

バイナリ WAR の `HttpSession` は配備記述子の Cookie 設定と無操作タイムアウトを使う。組み込みホストは WasmGC 上のセッションを保持し、属性を同じ Java 参照として次のリクエストに渡す。ID の変更、明示的な無効化、タイムアウトに対応し、失効した ID で元のセッションにアクセスできないことを Tomcat と比較した。[セッション管理](../src/runtime_cli/binary_servlet/sessions.rs) · [HttpSession の実装](../src/wasm/bytecode/servlet/sessions.rs)

バイナリ WAR は `COOKIE` と `URL` の両方を既定で使い、配備記述子で追跡モードを指定できる。Cookie がないリクエストでは、パスパラメーターからセッションを再開する。`encodeURL` と `encodeRedirectURL` は現在のサーバー宛てのリンクにセッション ID を付け、クエリとフラグメントを保持する。`sendRedirect` は相対 URL をそのまま `Location` に書き込み、応答を確定する。[URL の実装](../src/runtime_cli/binary_servlet/session_urls.rs) · [Jakarta Servlet 6.1 §7.1](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#session-tracking-mechanisms)

配備記述子の `HttpSessionListener`、`HttpSessionAttributeListener`、`HttpSessionIdListener` は、セッションと属性の Java 参照を受け取る。明示的な無効化、無操作タイムアウト、サーバー終了は同じ WasmGC の破棄経路を通る。セッションを参照できる間に破棄通知を逆順で実行し、無効化後に属性の削除を通知して WasmGC ルートを解放する。[セッション破棄](../src/wasm/bytecode/servlet/sessions.rs) · [ホストの失効処理](../src/runtime_cli/binary_servlet/sessions.rs)

`HttpSessionBindingListener` を実装した属性値には、保存前と置換・削除後に値自身のメソッドを呼び出す。配備記述子への登録は不要で、無効化・タイムアウト・サーバー終了で削除される属性も同じ通知を受け取る。[セッション属性](../src/wasm/bytecode/servlet/attributes.rs)

バイナリ WAR の `HttpSession.Accessor` は、元のリクエストの外でも同じ WasmGC セッションをコールバックに渡す。リクエストとアクセサーの両方が無操作タイムアウトの計算に参加し、ネストしたコールバックや例外がある場合もアクセスを終了する。アクセサーは取得時の ID を保持し、ID の変更・無効化・期限切れ後の呼び出しは `IllegalStateException` になる。[Rust ホストのアクセス処理](../src/runtime_cli/binary_servlet/sessions.rs) · [Jakarta Servlet 6.1 の Accessor](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/http/HttpSession.Accessor.html)

## ソースコンパイラでの検討と計測

以下はソースコンパイラで行った実装と調査の記録。計測結果と、Java の動作を保つための最適化条件はアーカイブコンパイラでも参照する。

Java ソースをビルドするときに、**どのクラスが生成され、どの操作が観測されるか**を解析し、用途に合ったデータ表現と処理を選ぶ。Java のソースと公開 API はそのまま使えるようにする。配布物には必要な標準ライブラリを含め、アプリの配備先に Rust ツールチェーンを要求しない。

旧ソースコンパイラでは、Rust でビルドした javawc と同梱ソースだけでアプリのビルドから起動まで行う構成を検討した。現行の構成では、Java のビルドツールがアプリの JAR・WAR を作成し、javawc がそのクラスファイルを Wasm に変換する。変換と配備先での実行には同梱されたランタイムとクラスファイルを使う。

**現行の着手順は、Wasm のネイティブ AOT を前提に、基本 API の対応、文字列比較、配列コピー、寿命が明確な割り当ての除去を優先する。** 第22〜25節に JDK との比較、AOT の実測、実装順をまとめた。第26節では、呼び出し元と配布物が決まることで、実行時の型判定や処理手順の解釈をどこまで省けるかを検証する。

第27節では、javawc 内でのアノテーション処理と、`Proxy.newProxyInstance` のインターフェースプロキシおよび Spring AOP の具象クラスプロキシの事前生成を扱う。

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

1. **対象を厳密に同定する。** 標準ライブラリの供給元、完全修飾クラス名、解決済みの宣言・シグネチャ、Java リリース、実装の版を照合する。ユーザー指定の native binding、JAR が供給した同名クラス、サブクラスの override を尊重する。最初は同梱クラスを対象とし、指定版の OpenJDK ソースへの適用は動作を照合したものから登録する。
2. **型消去前の情報と実際の操作を結ぶ。** 現在の本体変換は型解決と命令生成を併せて行う。解決済み呼び先、式の型、割り当て元、制御フロー、評価順、例外を投げ得る操作を記録できる小さな中間表現を候補メソッドから導入する。既存のオーバーロード解決と型推論を共用し、最適化の有無で解決結果が変わらないようにする。
3. **生成箇所ごとに利用を追う。** ローカル変数・引数・戻り値・分岐で合流する別名を追跡する。値がフィールドや配列に保存される、ラムダに捕捉される、公開境界へ渡る、比較・同期・反射に使われるかを記録する。コンテナ本体、要素、iterator・ビューは別の寿命を持ち得る。まず単一メソッド内で完結させ、次に既知の private/final メソッドへ解析を広げる。
4. **呼び出しグラフと副作用を求める。** 仮想・インターフェース呼び出し、コンストラクタ、クラス初期化、例外ハンドラ、ラムダ、登録済みコールバックを辺に加える。再帰は要約が安定するまで計算する。未解析の呼び先やリンク先からの再入を含む場合は「参照を保持・変更し得る」と扱う。全プログラムがリンクできるときに限り、リンク時にこの判定を細かくする。
5. **割り当て単位で表現を一つ選ぶ。** 専用表現の条件をすべて満たせば、生成・操作・解放をまとめて変換する。一か所でも公開ビューが必要なら、初期版はそのインスタンスの生成時から一般表現を使う。別名が生じた後に内容だけをコピーして切り替えると、変更や参照同一性が分裂する。特殊化の数と増加する Wasm バイト数にも上限を設ける。
6. **理由を開発者が調べられるようにする。** ビルド用の任意レポートにソース位置、生成元、選択した表現、見送った理由、追加される関数・データを出す。規則ごとに無効化できる比較ビルドを用意する。代替となる Java 基本実装もない API は、従来どおりソース位置付きで対応状況を知らせる。

`ThreadLocal` と `InheritableThreadLocal` は Java スレッドごとに独立したテーブルを遅延確保する。キーは弱参照で保持し、継承テーブルだけを子スレッドの生成時に `childValue()` 経由でコピーする。終了時には両テーブルへの参照を解放する。`AtomicBoolean` は単一の WasmGC ストア内で、中断点を設けずに比較・更新・交換を行う。Java 9 で追加された操作は対象バージョンに応じて公開する。[ThreadLocal の比較](../tests/fixtures/ThreadLocalProbe.java) · [AtomicBoolean の比較](../tests/fixtures/AtomicBooleanProbe.java)

`Runtime` の終了フックはコマンドの通常終了時と `exit()` 時に登録済みの Java スレッドとして実行する。`halt()` は直ちに終了する。`TimeUnit` は全7単位の変換でゼロ方向に丸め、範囲外の値を `long` の上下限に収める。Java 11 以降は `Duration` からの変換も扱う。[終了処理の比較](../tests/fixtures/RuntimeShutdownProbe.java) · [単位変換の比較](../tests/fixtures/TimeUnitProbe.java)

`Externalizable`、`ObjectInput`、`ObjectOutput`、`DataInput`、`DataOutput` のインターフェイスに対応する。継承関係、検査例外、アプリケーション実装への仮想呼び出しを扱う。オブジェクトストリーム形式の実装は途上。[インターフェイスの比較](../tests/fixtures/ObjectIoInterfacesProbe.java)

`ReentrantLock` は WasmGC に所有スレッド、再入回数、待機列を持つ。公平モードの取得、割り込み、期限付き待機、待機列の照会に対応する。`Condition` は再入回数を保存してロックを解放し、通知時に待機者を取得列へ移し、ロック回復時に回数を戻す。[ロックと Condition の比較](../tests/fixtures/ReentrantLockProbe.java)

## 3. コレクションを Rust に変換する具体例

以下は追加予定の標準 API を使う試験入力である。最適化の対象は `counts` の生成箇所と、その別名を通る全操作になる。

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

ここでは正確な具象型が既知で、キーと値は常に非 null の整数であり、箱詰めされた参照は外に出ず、`put` の戻り値も使われない。ビルド時にゲスト内の Rust `HashMap<i32, i32>` を選べる。次の段階では同じキーの検索と更新を Rust の `entry` にまとめられる。整数加算には Java の桁あふれ規則を適用する。ループごとに GC 配列をリニアメモリへコピーする案と、WasmGC 側が要素を読みスカラーだけ渡す案では費用が違う。まず後者を基準に、呼び出し回数が支配的ならチャンク化やループ全体の変換を比較する。

同じ宣言でも `Object old = counts.put(k, v)` を外に返す場合は、以前に格納した値の参照が観測され得る。`keySet()` を保持して後から `put` する場合は、取得済みビューにも変更が反映される。raw 型の別名から異なる型が入る場合もある。これらは同じ Java API のまま GC 管理の基本実装を使う。型引数だけで整数表に決めるといずれも壊れる。[Java Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html) · [JLS の型変換・boxing](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html)

| Java の利用形態 | 候補表現 | 適用条件・検証点 |
|---|---|---|
| ローカルな `HashMap<Integer,Long>`、`HashSet<Integer>` | Rust `HashMap<i32,i64>`、`HashSet<i32>`。密で範囲が小さいキーは配列と在席ビット表も比較 | null キー・値、欠損と既定値、以前の値、削除、box の同一性を調べる。通常表、密な表、少数要素の線形表の切替点を測る。[Rust collections](https://doc.rust-lang.org/std/collections/index.html) |
| 文字列キーの表、任意の Java オブジェクトの表 | 固定・既知の文字列はビルド時に ID 化。一般の表は GC 配列にキー・値を格納し、ハッシュと位置はスカラーで持つ | 動的な同内容の文字列も一致させ、未知の文字列も検索できるようにする。可変オブジェクトでは対象実装の Java `hashCode/equals`、例外、null を扱う。参照を返す操作は実際に格納されたオブジェクトを返す。[Java HashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/HashMap.html) |
| `ArrayList`、`ArrayDeque`、`PriorityQueue` | 非公開の数値列なら `Vec`、`VecDeque`、ヒープ。Java 参照列なら GC 配列を利用 | `List.remove(int)` と `remove(Object)`、`subList` の共有、両端操作、null の可否、比較器の呼び出し、キューの先頭が最小となる順序を型別に試験する。 |
| `Map.of`、`List.of`、`Set.of`、`EnumMap/EnumSet`、`BitSet` | 空・単要素の専用表現、小配列、enum ordinal 索引、ビット列。固定キー集合の索引だけを事前生成 | 現行の `FixedMap` はキーを別配列にも持つ。小サイズから比較し、null、重複、変更操作の例外、enum 型、要素の可変性を保つ。引数の副作用は呼び出し位置で評価する。FixedMap |
| `Map.of`、`Map.ofEntries`、`Map.copyOf`、`Collections.singletonMap` | 空と単要素は専用表現。複数要素は WasmGC 配列にキーと値を交互に保持し、Java のハッシュと等価判定で線形探索する | ファクトリの null と重複キー検査、変更不能なエントリー、コピー後の独立性、Java 8 の singletonMap の null を比較する。直列化が残っている |
| `LinkedHashMap`、`TreeMap`、`IdentityHashMap` | 順序リスト付きの表、既知の自然順序なら Rust `BTreeMap`、GC 参照同一性で判定する表 | 挿入順とアクセス順、範囲ビュー、比較器の例外、`==` と内容同値を区別する。浮動小数キーは NaN と ±0 の Java 規則を実装する。[LinkedHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedHashMap.html) · [IdentityHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/IdentityHashMap.html) |
| `Iterator`、`Map.Entry`、`Collections` のビュー | 外へ出ない走査は添字ループ。公開ビューは元のコンテナを参照する GC オブジェクト | `Iterator.remove`、`Entry.setValue`、読み取り専用ビューとスナップショット、構造変更の検出を区別する。`HashMap` の未規定の列挙順や fail-fast のベストエフォート性も比較試験で考慮する。 |
| `LinkedList` | WasmGC の双方向リスト | 両端操作、添字指定の操作、双方向イテレーター、型付き配列へのコピー、クローン、逆順ビュー、サブリスト、spliterator を実装済み。直列化が残っている |
| `ArrayDeque` | WasmGC 参照配列の循環バッファ | Java 8・11・17・21・25 で両端操作、一括削除、イテレーター、型付き配列、クローン、spliterator を比較済み。Java 21・25 では変更を共有する逆順ビューも比較済み。直列化と逆順ビューの spliterator が残っている |
| `WeakHashMap` | WasmGC のハッシュ表と参照キュー | 回収されたキーのマッピング除去、ライブビュー、イテレーターの削除、配列変換、コールバックを実装済み。GC による除去の後もイテレーターを使える。各ビューの spliterator は走査開始時に対象を確定し、クリア済みのキーを飛ばす |
| `ConcurrentHashMap` | WasmGC のハッシュ表を共有し、拡張後もイテレーターが元の表を走査する | 単一 Java スレッドでのキー操作、値の再計算、コレクションビューを実装済み。複数スレッドでの可視性、並行更新、並列の集約処理、直列化が残っている |

Rust のハッシュアルゴリズムと走査順は Java の公開 `Map.hashCode()` や順序付き API の意味を決めない。Rust 表の内部ハッシュと Java が返す値を区別し、利用ターゲットでのハッシュ初期化、衝突時の性能、生成バイナリの再現性を確認する。Java コールバックを許す一般表では、Rust 側の排他的な借用を保持したまま任意の Java コードを呼び出さない構造にする。[Rust HashMap](https://doc.rust-lang.org/std/collections/struct.HashMap.html) · [Java Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html)

## 4. 標準ランタイムの組み込みとメモリ所有権

配布ランタイムには、Java SE の `java.*`／`javax.*` の公開 API と Jakarta Servlet API を含める。Java SE の内部処理は Rust の実装で供給し、AWT は OpenJDK のヘッドレス動作と比較する。Servlet は Wasmtime の実行ホストと WASI HTTP 0.2 を利用し、アプリから見える `jakarta.servlet.*` の型と呼び出し規約を維持する。アプリ単位の Wasm を一つの実行環境へリンクするときは、クラスローダーとデプロイメントの状態を保てる境界でランタイムコードを共有する。

SDK と一緒に配布する実装は、アプリごとに必要な部分をリンクできるようにする。Servlet の本文処理、ヘッドレス描画、Swing などの配置と、任意の Wasm を読み込む時期は第36節で扱う。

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
| UTF-8、`Charset`、`Reader/Writer` | 既知の文字セット名を専用処理に解決し、ASCII は一括コピー。長さを先に数える方式とチャンクへ直接書く方式を比較する。ストリームにはデコーダー状態を残す。 | 現行 `Utf8.encode` は最大領域への書き込み後、結果長へコピーする。不正入力の置換・報告、チャンク間で分割された文字、flush/EOF、エンコーダーごとの置換バイトを照合。Utf8 |
| 整数・浮動小数点の入出力 | `Integer/Long.toString` を逆順の固定長領域に書く。`Float/Double.toString` は OpenJDK の Schubfach を参照する Rust 関数を試し、ビルド時定数とゲストの変換で共有する。パースは基数と入力型が既知なら専用ループにする。 | 現行の有限非ゼロの浮動小数変換では `int[37]` を持つ作業オブジェクトを5個使う。±0、NaN、無限大、最小非正規数、丸め境界、指数表記、桁あふれと例外を JDK と照合。現行の変換 · [OpenJDK の DoubleToDecimal](https://github.com/openjdk/jdk25u/blob/master/src/java.base/share/classes/jdk/internal/math/DoubleToDecimal.java) |
| `Math/StrictMath`、`Arrays`、`System.arraycopy` | ビット数え、回転、整数 min/max、原始配列の fill・copy・mismatch は意味が一致する Wasm 命令へ。参照の型が証明できるコピーだけ一括化する。ソートは数値専用と参照用を用意する。 | ±0、NaN、整数最小値、丸め、`StrictMath` の精度、オブジェクトソートの安定性、重複領域、異型要素で失敗するまでのコピー済み範囲を比較。既存 arraycopy |
| `BigInteger/BigDecimal`、UUID、Base64、CRC、ZIP | 多倍長整数の limb 演算や圧縮・復号をゲスト Rust 関数にし、まとめてデータを渡す。固定基数・Base64 モード・多項式は事前に選ぶ。大きな表や圧縮器は使用アプリだけに同梱する。 | BigDecimal の scale と丸め、符号、ストリームの部分入出力、異常時の位置、ZIP の展開サイズとメモリ上限を確認。小入力でのコピー費用も測る。 |
| 正規表現、`String.split/replace`、`Formatter` | 定数パターン・書式をビルド時に解析して表を埋め込む。文字リテラル検索は直接ループにする。動的パターン、後方参照、lookaround 等は対応する Java 互換経路を選ぶ。 | `Matcher` の領域・グループ・UTF-16 の位置、末尾空要素、置換文字列の規則、locale を確認。不正な定数パターンが未実行の分岐にあるときも、例外は元の実行位置で発生する。[Java Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) |
| Unicode、照合、日時、ロケール | `Character` の分類表や大文字小文字変換表を圧縮・共有する。`Duration` や既知の日時パターンは数値演算・事前解析にする。locale・タイムゾーンが明示されるアプリでは使用データを絞る。 | Unicode・tzdb・ロケールデータの版を固定して比較。夏時間の重複と欠落、ロケール依存の大文字変換、動的に指定できる地域、既定ゾーン・現在時刻の実行時取得を扱う。 |
| `Optional`、Stream、ラムダ、拡張 for | 外に出ない optional は存在フラグと値、既知の逐次 `map/filter/sum` は一つのループにする。プリミティブ列は boxing、局所 iterator・ラムダは割り当てを省く。 | `orElse` と `orElseGet` の評価タイミング、遭遇順、短絡、例外、close ハンドラを照合。比較器・ラムダが外に出る場合や parallel stream は個別に扱う。[Java Stream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/Stream.html) · 既存ラムダ変換 |

たとえば `return "id=" + n + ":" + name;` では、実行時に届く `name` の長さはビルド時に決まらない。それでも、数値の変換回数、連結の個数、定数部分の幅は決められる。最終長の配列に桁と文字列を順に書くところまでを実装単位にすれば、UTF-16 の現行表現で連結の改善を先に測れ、その後で Latin-1 による追加の省メモリを独立に評価できる。

## 6. オブジェクト配置、GC、コンパイラ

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
| ルーティング、リソース、サービス登録 | annotation と `web.xml` から確定したルートを完全一致表、prefix 索引、拡張子表にする。JAR リソース名の索引と、バイナリ経路の `ServiceLoader` のクラスパスプロバイダー一覧をビルド時に生成する。 | マッピングの優先順位、filter 順、複数登録、リソースの検索範囲、一回ごとの独立したストリーム、provider の遅延生成を検査。初期化の副作用は実行時に保つ。[Servlet 変換](../src/wasm/http/servlet.rs) · リソース |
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
| Wasm の一時ローカルの再利用 | 現行の `temp` は呼び出すたびにローカルを追加する。最後の使用を越えた同じ Wasm 型のスロットを再利用し、大きな参照が長いメソッドに残る場合は早期クリアも比較する。 | 例外・finally・ループの戻り辺・ラムダ捕捉・モニター解放まで含めて生存区間を計算する。`Reference.reachabilityFence` を扱う経路では指定位置まで保持する。ローカル数と本体サイズを数え、GC 生存量はエンジン上で実測する。ローカル生成 · [Java Reference](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/Reference.html) |

### 設定ファイル、Servlet、コンパイラ自体への適用

| 追加候補 | 最初の実験 | 互換性と測定 |
|---|---|---|
| 同梱 `.properties` の事前解析 | 今後 `Properties.load` を提供する際、内容と読み方が確定した JAR 資源をビルド時にキー・値の列へ変換する。各ロードでは既存の `Properties` インスタンスへ元の順で適用する。読み取り専用の利用が証明できれば検索表を共有する。 | `load(InputStream)` と `load(Reader)` の文字解釈、エスケープ、継続行、重複キー、既存の値、不正入力までの部分更新を照合する。独自のストリーム・サブクラスには一般経路を使う。元のバイト列も公開される場合は索引との二重保持をサイズに計上する。[Java Properties](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html) |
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

バイナリ WAR の Wasmtime ホストは、本文のフレームを受信しながらパート境界を探す。境界を照合する末尾だけを次のフレームに持ち越す。閾値を超えると保存済みのデータをホストの一時ファイルに移し、以降のデータを順に書き込む。正常終了や解析エラーでパートの一時ファイルを解放する。総量とパートごとのサイズを検査し、同じリクエストで取得し直した `Part` は同一オブジェクトを返す。小さいパートと大きいパートを混ぜた場合のピーク RSS の計測は今後の項目。[ストリーム解析と退避](../src/runtime_cli/binary_servlet/multipart/form.rs)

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

同梱の `Integer` はクラスの初期化で参照配列を作り、−128～127 に対応するオブジェクトを256個生成する。そのため、最初の利用が `Integer.compare(a, b)` だけでも初期化費用がかかる。同じ方式の `Byte`、`Short`、`Long` は各256個、`Character` は128個で、この5クラスがすべて初期化される場合は **1,152個**になる。これはソース上のラッパー生成数で、配列やアプリ自身の割り当ては別にある。Integer · Byte · Short · Long · Character

現行の単一 Java スレッドでは、最初の範囲内 `valueOf` で表を作り、未生成のスロットにだけオブジェクトを入れる実装から始められる。ビルド時に利用する値が数個の定数に限られる場合は、値ごとの共有グローバルも候補になる。明示的な `new` は独立したオブジェクトを生成し、boxing と `valueOf` は同じキャッシュを参照する。共有 JAR では定義元クラスごとにキャッシュを一つにする。スレッド対応時には同一オブジェクトを返せる公開手順が必要になる。[JLS の boxing 規則](https://docs.oracle.com/javase/specs/jls/se25/html/jls-5.html#jls-5.1.7) · [Integer.valueOf](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Integer.html#valueOf(int))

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

同じクラスに上記のメソッドと手書きスカラー版を置き、現行の `javawc-cli compile` で単体 core にした。Binaryen の `wasm-dis` で前者にはループ内の `Pair` 用 `struct.new_default` とコンストラクタ呼び出し、後者にはそのどちらもないことを確認した。生成 Wasm を `wasm-shell` で実行すると、両方とも入力 0・1・1,000 に対して 0・1・1,000,000 を返した。一方、この成果物では**両方のメソッド入口**にトレースフレーム用 `struct.new` がある。今回確認できたのはこの一時オブジェクトの割り当てを省けること。自動変換と実ヒープ・RSS の削減量は今後の検証対象である。オブジェクト生成 · メソッド入口 · トレースフレーム

### 生成箇所ごとに選ぶ表現

| Java での利用 | 生成する表現 | 適用条件 |
|---|---|---|
| 上例の値オブジェクト、範囲を持つ短命なカーソル、長さと添字が固定の小配列 | プリミティブフィールド・要素を Wasm local またはオペランドスタック上の値に置く。更新は対応する値への代入にする。 | 同一インスタンスへの別名をすべて追えること。`q = p; q.x = 3` の後の `p.x` も同じ値を読む。ループの次の反復まで前の値が生きる場合は別の値として扱う。 |
| private な補助メソッドで作り、呼び出し元が中身だけ使う戻り値 | 呼び出し側へインライン化するか、内部シグネチャで複数のスカラーを返す。短い同期呼び出しに渡すだけなら、解析済みの callee にスカラーを渡せる。 | 呼び出しから戻ること自体は GC を要求しない。公開 export、未解析の override や native binding に渡る経路は Java 参照の ABI を維持する。 |
| 数値変換やエンコーダーの作業用 `byte[n]`・`int[n]` | 必要サイズを検査してから、インスタンス専用のリニアメモリ上の一時領域に確保する。呼び出し開始時の位置を保存し、終了時にそこまで戻す。 | 初版はプリミティブのみ。ゼロ初期化、負の長さ、サイズ積の桁あふれ、各添字の境界検査を保つ。再帰・再入では呼び出しごとの領域を分ける。正常終了・早期 return・Java 例外の全経路で、最後の `finally` による利用が済んでから領域を戻す。canonical ABI 用の既存アリーナとは所有権を分ける。[一時メモリ](../src/wasm/memory.rs) · 後始末のコード生成 |
| 通常は内部で消費し、特定の分岐でだけ外部に公開する値 | 将来の部分エスケープ解析では、公開する分岐で初めて WasmGC オブジェクトを生成し、最新のフィールド値を格納する。 | 初版では一つでも公開経路があれば通常の GC 表現を選ぶ。後の拡張では同じインスタンスの全別名を一つの実体へ結び、コンストラクタの副作用は元の位置で一度だけ実行する。 |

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
2. **寿命に合う回収方法を選ぶ。** 呼び出しやループ反復の中に寿命が入れ子で収まる配列は、開始位置まで巻き戻す。先に確保した A が後の B より早く不要になる場合、B も使い終わるまでは A の位置へ巻き戻せない。A が大きく早期再利用に価値があれば、ランタイムが個別に貸し出すブロックに置き、A の最後の利用でそのブロックだけ返す。複数のノードが相互参照しても、外部参照が残らず寿命が揃う場合は第15節の領域一括返却を使える。個別返却と一括返却は今後の比較対象である。
3. **初版は同期・非公開のプリミティブ配列から始める。** 未解析の呼び出し、static フィールド、Servlet の非同期処理などに参照が渡る箇所は GC 表現を使う。弱参照、Cleaner、finalization、`reachabilityFence`、参照同一性を観測する経路も対象から外す。再帰や再入では呼び出しごとに開始位置を保存し、並行に動く実行単位には独立した領域を用意する。サイズと容量を検査し、一時領域が足りなければ元の Java 配列の確保・失敗経路を通す。[Reference.reachabilityFence](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/Reference.html#reachabilityFence(java.lang.Object))
4. **実アプリでの採用条件を測る。** まず既知の作業配列1箇所で自動変換し、通常完了・早期 return・例外・再入・容量不足で元の結果と照合する。配列サイズと同時実行数を変え、GC の回数・停止時間、要求の p95、ピーク RSS、リニアメモリの高水位、AOT サイズを比較する。高水位には返却後も保持するページを含め、短い配列ではゼロ初期化とモジュール間の貸し出し・返却にかかる時間も数える。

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

現在の `cabi_realloc` は拡張時にアリーナの末尾に新領域を取り、旧サイズ分を `memory.copy` する。旧領域の終端が現在のカーソルに一致し、新しいアラインメントにも適合する場合は、先頭アドレスを返したまま末尾だけ伸ばせる。新しい終端の桁あふれと `memory.grow` の成功を確認してからカーソルを更新する。間に別の確保がある場合は従来の移動が必要になる。[アロケータ](../src/wasm/memory.rs) · [ランチャーからの出力](../src/wasm/launch.rs) · [Canonical ABI](https://github.com/WebAssembly/component-model/blob/main/design/mvp/CanonicalABI.md)

コンパクトソース `void main(String[] args) {}` から生成した Component の core を取り出して計測した。アラインメント8で 4 → 8 → 16 → 32 → 60 KiB と同じ領域を伸ばした結果は次のとおり。両方とも最初に書いたバイトを保持した。間に別の領域を確保してから最初の領域を90,000バイトへ拡張するケースでも、双方の内容を保持した。

| 同じ入力での結果 | 現行の生成 Wasm | 末尾拡張を加えた手書き版 |
|---|---:|---:|
| `memory.copy` で移したバイト数 | 61,440 | 0 |
| 最終の `memory.size`（1ページ64 KiB） | 2 | 1 |

この差が効くのはホストやアダプターが同一領域の拡張を実際に要求する経路である。本採用は実アプリで新規確保と再確保を区別して頻度を取り、ABI をまたぐ再入、リセット後の寿命、容量上限、失敗後の既存データを試して判断する。

### 生成した値が外へ出ても使える配置の工夫

| 対象 | 表現と適用条件 |
|---|---|
| 全書き込みの値域が分かる内部 `int[]` | 例えば要素値がすべて `x & 255` なら、初期値0を含めて8ビットで表せる。Wasm の packed 配列とゼロ拡張ロードを使うと、100万要素の論理領域は4,000,000バイトから1,000,000バイトになる。演算自体は Java の32ビットのまま行う。別名経由の代入・`arraycopy`・反射・native を含めて全書き込みを証明できることが条件。公開する場合は Java の `int[]` としての型・同一性を保てる ABI に限る。負値が入る表では符号拡張、番兵、境界値も試す。[現行の packed 配列の型定義](../src/wasm/mod.rs) |
| 生成後に公開する小さな不変オブジェクト | フィールドに引数を代入するだけの解析済みコンストラクタでは、初期値を並べて `struct.new` を発行し、`struct.new_default` とコンストラクタ内の個別ストアをまとめられる。オブジェクト1個と同一性は残る。第13節のスカラー置換を適用できない返却オブジェクトにも使える。スーパークラス初期化、引数評価、初期化子、例外、構築途中の `this` の公開・仮想呼び出し、割り当て失敗の順を確認する。初版は定義元が既知で初期化に観測可能な副作用がないクラスに限る。コンストラクタの生成 · [JLS のインスタンス生成順](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.4) |

## 19. コンパイラの一時メモリと配布 Wasm のデータ量を減らす

**Unicode エスケープの位置表。** 現行の字句解析は、エスケープの候補が一つあると、変換後のバイト位置を元のソース位置へ戻す `Vec<usize>` を作る。現行の `translate` を抜き出し、1 MiB の ASCII テキストの中央に `\u0061` が一つだけある入力で計測した。64ビット環境で表の確保容量は1,048,577要素、8,388,616バイトだった。元位置と変換後位置の差が一定の区間を記録する比較版では2区間で全位置を復元できた。改行のエスケープ、サロゲート対・単独サロゲート、通常の多バイト文字との混在でも、現行表の各要素と照合した。字句解析と位置変換 · [JLS の Unicode エスケープ](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.3)

比較版は検証のため現行表から差分を抽出した。実装時は変換しながら区間を直接出力し、通常の ASCII は範囲の加算だけで扱う。多バイト文字の途中が同じ元位置を指す規則と EOF 位置を保ち、差分が密なブロックだけ従来形式にする。判定指標はソース JAR 全体のビルド時ピーク RSS・字句解析時間・エラー位置の一致である。

**名前が違っても内容が同じリソース。** 異なる4パスに同一の16 KiBを収めたソース JAR を現行 CLI でコンパイルすると、生成 core は105,174バイトで、同じペイロードが4回現れた。ビルド時に長さとハッシュで候補を集め、バイト列の完全一致を確認して一つの passive data segment にまとめれば、この例では本文49,152バイトの重複を省ける。各パスのリソース ID とローダーの検索順は維持し、ID から格納セグメントへの対応を生成する。ストリームの位置や返却配列の変更は各 open で独立させる。空ファイル・同じ長さで内容が違うファイル・同じ内容の異なる URL も試す。49,152は本文だけの見積もりで、索引や命令を含む最終削減量は実装後に測る。[data segment の出力](../src/wasm/mod.rs) · ID からの配列生成

**実行時の文字列を、ビルド時に分かる名前集合と照合する。** 現行の文字列 `switch` は定数ごとに文字列比較を生成し、`ClassLookup.findCompiled` も組み込んだクラスごとに比較を生成する。入力文字列が実行時に来る場合でも、候補が多ければ長さと識別に使える UTF-16 コード単位で分岐し、残った候補だけ完全一致を確認できる。既にハッシュを使う構成では同じハッシュの候補だけを比較する案も計測する。少数候補、同一接頭辞が長い名前、Java ハッシュが衝突する `"Aa"` と `"BB"`、未知の名前を含める。`switch` の null・ガードの順序、クラス検索のローダーの可視性と初期化を維持し、データ表のサイズと先頭・末尾・不一致の所要時間を測る。文字列 switch · クラス名の照合

**採用順。** 単独で差分検証できる `BufferedReader` と配列元ストリームを先行させる。次に UTF-8 フォーム処理と一様な配列初期化を、既存経路との切替を設けて比較する。ABI の末尾拡張、字句解析の位置表、リソース共有は、それぞれ再確保の頻度、ソース中のエスケープ密度、配布入力の実際の重複率を測って優先付けする。今回の調査は、前節までの Java オブジェクト生成に加え、同梱ライブラリ内の短命配列・保持容量、ゲストのリニアメモリの再確保、ビルド時だけの一時表、配布物に残るバイト列までを対象とした。

## 20. ヘッドレス AWT の描画を既存ライブラリへ渡す

**最初の採用対象は、画素をホストに保持できる `TYPE_INT_ARGB_PRE` の画像同士の `AlphaComposite.SrcOver` 合成とする。** Rust ホストから Pixman を呼ぶ試作では、javawc の出力をネイティブコードに AOT コンパイルした状態でも、画素単位の Java ループより短時間で同じ画像を得られた。Java 側の `BufferedImage`・`Graphics2D` を入口とし、画像形式、合成規則、変換、クリップ、画素の所有元を確認した後、画像全体または矩形ごとにライブラリを呼ぶ。[Pixman](https://www.pixman.org/) · [Java の AlphaComposite](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/AlphaComposite.html)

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
| 矩形・画像の合成、拡縮 | 上記の Pixman を Rust ホストの合成に用いる。ゲスト内の拡縮には Rust の `fast_image_resize` のスカラー版・Wasm SIMD 版も AOT で比較する。 | 透明境界、未乗算との変換、補間の丸め、ソースと宛先の重なり。小さい矩形が多数ある負荷では、境界をまたぐ回数とコピー量も測る。[Pixman](https://www.pixman.org/) · [fast_image_resize](https://github.com/Cykooz/fast_image_resize) |
| `Graphics2D.fill/draw`、パス、ストローク | Rust の `tiny-skia` を core に同梱して CPU でラスタライズする試作を優先する。クリップや描画状態は Java 側で解決し、まとめられる連続操作は元の順序で渡す。 | winding rule、dash、join・cap、アフィン変換、アンチエイリアスとレンダリングヒント。Java の独自 `Paint`・`Composite`・`Stroke` のコールバックを観測できる場合は対応する Java 経路を通す。Skia 系と OpenJDK の画素一致は個別に判定する。[tiny-skia](https://github.com/linebender/tiny-skia) · [RenderingHints](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/java/awt/RenderingHints.html) |
| フォントとテキスト | 同じ実フォントを用意し、HarfBuzz に字形選択・位置決め、FreeType に字形のラスタライズを渡す。繰り返し描く字形のキャッシュにはバイト上限を設ける。 | 合字、結合文字、双方向テキスト、和文の代替フォント、`GlyphVector` の位置とメトリクス。書体・フォント版・サイズ・変換・ヒンティングをキャッシュキーに含め、フォールバックや Java のフォント選択はライブラリへの入力として明示する。[HarfBuzz](https://harfbuzz.github.io/what-harfbuzz-does.html) · [FreeType](https://freetype.org/) |
| ImageIO の読み書き | PNG は Rust の `png` を最初のデコーダー候補とする。読み取り領域・縮小指定、出力画像形式、コーデックの行・パス構造に応じ、必要な行を最終画素領域へ書く。 | パレット、透明色、インターレース、色プロファイル、メタデータ、部分読み・中断時の通知を比較する。明示的に選んだ ImageIO provider の挙動を保つ。デコードだけでなく、描画して書き出すまでの時間とピークメモリを測る。[image-rs/png](https://github.com/image-rs/image-png) · [ImageReadParam](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/javax/imageio/ImageReadParam.html) |

### Wasm のネイティブ AOT を配布工程に含める

1. Java ソースから core／Component を生成し、ゲスト側グラフィックライブラリをリンクしてから、配布先に合わせて Wasmtime の `precompile_module`／`precompile_component` を実行する。ホスト側の Pixman 等は対応 OS・CPU 用の Rust ホストとともに配布する。現行の Component ホストは起動時に `Component::new` を使っており、事前コンパイル成果物のロードを別途追加する。[Component ホスト](../src/runtime_cli/component_host.rs) · [Servlet ホスト](../src/runtime_cli/servlet_host.rs) · [Wasmtime の事前コンパイル](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html)
2. 成果物を元 Wasm のハッシュ、ターゲット、必要な CPU 機能、Wasmtime とエンジン設定、ランタイム ABI・ライブラリ版に対応付ける。配布元が生成・検証したネイティブ成果物をロードし、対象が合わない場合は適合する成果物を選ぶか元 Wasm から再生成する。WasmGC を使用する成果物には対応する GC 機能を設定する。[Wasmtime Engine](https://docs.wasmtime.dev/api/wasmtime/struct.Engine.html)
3. ビルド時間、配布サイズ、初回ロード、最初の1枚、定常時の p50/p95、ピーク RSS を分けて記録する。合成試作の core は16,255バイト、x86-64 向け AOT 成果物は299,664バイトだった。ここにはホスト側 Pixman の配布サイズを含まない。採用判定には描画のみ、読込 → 描画 → 書出し、各回 Java 配列を公開するケースを含め、Rust／ネイティブの画素領域もメモリ使用量に加算する。

## 21. SDK を拡張するときに適用できる追加候補

| 対象 | 追加する内部表現・処理 | 試験と適用の境界 |
|---|---|---|
| `BigDecimal` の短い十進数 | 非スケール値が収まる入力は符号付き64ビット整数と scale で処理し、演算時の桁あふれや大きな桁合わせでだけ Rust の多倍長表現へ移す。金額の合算のような処理では各加算ごとの limb 配列を省ける。 | `1.0` と `1.00` の `equals` と `compareTo` の違い、ゼロの scale、丸めモード、境界をまたぐ加減乗算、非終端の除算を JDK と照合する。[Java BigDecimal](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/math/BigDecimal.html) |
| StAX で流す XML | `XMLStreamReader` の利用が `next()`、名前・属性の比較、部分テキストの消費に限られる場合、現在のイベント・名前空間のスタック・デコーダー状態を保ち、文書全体のノードは構築せずに処理できる。 | テキストのチャンク境界、名前空間の継承、空要素、設定された coalescing、エラー位置、返却文字列の寿命を試す。アプリが保持・変更する DOM オブジェクトは独立した寿命を維持する。[XMLStreamReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/stream/XMLStreamReader.html) |
| Java オブジェクトのシリアライズ | 通常の既知クラスでは、ワイヤ形式で連続するプリミティブのデータだけを固定バッファへまとめて書く。共有・循環のためのストリーム上のハンドル表は別に保ち、`reset()` で仕様どおり忘れる。 | `writeObject`・`writeReplace` 等のフック、同一参照の反復、自己参照、reset 前後を OpenJDK と相互に読み書きする。長いストリームでハンドルを任意のタイミングで忘れると同一性が変わる。[ObjectOutputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/ObjectOutputStream.html) |
| 深く連結した未完了の `CompletableFuture` | 同梱の `finish → listener.accept → target.complete` は段ごとに呼び出しがネストする。既知の内部処理は、まだ実行すべき listener を明示的な作業列に置き、完了を反復で伝播できる。スタック深度とフレーム記録を減らす。 | 分岐した後続処理の順序、コールバックからの再入、キャンセル、`afterCompletion`、例外のラップを維持する。コールバックがスタックを観測する経路を含め、短い鎖では追加管理の費用も測る。同梱 CompletableFuture |

この時点で、現行コードの生成箇所、同梱 SDK、Component 境界、ホスト描画、AOT 配布の各段階に対し、比較元・適用条件・測定項目がそろう。次の優先順位付けには、実アプリの描画操作の内訳、画素の所有元が切り替わる回数、割り当て元ごとの保持バイトを使う。

## 22. 基本演算と標準 API を追加 JAR なしで使えるようにする

以降の優先順位は、コマンドラインアプリやサーバーが共通して使う Java の基本機能を対象とし、**配布先ではネイティブ AOT 済み Wasm をロードする**前提で決める。最初に、正しいプログラムをコンパイルできる範囲を広げる。次に、AOT に渡る前なら分かる参照の同一性、配列の実型、割り当ての寿命を使って余分な仕事を除く。以下の試作は一時ディレクトリで行った。手書きの比較版と現行コンパイラを区別して記載する。

### 素の CLI で通る最小プログラムを基準にする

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

現行の定数評価器は浮動小数点の `%` を評価するが、実行時の命令選択は整数剰余に限られる。WASI SDK 33 の libm の `fmodf`、`fmod` を呼ぶ独立 Wasm を作成し、各精度で境界値13種の全169組と疑似乱数1,024組を実行した。**float、double ともに1,193件すべてで JDK と一致**した。NaN は Java の `floatToIntBits`／`doubleToLongBits` に合わせて正規化し、ゼロの符号はビットで比較した。無限大、非正規化数、最大有限値、ゼロ除数を含む。試作で確かめたのはゲスト関数の結果で、javawc の演算子への接続はこれから行う。定数評価 · 命令選択 · [JLS §15.17.3](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.17.3)

接続時は `(f32,f32) → f32` と `(f64,f64) → f64` の内部関数を使い、ボックス化やホスト呼び出しを省く。Rust の数学ライブラリを採用するときも同じ入力を通す。単純な `x - trunc(x/y)*y` は中間の商があふれる有限入力で破綻する。AOT ビルドでも Java の NaN・符号付きゼロの規則を維持し、到達する精度だけを含む成果物の増分サイズを記録する。

## 23. 文字列、配列、呼び出しで繰り返す仕事を減らす

| 現行の処理 | 比較版で確かめた差 | 実装時に守る条件 |
|---|---|---|
| 同じ `String` への `s.equals(s)` でも長さと UTF-16 の全要素を比較する | 長さ4,096の同一インスタンス1組で `array.get_u` の実行回数が **8,192回 → 0回**。別インスタンスで内容が等しい場合は両版とも8,192回。 | 解決済みの `String.equals(Object)` で、レシーバーと引数を Java の順で一度ずつ評価し、レシーバーの null 検査後に `ref.eq` を使う。null 同士でもメソッド呼び出しは例外。異種型・長さ不一致は既存経路を使う。文字列の命令生成 |
| `s.concat("")` は返す値が `s` でも新しい文字配列を確保する | 空引数を先に判定する比較版では文字配列の生成が **1回 → 0回**。JDK と両版で返却値が `s` と同一であることを確認。 | null のレシーバーと引数、引数式の副作用を保つ。非定数の `s + ""` には文字列連結式固有の同一性規則がある。別の候補として `new String(s)` は新しいラッパーの同一性を保ち、不変と証明した内部配列だけを共有する。`new String(char[])` は入力の事後変更から隔離する。[String](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) · [JLS §15.18.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1) |
| `System.arraycopy` は参照配列の実行時タグが異なると全要素を順に型検査する | 実型が `Child[] → Parent[]` の組にガードを加えた生成 Wasm では、4,096要素で個別の検査付きストア呼び出しが **4,096回 → 0回**。一括 `array.copy` で全要素をコピーする。逆向きで2要素目が不適合な例では、両版とも1要素目を残して例外。 | 実際のコピー元の要素型から先の要素型への代入可能性を証明する。宣言上は `Object[]` でも実体は `Child[]` の場合がある。プリミティブ配列の組み合わせ、長さ0、境界、重なり、null、多次元配列を含め、検査順と失敗前の書き込みを維持する。実装 · [System.arraycopy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#arraycopy(java.lang.Object,int,java.lang.Object,int,int)) |
| `return a[i]++` は1回の読み書きに、Wasm 上で null 検査・配列長取得・添字比較を各2か所生成する | 同じ配列参照と添字を保存し、読み出し時の成功を直後の書き戻しに利用する候補。評価順を観測するテストでは、null と長さ0の配列に対し、単純代入 `a[1]=rhs()` では RHS が各1回、複合代入 `a[1]+=rhs()` では各0回。JDK と現行 Wasm で一致。 | 同じチェック済みの配列・添字だけに証明を付ける。参照配列へのストアの型検査は別途必要。RHS が配列の別名を書き換えても、以前に読み取った左辺の値と配列参照を使い、他の例外や副作用を移動しない。式の命令生成 · [JLS §15.26](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26) |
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

## 27. javawc でアノテーション処理と Java・Spring のプロキシ生成を行う

### OpenJDK を参照した Rust の `java.compiler`

Java ソースのコンパイルとビルド時のアノテーション処理は、アプリケーションを配備用 JAR・WAR にまとめる段階で行う。`javawc-cli compile` は、その段階で作成されたバイナリアーカイブを Wasm に変換する。実行中のアプリケーションが `java.compiler` を呼ぶ場合は、組み込みの Rust コンパイラがソースから JVM クラスファイルを生成する。

`javax.lang.model.SourceVersion`、`ElementKind`、`TypeKind`、`Diagnostic.Kind` と `Completions` を Rust ランタイムで実装した。Java 11 以降では、これらのクラスを `java.compiler` モジュールに所属させる。組み込みのコンパイラには、互換性のため Java から `com.sun.tools.javac.api.JavacTool` として見える型を割り当てる。字句解析、構文解析、型解決、クラスファイル生成は Rust のコードが担う。`third_party/openjdk` と `third_party/tomcat` は参照資料として扱い、Cargo のパッケージ対象から除外する。ビルドとコンパイラ API の実行はこれらのディレクトリや JDK のインストールから独立している。[Rust のコンパイラ](../src/java/compiler.rs) · [Java compiler モジュール](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/module-summary.html)

`JavaCompiler.run` と `getTask` は `-parameters` を受け付ける。クラスファイルの `MethodParameters` 属性に仮引数名と修飾子を記録する。内部クラスと列挙型のコンストラクター、ブリッジメソッドの暗黙・合成引数も含む。レコードの正規コンストラクターの仮引数名は既定で記録する。Java 21・25 のコンパイラでは、名前の出力を指定しない場合も暗黙・合成引数のフラグを記録する。Wasmtime 上で実行した両 API の出力を、Java 8・11・17・21・25 の OpenJDK と比較した。[クラスファイル生成](../src/java/compiler/emit.rs) · [JVM MethodParameters 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.24)

`ToolProvider.getSystemJavaCompiler().run(...)` から Rust のクラスファイル生成器を実行できる。WASI の事前オープンを通して UTF-8 ソースとクラスパスの依存 JAR を読み、`-d` の出力先またはソースと同じディレクトリに `.class` を生成する。Java 11 以降では `--release` で対象を選べる。[コンパイラの実行エントリーポイント](../src/runtime_cli/archive/compiler.rs)

Java 25 の `run` と `getTask` はコンパクトソースをコンパイルできる。ファイル名から暗黙クラスの名前を決め、既定コンストラクター、フィールド、メンバークラスを出力する。`java.base` の暗黙インポートと起動可能な `main` の検査を行う。ファイルとメモリ上のソースから生成したクラスを OpenJDK と Wasmtime の双方で実行した。[Rust のクラスファイル生成](../src/java/compiler/emit.rs) · [OpenJDK の Check](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Check.java) · [JLS の暗黙クラス](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.8)

`run` と `getTask` は、対象リリースの Rust ランタイムと同じ宣言を使って、登録済みの標準型の継承関係、フィールド、メソッド、コンストラクターを解決する。Java 11 以降では標準モジュールの可読性と `exports` も反映する。`String[]`、`StringBuilder`、`System.out` を含む同じソースを Java 8・11・17・21・25 で比較した。ジェネリック型の完全なシグネチャと標準 API の網羅は実装途上。[ランタイムの型とメンバー宣言](../src/wasm/bytecode/declarations.rs) · [JLS のパッケージとモジュール](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html)

`getTask` は `call()` で Java ファイルオブジェクトのソースを読み、生成したクラスを WASI の出力先またはカスタムファイルマネージャーの出力ストリームに渡す。診断は `DiagnosticListener` または `Writer` に渡し、ソース範囲があるエラーでは元のファイルオブジェクトと UTF-16 の位置を保持する。カスタムファイルマネージャーからの依存型の検索とアノテーション処理は実装途上。[コンパイルタスク](../src/wasm/bytecode/compiler/task.rs)

`getStandardFileManager` は、WASI で事前オープンしたディレクトリ上のファイルを、ファイル名、`File`、`Path` から Java ファイルオブジェクトとして扱う。指定された文字コードでソースを読み、`CLASS_PATH` の JAR とクラスファイルディレクトリを依存型の解決に使う。クラスファイルは指定した `CLASS_OUTPUT` またはファイルソースと同じディレクトリに生成する。設定済みの場所ではパッケージと種別による列挙、検索パス順でのクラス・ソース・リソースの取得、JAR のメンバーの読み出しを扱う。マルチリリース JAR を初めて開く際はタスクの対象リリースを反映し、開いたビューは同じファイルマネージャーで再利用する。ZIP 内を表す `Path` と追加のファイルシステムプロバイダーは実装途上。[標準ファイルマネージャー](../src/wasm/bytecode/compiler/manager.rs) · [入力検索](../src/runtime_cli/archive/compiler/file_manager.rs)

Java 11 以降では、設定したモジュールパスからモジュール JAR、自動モジュール、展開済みモジュールの配置先を取得できる。モジュールソースパス上の `module-info.java` からもモジュール名を読み、取得した配置先をクラスやリソースの検索とモジュール別の出力に使える。`SYSTEM_MODULES` は対象リリースのモジュールを列挙し、各モジュールの記述子と登録済みランタイム型を `jrt:` の仮想クラスファイルとして返す。クラスファイルの内容は Rust 側の宣言から生成する。JRT の `Path` とファイルシステムプロバイダーは実装途上。[モジュールの探索](../src/runtime_cli/archive/compiler/modules.rs) · [仮想クラスファイル](../src/java/compiler/platform.rs)

Java 11 以降の Rust コンパイラは、単一の名前付きモジュールの `module-info.java` とソースを同じタスクでコンパイルできる。モジュール記述子には依存、公開、開放、サービス利用、サービス提供を出力する。ネストしたサービスプロバイダーはバイナリ名で記録する。公開静的な `provider()` があれば戻り値の型を、コンストラクターを使う場合は公開引数なしコンストラクターと生成可能性を検査する。`--module-path` または標準ファイルマネージャーの `MODULE_PATH` からモジュール JAR、自動モジュール、展開済みモジュールの依存を解決する。複数のソースモジュールの同時コンパイルと標準ライブラリの完全な型情報は実装途上。[モジュール記述子の生成](../src/java/compiler/emit/module_class.rs) · [OpenJDK の Modules](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Modules.java#L1007-L1063)

`JavaCompiler.run` と `getTask` は、`package-info.java` と `module-info.java` に付けた注釈の対象と保持ポリシーを判定する。クラスファイルには保持ポリシーに応じた属性を出力し、繰り返し可能な注釈は指定のコンテナにまとめる。`package-info.java` にソース保持の注釈だけがある場合も、既定の OpenJDK と同様に記述子を生成する。[宣言注釈の型検査](../src/java/compiler/emit/annotations.rs) · [OpenJDK の Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

Wasmtime 上では、`Class.getPackage()` で同じランタイムパッケージの `Package` を共有し、選択された `package-info.class` の宣言注釈を取得できる。名前付きアーカイブモジュールの `Module` は `module-info.class` の宣言注釈を返す。どちらも `AnnotatedElement` を実装し、繰り返し可能な注釈を展開する。システムモジュールの注釈は実装途上。[宣言注釈のリンク](../src/wasm/bytecode/annotation/declarations.rs)

`ClassLoader.definePackage` はローダーごとにパッケージを定義する。`getDefinedPackage` と `getDefinedPackages` はそのローダーに定義したパッケージを取得し、`getPackage` と `getPackages` は親ローダーも検索する。`defineClass` で読み込んだクラスの `Class.getPackage()` も同じ `Package` を共有する。Java 11 以降では `defineClass` が未定義のパッケージも登録する。アーカイブのコンパイル時に、`Package.getPackage` と `getPackages` を Java の呼び出し元を定義したローダーに結び付ける。リフレクションとメソッド参照でも同じ検索を使う。動的に読み込んだパッケージの注釈は実装途上。[ClassLoader のパッケージ管理](../src/wasm/bytecode/resource/packages.rs)

Java 11 以降の `Class.getPackageName()` はクラスミラーが保持する intern 済みの名前を返す。配列は要素型と同じ名前を持ち、プリミティブ型と `void` には `java.lang`、無名パッケージには空文字列を使う。`defineClass` で作成するクラスミラーと動的な配列ミラーも同じフィールドを使う。[Class.getPackageName](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getPackageName())

無名モジュールの `Package` は、定義元 JAR のマニフェストにある仕様・実装情報と封印情報を公開する。パッケージ別の属性を個別に優先し、`isCompatibleWith` は仕様バージョンをピリオドで区切った整数として比較する。内包 JAR 間でパッケージが分かれる場合は、最初にクラスを取得または初期化した定義元の情報を保持し、封印に反する定義元の使用には `SecurityException` を投げる。名前付きアーカイブモジュールの封印にはモジュールの URL を用いる。[Package の実装](../src/wasm/bytecode/language/package.rs) · [JAR のパッケージ封印](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#package-sealing)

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

`Executable.getParameters()` はアーカイブ内のメソッドとコンストラクター、および `ClassLoader.defineClass` が扱うプリミティブ型の静的メソッドから引数情報を取得する。`MethodParameters` が保持する名前とフラグ、および JVM 記述子の型を使う。名前がない引数は `argN` で表し、配列は呼び出しごとに複製する。不正な引数情報は照会時に `MalformedParametersException` として報告する。Java 21・25 では `Parameter.accessFlags()` も使える。[引数のリフレクション](../src/wasm/bytecode/reflection/parameters.rs) · [Java の Parameter API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Parameter.html)

アーカイブ内のメソッドとコンストラクターは、実行時保持の引数アノテーションを `Executable.getParameterAnnotations()` と `Parameter` の照会メソッドから取得できる。指定値、既定値、ネストしたアノテーション、配列値のコピー、繰り返し可能なアノテーションの型による検索に対応する。内部クラスと列挙型の暗黙引数は選択した Java リリースに合わせる。実行時に定義したクラスの引数アノテーションは実装途上。[引数アノテーション](../src/wasm/bytecode/reflection/parameter_annotations.rs) · [Java の Executable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getParameterAnnotations())

リンクしたクラスファイルの `Signature` 属性から、クラス、フィールド、メソッド、コンストラクター、引数、レコードコンポーネントのジェネリック型を取得できる。パラメーター化された所有型、ワイルドカード、ジェネリック配列、型変数の宣言元と境界型を保持する。ローカルクラスと匿名クラスの型変数は `EnclosingMethod` を使って解決する。署名に含まれる未解決の型と不正な署名は照会時に Java 例外を返す。組み込み API のジェネリック署名と実行時に定義したクラスのジェネリック型は実装途上。[ジェネリック型のリフレクション](../src/wasm/bytecode/reflection/generic.rs) · [JVM の Signature 属性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.9.1)

アーカイブ内のクラス、メソッド、コンストラクター、フィールド、レコードコンポーネントは実行時保持の宣言アノテーションを `AnnotatedElement` 経由で取得できる。クラスでは `@Inherited` をスーパークラスから継承する。型による検索は繰り返しアノテーションを展開し、継承対象の型は現在のクラスに該当する宣言がないときに親を検索する。`Method.getDefaultValue()` はボックス化したプリミティブ、クラスリテラル、ネストしたアノテーション、配列などを返す。実行時クラス定義での宣言アノテーション取得は実装途上。[宣言アノテーション](../src/wasm/bytecode/annotation/declarations.rs) · [Java の AnnotatedElement API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

アーカイブ内の `RuntimeVisibleTypeAnnotations` を読み取り、親型、フィールド、戻り型、レシーバー型、引数、例外型、レコードコンポーネント、型変数の境界を `AnnotatedType` として取得できる。配列の各次元、ネストした型、型引数、ワイルドカードの境界を区別する。インスタンスメソッドと内部クラスのコンストラクターのレシーバー型は、外側と内側の型変数をそれぞれの宣言に結び付ける。`TypeVariable` でクラス、メソッド、コンストラクターの型パラメーター宣言のアノテーションを取得でき、型による検索は繰り返しアノテーションを展開する。[型使用アノテーションのリフレクション](../src/wasm/bytecode/reflection/generic/plan/annotated.rs) · [Java の Executable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getAnnotatedReceiverType()) · [Java の TypeVariable API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/TypeVariable.html) · [JVMS の型使用アノテーション](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20)

Java 17・21・25 の `AnnotatedType.equals()` と `hashCode()` は、元の型とアノテーションの順序、所有型、配列の要素型、型引数と境界のアノテーションを使う。`toString()` は配列の各次元と型引数の位置にアノテーションを表示する。Java 8・11 の注釈付き型は、そのリリースのオブジェクト同一性に基づいて比較と文字列化を行う。アノテーション自体の文字列化では、明示値と既定値、配列、ネストしたアノテーション、クラスリテラルをリリース別に整形する。既定値の要素名がハッシュ衝突する場合、表示順が OpenJDK と異なることがある。[注釈付き型の値操作](../src/wasm/bytecode/reflection/generic/types/annotated.rs) · [アノテーションの文字列化](../src/wasm/bytecode/annotation/instances/text.rs) · [Java の Annotation API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/annotation/Annotation.html#toString())

`ClassLoader.defineClass` はクラスを登録する前に、定義元ローダーで直接のスーパークラスとインターフェースを解決する。型の種類、パッケージのアクセス権、`final` スーパークラスと封印型の許可一覧を検査する。Java 8・11 の `VerifyError` と Java 17・21・25 の `IncompatibleClassChangeError` を含め、同じクラスファイルで失敗時の例外を OpenJDK と比較した。同じ定義元ローダーとスレッドで型の解決が循環すると `ClassCircularityError` が発生する。解決に失敗した型は修正後に再定義できる。継承した `final` メソッドの上書きの検査は実装途上。[クラス定義](../src/wasm/bytecode/resource/defined.rs) · [JVMS のクラス定義](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3.5)

OpenJDK 8 のソースアーカイブと、11・17・21・25 の `java.se` の標準モジュールを構文解析した。Java 25 の `javac` のパーサーパッケージも対象に含め、合計55,747ソースファイルが通過した。

Java 25 の `java.lang.IO` を Rust ランタイムに組み込んだ。`readln` は初回呼び出し時の `System.in` と `stdin.encoding` を使い、増分デコードしながら行末と EOF を処理する。プロンプトの即時出力、CRLF、分割されたマルチバイト文字、不正な入力の置換、`IOError` の原因例外と再読み取りを OpenJDK と照合した。[Java 25 の IO](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/IO.html)

`System.setOut` と `System.setErr` は任意の Java の `OutputStream` を包んだ `PrintStream` を受け付ける。文字コード指定、文字とバイトの書き込み、自動フラッシュ、I/O 失敗の記録、例外トレースの出力先切り替えを扱う。Java 8・11 と 17 以降では、改行に伴う書き込みとクローズ時のフラッシュのタイミングを切り替える。[PrintStream の実装](../src/wasm/bytecode/print_stream.rs) · [Java の PrintStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/PrintStream.html)

`PrintStream` の `String`・`File` コンストラクターは、指定された文字コードを検証してから WASI の `FileOutputStream` を開く。従来のファイル API に合わせて作成・切り詰め・追記を行い、開けない場合は `FileNotFoundException` を返す。`printf`、`format`、`append` は同じストリームへ順に書き込むため、変換エラー以前に出力された部分が保持される。[WASI ファイル出力](../src/runtime_cli/archive/filesystem/output.rs) · [Java の FileOutputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/FileOutputStream.html)

`Formatter` の `%s` はゲストの `Formattable.formatTo` を呼び出す。コールバックには出力先とロケールを持つ `Formatter` を渡し、再帰的な書式化と `out()` への追記を許す。出力先で発生した `IOException` は `ioException()` に保存する。出力先・ロケールの同一性、相対引数指定のフラグ、書式化途中の部分出力を Java 8・11・17・21・25 で比較した。日時変換は実装途上。[Formatter の実装](../src/wasm/bytecode/formatter.rs) · [Java の Formatter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formatter.html)

Java 21・25 の `jdk.internal.opt.CommandLine` は Rust ランタイムで処理する。環境変数の引数、引用符、WASI の事前オープンディレクトリ内の `@file`、Java の `Reader` と `InputStream` の遅延読み取りを OpenJDK と照合した。[javac の環境変数と引数ファイル](https://docs.oracle.com/en/java/javase/25/docs/specs/man/javac.html#environment-variables)

既定ファイルシステムと `Path` の同一性、サービス登録されたプロバイダー、ファイル URI の往復、glob/regex の照合を Java 8・11・17・21・25 で比較した。ZIP・JRT プロバイダー、NIO 属性ビュー、監視サービス、Java の正規表現全体への対応が残っている。[FileSystems](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileSystems.html)

`IdentityHashMap` の参照比較、反復、ビュー、クローンと、マップを使った Set の動作を Java 8・11・17・21・25 の OpenJDK と照合した。Java 21・25 では `newSequencedSetFromMap()` の順序と両端の操作も照合した。[IdentityHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/IdentityHashMap.html) · [Collections](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Collections.html)

`Hashtable` の同期付きマップ操作と `Properties` の既定値、テキスト読み書き、読み取り失敗前に登録した値の保持を Java 8・11・17・21・25 で照合した。参照型の `Optional` にフィルター、連鎖、遅延評価を追加した。`Properties` の XML 読み書きは fastxml で処理し、同じ5バージョンで DTD 検証とストリーム操作を照合した。オブジェクト直列化は実装途上。[Hashtable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Hashtable.html) · [Properties](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html)

型パターンと enum の `switch` は Javac が生成するブートストラップを WasmGC の型検査と分岐に変換する。ガード失敗後の再試行を Java 17 のプレビュー版と Java 21・25 で照合し、Java 21・25 ではレコード分解と `MatchException` も照合した。[SwitchBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/runtime/SwitchBootstraps.html)

Java 25 のプレビューを有効にすると、プリミティブセレクターの `typeSwitch`、ブートストラップのプリミティブ型・真偽値ラベル、および `instanceof` が使う厳密な数値変換を Wasm に下げる。符号付きゼロ、NaN、無限大、整数への変換境界、ガード失敗後の再試行を OpenJDK と比較した。[プリミティブパターンの変換](../src/wasm/bytecode/switch.rs) · [比較用フィクスチャ](../tests/fixtures/PrimitiveSwitchProbe.java)

`ldc`、`ldc_w`、`ldc2_w` は `ConstantBootstraps` の null、プリミティブ型、enum、static final フィールド、明示的なキャストに対応する。static メソッド、コンストラクター、仮想・インターフェースメソッドを動的定数から呼べる。`REF_invokeSpecial` はクラスファイルの参照元を基準に親クラス、直接の親インターフェース、private メソッドを解決する。読み取り・書き込み用フィールドハンドルも呼び出せる。static フィールドにアクセスする前に宣言元クラスを初期化する。可変引数のハンドルは末尾の引数を型付き配列に集め、固定引数の配列パラメーターでは元の参照を渡す。定数プールの各エントリーで結果やブートストラップ失敗を保持する。失敗を再送出する場合、Java 11 は原因例外を省き、Java 17 以降は保持する。アーカイブに含まれる static メソッドとコンストラクターを動的定数のブートストラップとして実行できる。参照元の `Lookup`、定数名と型、対応するリテラルや入れ子の引数を渡す。`CONSTANT_MethodType` は直接読み込め、ブートストラップの引数にも渡せる。`methodType()`・`genericMethodType()` による実行時の生成と、戻り値型・引数列の変更にも対応する。`erase()`・`generic()`・`wrap()`・`unwrap()` も同じ署名のキャッシュを使用する。`fromMethodDescriptorString()` は指定されたクラスローダーで型を解決し、型を初期化せず署名を作る。定数とファクトリは、戻り値型と引数型の Java クラス同一性をキーとして、同じ署名のオブジェクトを共有する。キャッシュは Wasm インスタンスの生存期間中に署名を保持する。`Lookup` による実行時メンバー検索、`MethodHandle` の引数、カスタム `invokedynamic` は実装途上。[動的定数の変換](../src/wasm/bytecode/constant_dynamic.rs) · [比較用フィクスチャ](../tests/fixtures/DynamicConstantProbe.java) · [キャストとハンドルの比較](../tests/fixtures/DynamicConstantExtensionProbe.java) · [可変引数の比較](../tests/fixtures/DynamicConstantVarargsProbe.java) · [フィールドハンドルの比較](../tests/fixtures/DynamicConstantFieldProbe.java) · [特殊呼び出しの比較](../tests/fixtures/DynamicConstantSpecialProbe.java) · [アプリケーションのブートストラップの比較](../tests/fixtures/ApplicationBootstrapProbe.java) · [MethodType 定数の比較](../tests/fixtures/MethodTypeConstantProbe.java) · [MethodType ファクトリの比較](../tests/fixtures/MethodTypeFactoryProbe.java) · [MethodType 署名変換の比較](../tests/fixtures/MethodTypeTransformProbe.java) · [MethodType ディスクリプターの比較](../tests/fixtures/MethodTypeDescriptorProbe.java)

`LongStream` は配列、範囲、反復、生成器と `OptionalLong.stream()` を同じ逐次パイプラインにつなぐ。要素は WasmGC 上で `long` として保持し、`mapToLong`、`mapToObj`、`boxed` で参照ストリームと接続する。短絡や例外で `flatMap` の内側のストリームを閉じる。`average()` と `summaryStatistics()` は Java と同じ 64 ビット加算で合計を求め、空の入力も区別する。既知の長さを使う `count()` と、`skip`・`limit` を含む経路でコールバックが実行される条件を対象 JDK と照合する。[逐次パイプライン](../src/wasm/bytecode/streams/long.rs) · [Java LongStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/LongStream.html)

`Spliterator.OfLong` は配列と範囲を分割する。要素数が `Long.MAX_VALUE` を超える範囲では複数の範囲を連結して、順序を保ちながら分割できる。`StreamSupport.longStream` は spliterator を直接受け取る形式と supplier から遅延取得する形式を扱う。`LongStream.concat()` のクローズは各入力を先頭から順に閉じ、後続の例外を抑制例外に残す。並列実行、中間パイプラインの分割、他のプリミティブ型との変換は実装途上。[分割と連結](../src/wasm/bytecode/streams/long_split.rs)

`LongStream.builder()` は追加順を保持し、`build()` 後の再構築と追加を拒否する。Java 17 以降の対象では `mapMulti()` がボックス化せずに要素を展開する。直後の `forEach`、検索、条件判定には mapper の内側から値を渡し、短絡時は現在の mapper の終了後に上流の走査を止める。他の経路は mapper の呼び出し単位で出力を蓄えるため、下流コールバックの実行時点は OpenJDK の逐次処理と異なる場合がある。[mapMulti の処理](../src/wasm/bytecode/streams/long/multi.rs)

`Collectors.groupingBy` のグループ結合と仕上げ、`Comparator.comparing` の比較キーの評価順、NaN と無限大の判定、浮動小数点のビット変換とハッシュセットの操作を Java 8・11・17・21・25 の OpenJDK と照合した。[Collectors](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/Collectors.html)

`Arrays.copyOf` と `copyOfRange` は、プリミティブ配列と参照配列を元の実行時型または指定型でコピーする。`fill`、`equals`、`hashCode` と入れ子の比較・ハッシュも Java 8・11・17・21・25 で照合した。`String.contentEquals` は `StringBuffer` のモニターを保持して比較し、ユーザー定義の `CharSequence` では `length()` と `charAt()` を使用する。[Arrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html)

標準アノテーション型と対象バージョンの `ElementType` に加え、`Class.isAnnotationPresent(Class)` はクラスの実行時宣言アノテーションと `@Inherited` による継承を扱う。繰り返しアノテーションのコンテナ、型使用アノテーション、初期化を伴わない参照を Java 8・11・17・21・25 で照合した。バイト配列から定義したクラスについて、同じ名前で定義ローダーの異なるアノテーションの区別と、インターフェースへの代入可能性を Java 8・25 で照合した。反射によるアノテーションインスタンスの取得とプロキシ生成は実装途上。[AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

`BitSet` は WasmGC の `long[]` にビットを詰めて格納する。範囲操作、前後方向の検索、論理演算、クローン、配列と `ByteBuffer` の変換に対応する。`LongBuffer`、プリミティブストリーム、直列化は実装途上。[BitSet の実装](../src/wasm/bytecode/collections/bit_set.rs)

バイト配列から定義したクラスを `Class.forName` で初期化し、例外と再初期化時のエラーを OpenJDK 25 と照合した。ヒープ、読み取り専用、直接 `ByteBuffer` からの定義と、定義後のバッファ位置も照合した。

`Pattern`、`Matcher`、`String` の正規表現操作、NIO の `PathMatcher` は Rust の同じエンジンを使う。キャプチャ、先読み・後読み、後方参照、量指定子、領域、UTF-16 の検索位置、置換、分割を Java 8・11・17・21・25 で照合した。正準等価、Unicode プロパティの一部、ストリーム API、関数による置換、SNI の正規表現エンジン統合が残っている。[Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html) · [Matcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html)

`-ea`、`-da`、`-esa`、`-dsa` は JAR・WAR と生成済み Wasm に実行時に適用する。クラス、最も具体的なパッケージ、定義ローダー既定値の優先順位と、初期化済みクラスにおける `assert` の固定を Java 8・11・17・21・25 で照合した。Spring Boot レイアウトでは Java 11・17・21・25 でシステムローダーとアプリケーションローダーの設定が独立することを確認した。[アサーションの起動オプション](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html#standard-options-for-java)

`BreakIterator` の文字・単語・改行・文の境界は、対象 JDK から抽出した境界表とタイ語辞書を使って Rust で計算する。Java 21・25 の書記素クラスタ、`StringCharacterIterator`、サブレンジの UTF-16 位置、双方向走査を Java 8・11・17・21・25 で比較した。外部の `BreakIteratorProvider`、走査中に差し替えられた入力、終端インデックスを受け付けないイテレーターへの互換処理が残っている。[BreakIterator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/BreakIterator.html)

`MessageFormat` は Rust で UTF-16 のパターンを解析し、数値や `choice` の処理を行う。Java オブジェクトの文字列化は Wasm 内で仮想呼び出しする。数値の記号と既定書式は対象 JDK から抽出したデータを使う。日時・リスト・コンパクト数値の書式、サブフォーマッターの直接操作、属性付きイテレーターが残っている。[MessageFormat](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/MessageFormat.html)

`getBundle` の名前・ロケール指定は、呼び出し元のアーカイブを検索する。アーカイブのクラス形式と `.properties` 形式の検索、親へのフォールバック、キャッシュ、構築失敗時の例外を Java 8・11・17・21・25 で照合した。ローダーやモジュールを明示するオーバーロード、カスタム `Control`、キャッシュのソフト参照、並行初期化が残っている。[ResourceBundle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ResourceBundle.html)

### `Proxy.newProxyInstance` のプロキシ型を事前生成する

プロキシ型、`Method` のメタデータ、呼び出しをハンドラへ渡すメソッドは、javawc がインターフェースの宣言から直接生成する。JDK 未導入の受け入れ試験では、登録したインターフェースを通した呼び出しがハンドラに届き、その戻り値が呼び出し元に返ることを確認する。

1. **✅ 完了** 到達したクラスファイルの `new Class<?>[] { A.class, B.class }` に相当する初期化から、インターフェースの順序を収集する。実行時に組み立てる列は、`META-INF/native-image/` 配下の `proxy-config.json` または `reachability-metadata.json` の `reflection[].type.proxy` で登録できる。条件付きの登録も事前生成の候補に含める。Java 25 の OpenJDK と、リテラルで列を作る場合と、別メソッドで配列を組み立てて両形式のメタデータから列を登録する場合を照合した。[型生成](../src/wasm/bytecode/proxy.rs) · [GraalVM のメタデータ](https://www.graalvm.org/latest/reference-manual/native-image/metadata/#reflection)
2. **ハンドラを実行時に渡す。** `Proxy.newProxyInstance(loader, interfaces, handler)` はファクトリを引き、呼び出すたびに渡されたハンドラを持つインスタンスを返す。各メソッドは `handler.invoke(proxy, method, args)` に転送する。`Method` と対象実装を呼ぶ `Method.invoke` のアダプターは §26 の方針で生成する。登録にない有効な列が実行時に届いた場合は、必要な登録が分かるようインターフェース名を順に報告する。[InvocationHandler](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/InvocationHandler.html) · 既存の仮想呼び出し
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

### UTF-8 配列を作らずにパスの上限を判定する

同梱の `UnixFileRuntime.validate` は、UTF-16 単位の長さが上限内なら `Utf8.encode(path).length > capacity` を調べ、最後に NUL を探す。エンコードしたバイトは一つも読み出さない。この箇所は全プログラム解析の完成を待たず、同梱ライブラリ内で改善できる。パスの検証 · UTF-8 エンコーダー

比較版は文字列を一度たどり、文字ごとの符号化幅を残りバイト数から引く。最初の UTF-16 長の検査を保ち、有効なサロゲートペアは4バイト、孤立サロゲートは同梱版の置換文字 U+FFFD の3バイトとして数える。NUL を見つけた事実も保持し、上限超過が決まればそこで「長すぎる」と判定する。最後まで収まった場合だけ NUL エラーを返す。例えば NUL で始まり、その後の文字で上限を超える入力でも、現行のエラー順序を保てる。`WasiFilePaths.stage` は NUL を先に検査し、有効なときはバイト自体も転送するため、両者の呼び出し規約は区別する。転送先での使用

| 1回のパス検証 | 元の条件式 | バイト数の上限と NUL だけを調べる版 |
|---|---:|---:|
| ASCII 16,384文字で生成した UTF-8 用 `byte[]` | 2個、計65,536 B | 0個、0 B |
| 同じ入力のネイティブ AOT 後の時間 | 263–271 µs | 78–82 µs |
| ASCII 16文字のネイティブ AOT 後の時間 | 22–26 µs | 7–11 µs |

試作は同梱のエンコーダーと現行の検証式を使い、比較用に上限を引数化した。ASCII、UTF-8 の幅の境界、サロゲートペア・孤立サロゲート、NUL と上限超過の併発、null を含む13入力を15通りの上限で照合した。JDK 25.0.2 の UTF-8 エンコーダーには同じ置換バイト列を指定し、**195組すべてで現行式と比較版の成功・エラーの種類が一致**した。配列容量は生成 Wasm の `byte[]` 確保時に計数した論理ペイロード。時間は別の計数なし core を Binaryen 130 の `-O2`、Wasmtime 51 の Cranelift `Speed` で x86-64 向けに AOT し、3回予熱後7回の中央値を呼び順を入れ替えて2回測った範囲。ファイルを開く処理は含まない。[CharsetEncoder の置換規則](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/charset/CharsetEncoder.html)

### 破棄するまで長さしか観測されないバッファは、書き込み件数だけを持つ

同梱の `ByteArrayBuffer` は1,024バイトから始まり、満杯なら倍の配列にコピーする。対象は次のような呼び出し元である。ByteArrayBuffer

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

自動化では、全ての正常・例外経路で、対象バイトを読むより先に破棄するかを調べる。別名からの読み取り、catch／finally 内のスナップショット、コールバック、flush による転送があれば、その経路で必要な内容を保持する。例えば現行の Servlet は `toByteArray()` の結果を送信キューに入れてから `clear()` することがある。この区間は内容が公開される。初版はサイズ上限と確保失敗の扱いを §13 と同じ条件で確認できる、内部のプリミティブバッファに限る。Servlet の送信キュー

### 整列結果の先頭しか使わない場合は最小値を直接求める

`int[] t = a.clone(); Arrays.sort(t); return t[0];` では、コピーを公開せず、観測する要素は先頭だけである。呼び出し元までこの条件を証明できれば、`a[0]` を初期値にして整数最小値を1回の走査で求められる。入力長に比例する作業配列が消え、比較回数は空でない配列でちょうど `n - 1` 回になる。初期値を `a[0]` にすることで、空配列と null の例外も区別できる。[Arrays.sort](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html#sort(int%5B%5D))

OpenJDK 上の clone＋sort と単走査版を、null、空、整数の両端、重複を含む1,027入力で突き合わせた。検証した値・例外の集約値は javawc の単走査版を AOT した結果とも一致した。素の CLI は今回の `Arrays.sort(int[])` 呼び出しを名前解決できず、両版の AOT 速度比較は未実施。標準 API の対応後に、このパターンを採用候補にする。書き換えを観測する別名、別スレッドからの入力変更、ユーザー比較器の副作用があり得る場合は汎用版を保つ。浮動小数点の NaN・符号付きゼロや、同順位で区別可能なオブジェクトも別の証明が必要になる。

**着手順はパス検証、内部バッファ、整列の順とする。** パス検証は現在の SDK の一箇所で完結する。コンパイラ側では、戻り値について「内容」「長さ」「上限との比較」のどれが必要かを利用箇所から呼び先へ伝える。同じ呼び先に複数の使い方があれば、条件のそろった内部呼び出しだけを専用化する。各変換について、公開される結果に加え、取り除く計算が伴っていた例外・副作用とその順序を検査する。呼び出しの命令生成 · [JLS §15.7](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.7)

## 29. 型判定とリフレクションの検索表を最終リンク時に作る

アーカイブのリンク時にクラスリテラルや検索名の文字列リテラルを追跡し、リフレクションの呼び出しから実際に候補となる宣言だけを登録する。公開メンバーの検索には親クラスとインターフェースを含め、両方の値が実行時に決まる呼び出しでは汎用検索を残す。反射先のメソッドから新しい検索が見つかった場合も、既存のメンバー ID と宣言順を保って候補を広げる。[呼び出しのリンク](../src/wasm/bytecode/link.rs) · [メンバーの登録](../src/wasm/bytecode/reflection.rs)

実行時まで `Class<?> target` と `Class<?> source` のどちらも分からなくても、配布する型の集合が決まれば、`target.isAssignableFrom(source)` の答えは型の組ごとに決まる。第11節のコンパイラ内の階層キャッシュ、第12節の固定インターフェースに対する `instanceof` に加え、**実行時に二つの型を受け取る処理**にも使える。以下は現行の生成 Wasm を手で変換した比較である。[Class の仕様](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#isAssignableFrom(java.lang.Class))

### 型の代入可能性を共有ビット表で調べる

現行の `type_assignable` は型タグの一致と配列の次元数を先に処理し、基底型の判定に進むと、コピー元の型ごとに分岐して代入先候補との比較を OR でつなぐ。このヘルパーは反射のほか、参照配列のストア検査にも使われる。派生クラスを96個加えた例では、基底型判定に123個の分岐と延べ406個の代入先候補が生成された。代入判定 · 配列ストア · 反射からの呼び出し

比較版は同一タグ、プリミティブ、次元の異なる配列、`Object`・`Cloneable`・`Serializable` の既存の処理を維持した。残りの判定では、代入元の基底タグから行番号を引き、代入先に対応するビットを読む。同じ基底クラス・インターフェース群へ代入できる型は行を共有する。この例では空の行を含む17種類にまとまり、行番号とビット表の要素領域は合計485 B だった。表は型ごとに共有し、Java オブジェクトへのフィールド追加は不要である。型数が多く関係が疎なら、行ごとの短い ID 列や、通常クラスのサブツリーを深さ優先順の区間で表す方式ともサイズを比較する。インターフェースの多重継承には別の判定が要る。タグの表現 · [Java の配列の部分型](https://docs.oracle.com/javase/specs/jls/se25/html/jls-4.html#jls-4.10.3)

**型の完全性はサイズ・速度より先に検査する。** 追加 JAR なしの現行 CLI で、`Serializable.class.isAssignableFrom(String.class)` と `Serializable[].class.isAssignableFrom(String[].class)` は false、OpenJDK 25.0.2 では両方 true だった。生成済みの関係をそのまま表にしても、この差は残る。比較用の表に **String が Serializable を実装するという関係を1件**加えると、同じ配列ルールで両方直った。実装時は型情報の供給元を修正し、反射、キャスト、参照配列ストアから同じ関係を参照する。[String の実装インターフェース](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html) · 型階層

### 型タグから既存の Class オブジェクトを直接引く

静的な `mirror_by_tag` は、タグごとに比較し、一致したら既存のクラス表からミラーを返す。比較版は次元0のタグに対し、`tag >>> 8` から「既存表の添字＋1」を引く。0を未登録とし、登録があれば従来と同じ `Class` 参照を返す。96派生クラスの例では次元0の145タグを149 B の索引で扱い、配列の23タグは既存方式に残した。動的に生成する配列ミラーには、要素型の検索だけを高速化し、次元ごとのミラーの生成とキャッシュを維持する設計が取れる。この動的生成経路は今回の計測対象外である。静的ミラー表 · 動的配列ミラー

| 96派生クラスを含む同一アプリ | 最適化後の core Wasm | x86-64 ネイティブ AOT |
|---|---:|---:|
| 現行の比較列 | 50,985 B | 435,584 B |
| 代入判定だけをビット表に変更 | 47,448 B | 435,640 B |
| 次元0のミラー検索だけを索引化 | 48,474 B | **419,224 B** |
| 両方を変更 | **44,934 B** | 427,448 B |

元の型関係を保った4版を同じ手順で再アセンブルし、Binaryen 130 の `-O2` と Wasmtime 51 の Cranelift `Speed` を使用した。表はテスト用正解データを含まない成果物全体の実バイト数。最小の AOT ファイルになったのはミラー検索だけを変更した版だった。Wasm の命令数やサイズの減少から、ネイティブ配布サイズの改善を推定しない。

同じ96派生クラスの成果物で、異なる型ペアの代入判定と、複数のオブジェクトに対する `getClass()` と期待するミラーとの同一性検査を各4,096回実行した。起動と事前コンパイルを除き、各版3回予熱・7回の中央値を、版の順序を変えて3組測った。代入判定は現行 **2.77–5.18 µs/件**、ビット表だけの版 **2.76–5.04 µs/件**。ミラーの同一性検査は現行 **259–496 µs/件**、ミラー索引だけの版 **256–310 µs/件**。併用版でもそれぞれ **2.68–5.74 µs/件**、**301–638 µs/件** とばらつき、今回の入力で一貫した高速化は確認できなかった。ミラー索引を先行させる根拠は、この測定で確認できたネイティブ配布サイズの削減である。

派生クラスを8・32・96個に変え、プリミティブ、菱形のインターフェース、クラス、1・2次元配列を含む36・60・124種類の `Class` を用意した。各構成の全順序対（1,296・3,600・15,376組）を JDK で評価し、最適化後の AOT 上で各判定ビットを照合した。元の型関係を保った版には各構成で上記の2件の差があり、その関係を加えた比較版は全組で一致した。null 引数の例外、`isInstance(null)`、配列ストアの成功と失敗、`getClass()` とクラスリテラルの参照同一性も検査した。別ローダーの同名型、共有 Component の別ビルド、実行時に生成される配列型については、索引の適用境界として別に検証する。[クラスの定義ローダーと同一性](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3)

### 公開メンバーが少ないクラスは、該当する行だけを列挙する

同梱ランタイムの `getDeclaredFields0(true)` 向けの列挙では、既に公開フィールド数を使って返却配列をちょうどの長さに確保している。一方、記述子は全行を読み、各行の public フラグを検査する。最終リンク時に元のスロット番号を宣言順に並べておけば、公開フィールドが少ない型では該当行だけを読むことができる。反射メンバー表 · フィールドの列挙

フィールド64個のうち公開が `f3` と `f61` だけのクラスで試した。テスト用の最小の `Class`／`Field` 宣言を使い、実際の列挙ヘルパーに2要素の索引を加えた。公開限定で読んだ記述子行は **64行 → 2行**、全宣言を求めた場合は両版とも64行だった。返却配列長、生成した `Field` の元スロット、別クラスの列挙、呼び出し側が返却配列を書き換えた後の再列挙を AOT で照合した。JDK でも公開名の集合が `f3, f61` であることを確認した。索引が共有するのは内部のスロット番号だけで、呼び出し側の配列や反射オブジェクトのアクセス状態は独立させる。継承メンバーまで含める `Class.getFields()` には、その探索規則に合わせた処理が別途必要である。[Class のフィールド列挙](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getFields())

**着手順は、標準型の関係の修正、次元0のミラー索引、実負荷に応じた残りの索引とする。** 型数が少ない配布物には比較列を残せる。ビルド時に表の要素幅と密度を選び、1バイトに収まらない添字は拡幅する。実行時の `Object.getClass()` にはオブジェクトから型タグを得る処理もあるため、ミラーの表引きだけで呼び出し全体が定数時間になるとは限らない。採用時は実アプリでの照会回数、初回の表構築と保持メモリ、AOT サイズ、検索全体の時間を分けて測る。

## 30. 文字列リテラルの生成時期・内容の利用・同一性をリンク時に決める

エラーメッセージを返す公開メソッドは残す必要があっても、エラーが起きるまでその `String` を作る必要はない。一方、複数のクラスから同じリテラルが見えるときは、最初にどこから要求されても同一の参照を返す必要がある。**同じ Java ヒープで正準となる文字列を誰が生成するか**と、**各呼び出しが文字列本体を必要とするか**を最終リンク時に決める。[JLS §3.10.5](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.10.5) · [JVMS §5.1](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.1)

### 長い低頻度リテラルを初回利用時に実体化する

測定した組み込み UTF-16 表現では、各リテラルを不変の Wasm グローバルに置き、その初期値で各コード単位の `i32.const`、`array.new_fixed`、`struct.new` を実行する。ソース内で同じ値を何度使ってもプールには一つだけ入るが、一度も通らない分岐の文字列もインスタンス生成時に実体を持つ。§5 のデータセグメント案に加え、**格納方法と生成時期を個別に切り替えた**。試作では UTF-16 の内容を一つの passive data segment に置き、必要時に `array.new_data` で配列を作る。生成した `String` は ID に対応する参照スロットに保存し、2回目から同じ参照を返す。[文字列グローバルの生成](../src/wasm/strings.rs) · リテラルの参照 · [Wasm の配列命令](https://webassembly.github.io/spec/core/exec/instructions.html)

| 256 UTF-16 単位のリテラル64種を持つ core | 文字列を使わない入口で生成済みの対象 String | 最適化後 Wasm | ネイティブ AOT |
|---|---:|---:|---:|
| 元のグローバル初期値 | 64個 | 62,975 B | 776,688 B |
| データセグメントにまとめ、起動時に全件生成 | 64個 | 46,064 B | 162,000 B |
| 同じセグメントから初回利用時に生成 | 0個 | 45,744 B | 162,000 B |
| 初回生成と、下記のハッシュ専用経路を併用 | 0個 | 46,152 B | 162,016 B |

対象64種の文字配列の要素領域は、全件生成で32 KiB。初回生成版は起動時0 Bで、ID を順に `7, 7, 8, 63, 8` と参照しても実体は3組、要素領域は1,536 B だった。別途64個の参照スロットと配布物内の文字データを持つ。表の比較から、AOT ファイルの縮小は主に格納方法の変更に由来し、遅延化の効果は未使用文字列の実体に現れた。数値は手書き比較版、Binaryen 130 `-O2`、Wasmtime 51 Cranelift `Speed`、x86-64 Linux の結果である。Compact Strings 用レイアウト、総 RSS、全リテラルを必ず使うアプリでの損益は別に測る。 ファイルキャッシュが温まった状態で、新規プロセスの生成から文字列を使わない入口の終了までを交互に12回測った中央値は、元の版7.99 ms、セグメントを即時生成した版7.77 ms、初回生成版7.70 ms。今回の明確な差は対象の GC オブジェクト数と成果物サイズに現れた。

### 動的に選ばれたリテラルでも、内容ハッシュだけなら文字列を生成しない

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

最初に実装する候補。現行の `nextByte()` は1バイト読むたびに `batch.size()` と `batch.get(part)` を呼ぶ。内部の `Chunk` と分かる入口では、受け取り時にバッファを一度取り出し、そのバッファの `get()` で位置を進める。読み尽くしたとき、完了時、キャンセル時には参照を外す。固定できない公開入口では実型を確認する。3回目の `List.get` で例外を投げる利用者定義のリストを渡すと、元の版・比較版とも2バイト消費した位置で `onError` と上流のキャンセルが各1回発生した。標準クライアントが生成する Chunk · バッファリング後の配送

### 固定の区切りでは、照合表の生成と区切り文字のコピーを省く

1. **照合表を定数化する。** 例えば `ABAB` の接頭辞表は `[0, 0, 1, 2]`。最終リンクで文字列の全 UTF-16 コード単位が確定する呼び出しに対し、照合に失敗したときに戻る位置をコードに埋め込む。表を毎回ヒープに置かずに済む。長い区切りは読み取り専用の表とコード量を比較する。動的な区切りには通常の接頭辞表、`null` には CR・LF・CRLF を扱う既存経路を使い、空文字列の例外は公開ファクトリを呼んだ時点で発生させる。ファクトリでの検査 · [Java SE 25 BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)
2. **区切りになり得る末尾は、一致した長さだけを持つ。** その文字列は区切りの先頭から復元できる。完全に一致したら行を確定し、不一致なら次の候補と重ならない部分だけを本文へ戻す。例えば区切りが `ABAB` で入力が `ABAABAB` のとき、最初の `ABA` は本文に残る。チャンク末尾では判断を保留し、入力の終了時には未確定分をすべて本文へ戻す。比較版はデコーダーの出力にこの処理を適用し、分割された UTF-8 文字や不正バイトの置換文字も同じ順で照合した。デコーダー

### 最初の本文文字を保存するまで行バッファを確保しない

現行は購読を作るたびに `char[64]` を確保する。128購読の比較では、本文が空の場合と既定の CRLF による空行だけの場合、初回確保がともに **128 → 0回**になった。固定区切り `ABAB` による空行だけの場合も、区切り候補の書き込み保留と組み合わせると **128 → 0回**。下流に渡す空行の数と順序を維持し、連続する空行には元の版と同じく別々の `String` 参照を渡した。

**AOT での採用順。** x86-64 Linux、Wasmtime 51 で `--http-client` の Component を事前コンパイルし、計数命令を外してメモリ上のバッチを配送した。8 KiB の区切りなし本文を1購読で読む時間は、現行 **1.34–1.37 ms**、バッファ保持だけで **0.89–0.91 ms**、上表の3変更を併用すると **0.81–0.82 ms** だった。本文62文字＋区切りでは現行 **33.6–36.3 µs**、3変更の併用で **20.8–21.2 µs**。各測定で4購読予熱し、7回の中央値を実行順を変えて2組取った。回線、HTTP サーバー、最初の行バッファの遅延確保を含むエンドツーエンド時間は別途測る。

**互換性と導入条件。** 公開 API を使う OpenJDK 25.0.2 と同梱版の AOT、および変更した購読処理で、11種類の入力について分割位置とバッファ配置を変えた303件と、短い2文字種の全入力・区切り設定を組み合わせた1,530件で、出力した各行の内容と順序が期待値と一致した。同梱版と比較版ではさらに、1行ずつの要求、途中キャンセル、不正な要求に対して、バッファ位置と完了・エラー通知を照合した。実装時は内部 `Chunk` の経路から着手し、固定区切りの専用化は購読回数とコード量、遅延確保は空購読の頻度と実ヒープ削減量で判断する。上記は比較試作であり、本体への組み込みは実装項目である。既存の HTTP リンク試験

## 34. MethodHandle の呼び先と MethodType の引数列を最終リンク時に決める

`lookup.findStatic(C.class, "f", type)` で得たハンドルを直後の `invokeExact` で使い切るコードは、クラス、メソッド名、Java の引数型・戻り型、検索権限が確定すれば直接呼び出しにできる。一方、同じ呼び出し箇所に外部からハンドルが渡される場合は、実行時の型検査と呼び先の選択が要る。同梱の静的メソッド用ハンドルで両方を試した。ハンドルの名前解決 · 呼び出し命令の生成

### 呼び先が固定なら、名前検索から呼び出しまでを直接化する

同じクラスに同型の静的メソッドを多数置き、private な `last(int)` を毎回検索して呼ぶ Java プログラムを使った。128反復で `findStatic` 内のメソッド名比較は **4,352回**。リンク時に解決できた場合に相当する手書きの直接呼び出しでは **0回** となり、1反復の AOT 時間は **0.75 µs → 0.38–0.39 µs** だった。引数に副作用を持たせ、結果と評価回数も照合した。実装は、ハンドルが外へ出ず、参照先・型・検索権限を証明できる箇所から始める。検索が失敗する場合は元の `findStatic` の位置で例外を発生させ、後続の引数評価へ進めない。取得済みハンドルを受け取った側では、作成時に通過したアクセス検査を尊重する。[MethodHandle のアクセス検査](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandle.html)

**実装前に直す互換性差が1件ある。** 実在するインスタンスメソッドと同じ名前・引数型・戻り型を `findStatic` に渡すと、OpenJDK 25.0.2 は `IllegalAccessException`、現行の javawc は `NoSuchMethodException` を返した。現行の検索候補は静的メソッドに限られる。共通の解決処理で「該当メソッドがない」と「見つかったがインスタンスメソッド」を区別してから、その結果を最適化にも使う。初期化のタイミングも確認した。子クラスを指定して親の静的メソッドを検索した例では、両環境とも検索時には親子を初期化せず、呼び出し引数を評価した後に親だけを初期化した。[Java SE 25 Lookup.findStatic](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/MethodHandles.Lookup.html#findStatic(java.lang.Class,java.lang.String,java.lang.invoke.MethodType))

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

同梱の `System.getenv(String)` は、最初の呼び出しで環境変数の名前と値をすべて Java の `byte[]` にコピーし、すべてを文字列に変換する。以降の呼び出しも名前を先頭から探す。例えば `System.getenv("TRACE_ON") != null` の結果に必要なのは、実行時にその名前があるかどうかの1ビットだけで、空の値でも結果は真になる。リンク時に呼び出し箇所を調べ、名前と値の用途を記録できる。値は各 Wasm インスタンスで最初に環境を使ったときに取得する。同梱の ProcessEnvironment・[Java SE の getenv(String)](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#getenv(java.lang.String))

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

互換性試験には欠落、空文字、重複名、大小文字、非 ASCII の値、値に含まれる `=` を含めた。13組で現行と選別版の結果が一致し、重複がない11組は Linux の OpenJDK 25 とも一致した。Preview 1 では重複時に先頭を採用する挙動と、必要な名前がすべて見つかった後でも NUL 終端の欠落を検出する挙動を保つ。null 名の例外、初回アクセスのタイミング、インスタンス間での値の分離も変換の条件とする。既存の環境変数の試験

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
| **3. ZIP・gzip・チェックサム** | 入出力をブロック単位で渡し、ストリームが出力領域を再利用できるようにする。現行のホスト版 ZIP は、直接バッファへの出力でも各 `step` で作業用 `Vec` を確保してコピーしている。所有権が確定した経路からこの確保を減らす。 | コーデックは必要な配備だけにリンクする。小さな配列はゲスト内、既にホストが所有する大きな本文はホスト側で連続処理する案を比較する。残り入力、辞書、途中 flush、重なるバッファ、異常終了後の解放を照合する。[ZIP のホスト実装](../src/runtime_cli/zip_stream.rs) |
| **4. ヘッドレス画像・フォント** | `BufferedImage` の画素、合成、字形キャッシュを同じ所有元に置き、デコード → 描画 → エンコードの途中で全面コピーが繰り返されるのを防ぐ。公開した可変画素配列と部分画像の共有を保つ。 | 画像を使うアプリ向けに描画を追加し、PNG/JPEG、フォント、追加の ImageIO provider を個別に選ぶ。第20節の Pixman 比較を出発点に、小さい矩形から帳票1枚までを転送込みで測る。 |
| **DB 集計が多いアプリの JDBC** | ドライバーが対応する場合は、カーソルと I/O 待機をランタイムにつなぎ、要求した行をバッチでゲストへ渡す。`ResultSet` の列読み取りはゲスト内で行い、セルごとのホスト呼び出しを省く。 | JDBC ドライバー、DB 固有型、プールは配備単位で選ぶ。前方読み取りのカーソルから始め、`wasNull()`、LOB のストリーム、キャンセル、トランザクション、先頭1行だけで close した場合の過剰読取を試す。[JDBC ResultSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/ResultSet.html) |
| **接続待ちが多いアプリの非同期 I/O** | HTTP と NIO の待機・期限・キャンセルをスケジューラーの待機に接続し、準備ができた操作をまとめて再開する。Future やユーザーの例外・コールバックは Java ヒープ上で扱う。 | イベントループを持つフレームワークはアプリ側に置く。選択された Executor、コールバック順序、再入、キャンセルと完了の競合を保てるアダプターだけを用いる。同時接続数を増やして起床回数と p95 を測る。スケジューラー · [バイナリ HTTP の非同期処理](../src/runtime_cli/archive/http/asynchronous.rs) |
| **HTTPS の中継と大容量転送** | ホストが接続と TLS を既に所有する構成では、その接続上の受信・送信バッファを HTTP の本文処理と連携させる。暗号化済みレコードを Java ヒープへ往復させる設計を避けられる。 | アプリが選んだ JSSE provider、鍵・信頼マネージャー、独自の `SSLEngine` はその構成で使う。ホストへ委ねる範囲は API から観測できるセッション、ハンドシェイク、バッファ位置、委譲タスクを保てる場合に限定する。[SSLContext](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLContext.html) · [SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html) |

第1候補には現行コードから確認できる根拠がある。ソース版の Servlet は受信チャンクを `chunkWord` で8バイトずつ Java の内部配列に移し、`read(byte[], off, len)` で呼び出し側の配列に再コピーする。満杯の 8 KiB なら、本文を取り出すだけでアダプターを1,024回呼ぶ。バイナリ WAR の応答側は既に配列範囲を1回で Rust に渡せるが、Rust が WasmGC 配列から各バイトを個別に読む。前者はチャンク一括転送、後者は GC 配列からの取り出しと中継時の配列生成を測る。WasmGC 配列をリニアメモリのアドレスとして渡すことは前提にしない。ソース版の受信 · [受信アダプター](../src/wasm/http/servlet/request.rs) · [バイナリ WAR の送信](../src/runtime_cli/binary_servlet/response_output.rs)

### Swing をオプショナルにする境界

OpenJDK 25.0.2 のヘッドレス JVM を用途ごとに新しく起動し、`jdeps --print-module-deps` と `-Xlog:class+load=info` を照合した。次の3本はすべて `java.base,java.desktop` に依存する。ロードされた `javax.swing.*` の名前付きクラス・インターフェースの数は用途ごとに異なった。[java.desktop の公開パッケージ](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/module-summary.html)

| 試したプログラム | ロードされた Swing 型 | 配備の判断 |
| --- | ---: | --- |
| `BufferedImage` を PNG に書き、再読込して画素値を照合 | 0 | ヘッドレス画像と ImageIO だけを選べるようにする。 |
| `Introspector.getBeanInfo` でプロパティを検索し getter を実行 | 1 | この例で必要なのは注釈型 `javax.swing.SwingContainer`。JavaBeans と共にその型を解決できるようにする。 |
| EDT 上で `JButton` のリスナーを呼び、画面を作らず画像に描画 | 80 | ウィジェット、モデル、Look & Feel、イベント配送を必要時に追加する。リスナーが受け取るイベントの送信元が元のボタンと同一であることも確認した。 |

**Swing は外部 Wasm として配布し、使うアプリには同じ Java ヒープへリンクする**のが第一案。EDT（イベントディスパッチスレッド）、モデル、リスナー、アプリによる `paintComponent` のオーバーライドは、同じ Java オブジェクトと呼び出し順を観測する。ウィジェット1操作ごとに独立 Component 化すると、この参照関係を再現する費用が生じる。画像・JavaBeans・ウィジェットの依存はクラスとリソース単位で閉じ、外部に分けても Java に見えるモジュール名は `java.desktop`、各クラスの定義はローダーごとに一つとする。表示デバイスを要求する操作には OpenJDK のヘッドレス時の振る舞いを保つ。上の数は3例の観測値で、別の Look & Feel や ImageIO provider も含めた全依存集合は配備時に解決する。[Swing のスレッド規約](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/javax/swing/package-summary.html) · [SwingContainer](https://docs.oracle.com/en/java/javase/25/docs/api/java.desktop/javax/swing/SwingContainer.html)

### 外部 Wasm の解決時期と採用判定

1. **ビルド時に選び、配備時にリンクする方式を先行する。** JAR/WAR の到達型、反射対象、サービス宣言、設定で選ぶ実装、関連リソースを配備目録に収める。Servlet だけの WAR、PNG を返す WAR、ヘッドレス Swing 帳票の WAR を別々に生成する。フル構成では対象リリースで提供すると決めた標準型・リソースを名前からも解決できるようにする。縮小構成は利用可能な機能を目録に明示する。JPMS のモジュール解決・可読性・パッケージの所有者と、物理的な Wasm ファイル分割を独立に管理する。[JVMS のロードとリンク](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html)
2. **既存の共有ヒープリンクを足場にする。** 現行のソース入力の `--shared-component` と明示バインディングで、別々にコンパイルした2個の Wasm 成果物の間で Java の `Object` を往復させ、`==` と null の保持を確認した。このリンクは配備構成の起動時に provider をインスタンス化する。バイナリ WAR の自動依存抽出、任意の Swing サブクラスの仮想呼び出し、別モジュールへのリスナー再入は次の実装・試験項目。型レイアウトや例外タグなどを共有する ABI と AOT 対象を照合し、外向きの独立 Component には値・ストリーム・リソースハンドルによるまとまった操作を公開する。[共有リンカー](../src/wasm/shared.rs) · 既存の呼び出し規約
3. **初回利用時のロードは、初期化を遅らせる価値がある機能から追加する。** 配備済みの AOT 成果物と provider の索引を用意し、利用要求を受けたホストが実体化する。既存 core に必須 import があれば起動時に解決する必要があるため、遅延対象には安定した呼び出し入口を先にリンクする。クラスの発見・解決と `<clinit>` の時期を区別し、並行初回利用、初期化失敗、`Class.forName`、`ServiceLoader` の列挙順と遅延生成を確認する。コードの AOT キャッシュは共有し、クラス初期化状態、リスナー、データバッファは配備単位で所有する。[ServiceLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html) · [Wasmtime の AOT](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html)
4. **標準化の判定はアプリ全体で行う。** 同じ入力・同じ意味の実装で、同一 core、別 core の一括呼び出し、独立 Component またはホストの3構成を比較する。未使用時の配布サイズ・ロード済みコード・起動 RSS、最初の1要求、定常時の p50/p95、コピー量、GC 割り当て、ホストを含むピーク RSS を記録する。最初の比較は本文を中継する WAR と JSON を読み書きする WAR で行い、画像と Swing は上の3用途で依存と初回利用の費用を独立に測る。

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

### 呼び先が複数ある場合も、返す値が同じなら呼び出しを省ける

符号付き・符号なしの2種類の8ビット形式が、それぞれ独自の `read(x)` と `width()` を実装する例を作った。どちらの `width()` も副作用・例外なく8を返す。この2型のどちらかを生成する経路では、型を判定せずに8を使い、読み取りだけを元の `read(x)` に任せられる。アプリの別経路からも使う16ビット形式、呼ぶたびにカウンターを増やす形式、null に対しては元の呼び出しを通した。

5経路 × 5入力で、元の版と手書きの専用版はいずれも OpenJDK と一致した。モジュール全体は `-O2` 後で **5,543 → 5,530 B**、同じ条件の AOT ファイルは **33,184 → 29,088 B**。実装では、各呼び先の「戻り値」「副作用」「例外」を別々に要約する。戻り値だけが一致し、カウンター更新などが残るメソッドは実行する。

### 同じリンク時解析で次に試す候補

| 候補 | 取り除ける処理と適用条件 |
| --- | --- |
| **呼び出し先まで添字の範囲を伝える** | `for (i = 0; i < a.length; i++) consume(a, i)` から、内部の `consume` が同じ配列の同じ添字を読む場合、その読み出しの null・上下限検査を省く。反復0回で呼び出しや例外を新たに発生させず、`i+1` は整数の桁あふれを含めて別途証明する。公開入口には元の検査を保つ。 |
| **参照配列へのストアの型検査を絞る** | `Object[]` としてヘルパーに渡された配列でも、生成元が `new Item[n]` で、全経路の格納値が `Item` のサブタイプまたは null と分かれば、要素ごとの型判定を省ける。実体が `SubItem[]` の場合は別に判定する。添字検査、例外順、WasmGC への参照書き込みは維持する。[現行の配列ストア検査](../src/wasm/bytecode/arrays.rs) |
| **呼び出し元で保証した除数の範囲を使う** | 内部の集計関数に全経路で `n > 0` を保証して渡せるなら、`sum / n` のゼロ除算と `MIN_VALUE / -1` の分岐を省ける。集計関数を直接呼べる公開入口は検査付きで残す。負数・ゼロ・上下限も渡る汎用経路と照合する。[現行の整数除算の生成](../src/wasm/bytecode/lower.rs) |
| **使われない内部引数・戻り値を Wasm の関数型から外す** | 内部メソッドで使われない引数を省く。戻り値をすべての呼び出し元が捨てる場合は、内部用の関数を戻り値なしにできる。`f(used(), unused())` の `unused()` が投げる例外や更新は同じ順で実行する。反射、メソッド参照、ホストから必要な Java シグネチャには入口を残す。 |
| **内部メソッドの例外集合で catch を簡略化する** | 保護区間内の全命令と全呼び先が、ある catch 型の例外を送出し得ないと証明できれば、その型判定とハンドラーへの分岐を省く。暗黙例外、クラス初期化、リンク失敗、再送出、ホストからの例外も含める。`finally` は通るべき各終了経路に残す。 |
| **ループ中に繰り返す設定値の読み出しをまとめる** | `for (...) apply(config.limit, row)` で、実際の全 `apply` とそのコールバックが `config.limit` を変えず、外部からの変更も観測しないと証明できれば、最初の反復で1回だけ読む。0反復時の null 例外、`volatile`、途中で設定を更新する実装を対照にする。 |

優先順位は、まず既知レシーバーのアクセサーと非 null 情報をつなぎ、次に同じ要約を配列ヘルパーや複数実装の定数戻り値へ広げる。最終リンクが閉じている範囲と、汎用入口が必要な理由を生成箇所ごとに記録する。実アプリでは変換の有無を同じ Wasm 最適化・AOT 条件で比較し、実際に通った呼び出し・検査の数、処理時間、AOT ファイルの大きさを測って既定の適用範囲を決める。

## 40. unkernel の最適化から javawc に取り込む候補

2026-12-11 に `pithings/unkernel` で著者が `mizchi` の PR を公開・終了の両方から調べた。19件のうち16件がマージ済み、#290 は公開中、#190 と #282 は未マージで終了していた。**最初に試すのは CRC32 の1バイト更新、次がヘッドレス画像の行変換**。どちらも javawc の現行 Wasm に対象の処理があり、同じ Java プログラムを OpenJDK で実行して結果を照合できる。標準 SDK の実装・表はランタイムが1個持ち、アプリの最終リンクでは、入力の表現と呼び出し単位に合う入口を選ぶ。[対象 PR の一覧](https://github.com/pithings/unkernel/pulls?q=is%3Apr+author%3Amizchi)

### 1. CRC は、1バイト・GC 配列・直接バッファで経路を変える

unkernel の #277 は CRC32 と CRC32C を8バイトずつ処理する *slicing-by-8* にした。1バイトごとに直前の計算結果を待つ依存を短くし、8本の表で引いた値を XOR で合成する。通常の整数命令で動き、SIMD は必須ではない。上流の Apple M5・Node 24・非整列の 4 MiB バッファでの **CRC32C** は 449 → 2,139 MB/s。両多項式の表は計16 KiBで、短い入力には従来経路を使っている。この倍率は Wasmtime や javawc の測定値ではない。[unkernel #277](https://github.com/pithings/unkernel/pull/277)

| javawc の入口 | 確認できた現状 | 試す変更 |
| --- | --- | --- |
| **✅ 完了** `CRC32.update(int)` | 下位8ビットから計算した寄与を Wasm 側で XOR し、CRC の状態を更新する。 | 1要素の配列を確保してホストに渡す従来版と、スカラーをホストに渡す試作を比較し、共有のゲスト関数を採用した。生成された更新関数では配列の確保、ホスト呼び出し、CRC 表のいずれも不要になる。[公開 API のコード生成](../src/wasm/bytecode/zip_reader/checksum.rs) · [OpenJDK との比較用フィクスチャ](../tests/fixtures/Crc32ByteUpdateProbe.java) |
| `update(byte[], off, len)`、ZIP エントリ | 現行の `zip-entry-crc` は GC 配列から最大16 KiBずつホストの作業配列へコピーし、`zlib-rs` を呼ぶ。 | 現行のホスト経路、ゲストの配列をその場で読む1表版、同じ配列を読む8表版を比較する。WasmGC の `byte[]` とリニアメモリでは使えるロード命令が違うため、8バイト一括ロードを前提にせず、コピーと表アクセスを含めて採否を決める。[ZIP のホスト実装](../src/runtime_cli/archive/zip_input.rs) |
| 直接バッファ・CRC32C | 既存の native binding には直接メモリのチャンクを `zlib-rs` に渡す CRC32 経路がある。通常の最小 JAR で `java.util.zip.CRC32C` を使うと標準ランタイム実装を要求してコンパイルが止まった。 | 直接バッファは現在のホスト経路を基準にする。CRC32C は対象 Java リリースで API をリンクできるようにしてから Castagnoli 多項式で比較する。ZIP の CRC32 には従来の IEEE 多項式を使う。[直接バッファの実装](../src/runtime_cli/checksum.rs) |

現行の小例で `"123456789"` を一括・1バイトずつの両方で処理し、CRC32 は OpenJDK 25.0.2 と javawc でともに `CBF43926`、CRC32C の OpenJDK 参照値は `E3069283` だった。試作は長さ 0・1・7・8・15・16、非整列・分割更新・reset、配列境界、ヒープ／直接 `ByteBuffer` の position と limit を照合する。その後、短い反復と大きな ZIP で対象配列の確保数、ホスト呼び出し数、コピー量、表の常駐量、チェックサムを含む処理全体の時間を測る。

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
| **#185 と #314。中間コピーと不要な依存を減らす** | WAR の静的リソースは個別のバイト列を最後に1個の payload に連結している。まず合計長を検査して一度だけ予約し、大きな WAR で再確保・コピー量・ビルド時ピーク RSS を比較する。#314 の入口分離は、第38節の方針に沿い CLI・Servlet の最小アプリで必須 import を記録し、起動コード経由で使わないアダプターが各アプリに戻る退行を検出する。標準 SDK は引き続きランタイムに置く。[unkernel #185](https://github.com/pithings/unkernel/pull/185) · [#314](https://github.com/pithings/unkernel/pull/314) · [WAR のリソース出力](../src/wasm/archive_runtime/web.rs) |
| **#186・#222・#223。待ち時間を重ね、必要な初期化を先に済ませる** | #186 はメモリ入力で起動時間がほぼ同じだったが、両入力に各80 msの遅延を入れると 180.0 → 96.9 ms。javawc ではアプリ AOT とランタイム AOT が別成果物の場合に、独立な読み込み・検証だけを並行化する。クラス登録、リンク、Java の初期化と失敗の順序は保つ。現行 core の preload 処理を起点に、キャッシュ命中・不命中、初回応答、RSS を測る。#222・#223 の worker 先行準備・遅延起動は実際に複数 worker が必要な配備でだけ比べる。[unkernel #186](https://github.com/pithings/unkernel/pull/186) · [#222](https://github.com/pithings/unkernel/pull/222) · [#223](https://github.com/pithings/unkernel/pull/223) · [core のロード順](../src/runtime_cli/core_host.rs) |
| **#311・#312。準備完了を通知する** | 既存の NIO selector は WASI の readiness とタイムアウトを待てる。待機・起動を計測し、I/O が準備済みなのに次の定期再試行まで待つ箇所が見つかれば、登録時の再確認と通知で起こす。タイムアウト、割り込み、close、登録直前の通知を試し、アイドル時 wakeup 数と最初の応答までの時間で評価する。[unkernel #311](https://github.com/pithings/unkernel/pull/311) · [#312](https://github.com/pithings/unkernel/pull/312) · [既存の selector](../src/runtime_cli/datagrams/selector.rs) |
| **#313。独立した I/O の同時実行数を制限する** | 候補はアプリが既に非同期に開始した独立な HTTP 読み取り。ホスト側の直列待ちが見つかった場合に限り、並行数・未消費バイトを制限して重ねる。順序を要求する送信先では順序を保ち、キャンセル・切断・遅い先頭応答でのメモリを試す。同期 Java 呼び出しや副作用を持つ Servlet ハンドラーの実行順は保つ。[unkernel #313](https://github.com/pithings/unkernel/pull/313) |
| **#280・#281・#282。並列度と配置を実負荷で比較する** | #280 の測定法を先に採る。1・2・4並列で短い要求と長い要求を混ぜ、スループット、p95、CPU 時間、RSS を同じ仕事量でも測る。#281 の条件付き配置は将来 worker 間の受け渡しが支配的な場合の候補。#282 の移動延期は未マージで、4 CPU の一部負荷は悪化した。Java スケジューラーへの既定導入を支持する結果は得られていない。[unkernel #280](https://github.com/pithings/unkernel/pull/280) · [#281](https://github.com/pithings/unkernel/pull/281) · [#282](https://github.com/pithings/unkernel/pull/282) |

### AOT 配備で優先度が低い変更

- **kwemu の JIT キャッシュ。** #290 は Mayuki Sawatari 氏の Nunkernel 由来の2変更を mizchi 氏がまとめた公開中の PR。デコード済みブロックのキャッシュ拡大と JIT しきい値変更を合わせて Chromium の Speedometer は 13.8% 上昇したが、ゲスト RAM は vCPU あたり 9 → 32 MiB。#193 は JIT が既存領域を置き換える回数を減らす。Java バイトコードをビルド時に1個の Wasm にして AOT 配布する通常経路では、実行時に命令ブロックをデコードしてキャッシュしたり、JIT 領域を作り直したりする費用は発生しない。動的クラス定義が支配的な配備でだけ、別途そのコンパイル回数を測る。[unkernel #290](https://github.com/pithings/unkernel/pull/290) · [#193](https://github.com/pithings/unkernel/pull/193) · [動的クラスのコンパイル](../src/runtime_cli/archive/dynamic_classes.rs)
- **ゼロ走査・パケット・音声の SIMD。** #187 のゼロブロック判定は、疎な初期メモリ像を扱い、ゼロと分かると転送や書き込みを実際に省ける場合に有効。通常の WAR リソースはゼロバイトも内容に含む。#189 の Internet checksum は OS や WASI が TCP/IP を担当する構成では対象のループがアプリに現れない。#190 の PCM 変換と無音判定の融合は未マージで、Java Sound に同じ2走査があると確認できた段階で再検討する。[unkernel #187](https://github.com/pithings/unkernel/pull/187) · [#189](https://github.com/pithings/unkernel/pull/189) · [#190](https://github.com/pithings/unkernel/pull/190)
- **ツールチェーンの更新漏れ。** #230 はパッチ変更時のビルド無効化。javawc の Linux AOT キャッシュは既に Wasm 本体、成果物の種類、パッケージ版、Wasmtime の互換性ハッシュをキーに含める。同一入力 Wasm のネイティブ出力が変わるバックエンドパッチを適用した場合にもキャッシュが無効になるかをテストし、足りない入力が確認された場合にその識別子を加える。[unkernel #230](https://github.com/pithings/unkernel/pull/230) · [現在の AOT キャッシュキー](../src/runtime_cli/aot_cache/linux.rs)

採用判断では同じ入力・同じ AOT 設定で現行版と候補を交互に実行する。CRC は ZIP 読み取り、画像は出力完了、起動は最初の正常応答までを含める。今回 javawc で確認したのは現行のコード経路と結果の一致であり、候補の実装・速度測定は次段階とする。
