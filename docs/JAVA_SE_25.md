# Java SE 25 declaration inventory

Generated with OpenJDK 25.0.2+10-69 by `bash tests/compare-java-se.sh`.
Pass an optional output path to save missing types and members of matched types as TSV.

Each cell shows matching javawc declarations divided by OpenJDK declarations.
The reference covers unqualified exports of the modules required by `java.se`.
The counts and missing-declaration TSV omit preview types and members,
including nested types of preview classes. Final APIs such as `java.lang.foreign`
and `ScopedValue` are included for Java 25.
Other exclusions include `javax.swing`,
`java.awt.datatransfer`, `java.awt.desktop`, `java.awt.dnd`, `java.awt.event`,
`java.awt.im` and their subpackages. Within `java.awt`, the inventory selects
server-side types and their nested types. It also omits `java.awt.image.BufferStrategy`.
See the [scope rules](../tests/JavaSeDeclarations.java) for the exact type list.
The inventory omits desktop operations on `Toolkit`, full-screen and display mode
controls on `GraphicsDevice`, and window translucency and screen buffer capabilities.
The inventory includes public and protected declarations with
visible enclosing types and excludes synthetic members and bridge methods.
Types match by module, binary name, visibility and kind. Members must match
on the declaring type, JVM name, descriptor, static status and visibility.
Public declarations can satisfy protected ones.

This measures the virtual classfiles emitted by the Rust runtime registry.
It does not test method behavior, inherited substitutions, generic signatures,
exception declarations, annotations or compatibility with headless execution.

| Module | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.base | 1599/1622 | 14590/15164 | 2258/2268 |
| java.compiler | 130/137 | 617/672 | 128/134 |
| java.desktop | 539/553 | 4746/5021 | 2090/2168 |
| java.instrument | 6/6 | 28/28 | 0/0 |
| java.logging | 17/17 | 184/184 | 18/18 |
| java.management | 191/191 | 1460/1460 | 102/113 |
| java.management.rmi | 9/9 | 137/137 | 5/5 |
| java.naming | 102/102 | 617/617 | 73/73 |
| java.net.http | 22/22 | 162/162 | 7/7 |
| java.prefs | 9/9 | 104/104 | 5/5 |
| java.rmi | 55/55 | 193/193 | 14/14 |
| java.scripting | 12/12 | 119/119 | 15/15 |
| java.security.jgss | 16/16 | 206/206 | 42/42 |
| java.security.sasl | 10/10 | 43/43 | 14/14 |
| java.sql | 74/74 | 1253/1253 | 189/189 |
| java.sql.rowset | 30/30 | 443/443 | 33/33 |
| java.transaction.xa | 3/3 | 16/16 | 39/39 |
| java.xml | 194/194 | 1456/1494 | 218/220 |
| java.xml.crypto | 58/58 | 247/253 | 72/72 |
| Total | 3076/3120 | 26621/27569 | 5322/5429 |

## java.base

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.io | 86/86 | 833/833 | 89/89 |
| java.lang | 128/128 | 1538/1538 | 666/666 |
| java.lang.annotation | 12/12 | 20/20 | 15/15 |
| java.lang.classfile | 87/102 | 343/674 | 425/429 |
| java.lang.classfile.attribute | 55/55 | 246/246 | 16/16 |
| java.lang.classfile.constantpool | 26/26 | 111/111 | 17/17 |
| java.lang.classfile.instruction | 37/37 | 125/125 | 9/9 |
| java.lang.constant | 12/12 | 86/91 | 77/77 |
| java.lang.foreign | 25/25 | 244/244 | 17/17 |
| java.lang.invoke | 25/25 | 279/279 | 52/52 |
| java.lang.module | 19/19 | 136/136 | 12/12 |
| java.lang.ref | 7/7 | 22/22 | 0/0 |
| java.lang.reflect | 34/34 | 273/273 | 73/73 |
| java.lang.runtime | 2/3 | 23/24 | 0/0 |
| java.math | 4/4 | 147/147 | 28/28 |
| java.net | 66/66 | 667/667 | 98/98 |
| java.net.spi | 5/5 | 10/10 | 4/4 |
| java.nio | 14/14 | 362/362 | 2/2 |
| java.nio.channels | 56/56 | 269/269 | 7/7 |
| java.nio.channels.spi | 6/6 | 47/47 | 0/0 |
| java.nio.charset | 12/12 | 92/92 | 14/14 |
| java.nio.charset.spi | 1/1 | 3/3 | 0/0 |
| java.nio.file | 47/47 | 226/226 | 26/26 |
| java.nio.file.attribute | 25/25 | 86/86 | 34/34 |
| java.nio.file.spi | 2/2 | 33/33 | 0/0 |
| java.security | 87/94 | 500/615 | 22/27 |
| java.security.cert | 54/54 | 373/390 | 30/30 |
| java.security.interfaces | 19/19 | 44/44 | 8/8 |
| java.security.spec | 35/35 | 146/146 | 26/26 |
| java.text | 35/35 | 400/471 | 87/88 |
| java.text.spi | 6/6 | 21/21 | 0/0 |
| java.time | 19/19 | 748/748 | 43/43 |
| java.time.chrono | 21/21 | 375/375 | 17/17 |
| java.time.format | 8/8 | 73/107 | 34/34 |
| java.time.temporal | 16/16 | 115/115 | 58/58 |
| java.time.zone | 6/6 | 62/62 | 3/3 |
| java.util | 134/134 | 2108/2108 | 126/126 |
| java.util.concurrent | 73/73 | 1157/1157 | 12/12 |
| java.util.concurrent.atomic | 16/16 | 319/319 | 0/0 |
| java.util.concurrent.locks | 14/14 | 201/201 | 0/0 |
| java.util.function | 43/43 | 79/79 | 0/0 |
| java.util.jar | 8/8 | 73/73 | 20/20 |
| java.util.random | 7/7 | 90/90 | 0/0 |
| java.util.regex | 4/4 | 73/73 | 9/9 |
| java.util.spi | 10/10 | 33/33 | 0/0 |
| java.util.stream | 21/21 | 297/297 | 3/3 |
| java.util.zip | 21/21 | 210/210 | 30/30 |
| javax.crypto | 35/35 | 253/253 | 9/9 |
| javax.crypto.interfaces | 4/4 | 8/8 | 3/3 |
| javax.crypto.spec | 22/22 | 97/97 | 4/4 |
| javax.net | 2/2 | 13/13 | 0/0 |
| javax.net.ssl | 43/43 | 313/313 | 12/12 |
| javax.security.auth | 8/8 | 41/41 | 0/0 |
| javax.security.auth.callback | 10/10 | 47/47 | 14/14 |
| javax.security.auth.login | 15/15 | 45/45 | 4/4 |
| javax.security.auth.spi | 1/1 | 5/5 | 0/0 |
| javax.security.auth.x500 | 2/2 | 18/18 | 3/3 |
| javax.security.cert | 7/7 | 32/32 | 0/0 |

## java.compiler

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.annotation.processing | 13/13 | 54/54 | 1/1 |
| javax.lang.model | 3/3 | 15/15 | 26/26 |
| javax.lang.model.element | 29/29 | 143/143 | 44/44 |
| javax.lang.model.type | 18/18 | 48/48 | 22/22 |
| javax.lang.model.util | 50/50 | 262/262 | 9/9 |
| javax.tools | 17/24 | 95/150 | 26/32 |

## java.desktop

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.applet | 5/5 | 48/48 | 0/0 |
| java.awt | 54/54 | 586/586 | 385/385 |
| java.awt.color | 7/7 | 25/45 | 152/152 |
| java.awt.font | 20/20 | 216/216 | 199/199 |
| java.awt.geom | 36/36 | 602/602 | 106/106 |
| java.awt.image | 40/54 | 533/774 | 43/86 |
| java.awt.image.renderable | 7/7 | 98/98 | 3/3 |
| java.awt.print | 10/10 | 68/68 | 6/6 |
| java.beans | 41/41 | 274/274 | 8/8 |
| java.beans.beancontext | 23/23 | 168/168 | 20/20 |
| javax.accessibility | 28/28 | 186/186 | 163/163 |
| javax.imageio | 11/11 | 259/273 | 26/61 |
| javax.imageio.event | 5/5 | 24/24 | 0/0 |
| javax.imageio.metadata | 6/6 | 165/165 | 31/31 |
| javax.imageio.plugins.bmp | 1/1 | 4/4 | 0/0 |
| javax.imageio.plugins.jpeg | 4/4 | 28/28 | 8/8 |
| javax.imageio.plugins.tiff | 12/12 | 84/84 | 392/392 |
| javax.imageio.spi | 11/11 | 81/81 | 24/24 |
| javax.imageio.stream | 11/11 | 205/205 | 4/4 |
| javax.print | 25/25 | 90/90 | 78/78 |
| javax.print.attribute | 26/26 | 139/139 | 4/4 |
| javax.print.attribute.standard | 77/77 | 338/338 | 339/339 |
| javax.print.event | 8/8 | 26/26 | 6/6 |
| javax.sound | 1/1 | 6/6 | 0/0 |
| javax.sound.midi | 28/28 | 223/223 | 48/48 |
| javax.sound.midi.spi | 4/4 | 22/22 | 0/0 |
| javax.sound.sampled | 34/34 | 219/219 | 45/45 |
| javax.sound.sampled.spi | 4/4 | 29/29 | 0/0 |

## java.instrument

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.lang.instrument | 6/6 | 28/28 | 0/0 |

## java.logging

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.util.logging | 17/17 | 184/184 | 18/18 |

## java.management

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.lang.management | 20/20 | 159/159 | 13/13 |
| javax.management | 73/73 | 477/477 | 31/31 |
| javax.management.loading | 3/3 | 6/6 | 0/0 |
| javax.management.modelmbean | 12/12 | 125/125 | 0/0 |
| javax.management.monitor | 10/10 | 129/129 | 10/21 |
| javax.management.openmbean | 25/25 | 212/212 | 16/16 |
| javax.management.relation | 27/27 | 223/223 | 14/14 |
| javax.management.remote | 18/18 | 75/75 | 13/13 |
| javax.management.timer | 3/3 | 54/54 | 5/5 |

## java.management.rmi

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.management.remote.rmi | 9/9 | 137/137 | 5/5 |

## java.naming

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.naming | 41/41 | 273/273 | 36/36 |
| javax.naming.directory | 18/18 | 165/165 | 10/10 |
| javax.naming.event | 7/7 | 24/24 | 11/11 |
| javax.naming.ldap | 22/22 | 118/118 | 13/13 |
| javax.naming.ldap.spi | 2/2 | 5/5 | 0/0 |
| javax.naming.spi | 12/12 | 32/32 | 3/3 |

## java.net.http

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.net.http | 22/22 | 162/162 | 7/7 |

## java.prefs

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.util.prefs | 9/9 | 104/104 | 5/5 |

## java.rmi

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.rmi | 20/20 | 42/42 | 1/1 |
| java.rmi.dgc | 3/3 | 10/10 | 0/0 |
| java.rmi.registry | 3/3 | 14/14 | 1/1 |
| java.rmi.server | 27/27 | 114/114 | 12/12 |
| javax.rmi.ssl | 2/2 | 13/13 | 0/0 |

## java.scripting

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.script | 12/12 | 119/119 | 15/15 |

## java.security.jgss

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.security.auth.kerberos | 8/8 | 91/91 | 7/7 |
| org.ietf.jgss | 8/8 | 115/115 | 35/35 |

## java.security.sasl

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.security.sasl | 10/10 | 43/43 | 14/14 |

## java.sql

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.sql | 55/55 | 1055/1055 | 189/189 |
| javax.sql | 19/19 | 198/198 | 0/0 |

## java.sql.rowset

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.sql.rowset | 12/12 | 270/270 | 15/15 |
| javax.sql.rowset.serial | 10/10 | 135/135 | 0/0 |
| javax.sql.rowset.spi | 8/8 | 38/38 | 18/18 |

## java.transaction.xa

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.transaction.xa | 3/3 | 16/16 | 39/39 |

## java.xml

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.xml | 1/1 | 0/0 | 16/16 |
| javax.xml.catalog | 8/8 | 26/26 | 7/7 |
| javax.xml.datatype | 6/6 | 98/98 | 38/38 |
| javax.xml.namespace | 2/2 | 13/13 | 0/0 |
| javax.xml.parsers | 6/6 | 69/90 | 0/0 |
| javax.xml.stream | 15/15 | 186/197 | 25/27 |
| javax.xml.stream.events | 14/14 | 59/59 | 0/0 |
| javax.xml.stream.util | 4/4 | 66/66 | 0/0 |
| javax.xml.transform | 12/12 | 67/73 | 12/12 |
| javax.xml.transform.dom | 3/3 | 20/20 | 2/2 |
| javax.xml.transform.sax | 5/5 | 33/33 | 4/4 |
| javax.xml.transform.stax | 2/2 | 13/13 | 2/2 |
| javax.xml.transform.stream | 2/2 | 29/29 | 2/2 |
| javax.xml.validation | 7/7 | 56/56 | 0/0 |
| javax.xml.xpath | 14/14 | 60/60 | 14/14 |
| org.w3c.dom | 29/29 | 177/177 | 48/48 |
| org.w3c.dom.bootstrap | 1/1 | 4/4 | 1/1 |
| org.w3c.dom.events | 8/8 | 36/36 | 8/8 |
| org.w3c.dom.ls | 11/11 | 56/56 | 14/14 |
| org.w3c.dom.ranges | 3/3 | 26/26 | 7/7 |
| org.w3c.dom.traversal | 4/4 | 23/23 | 16/16 |
| org.w3c.dom.views | 2/2 | 2/2 | 0/0 |
| org.xml.sax | 17/17 | 122/122 | 0/0 |
| org.xml.sax.ext | 8/8 | 55/55 | 0/0 |
| org.xml.sax.helpers | 10/10 | 160/160 | 2/2 |

## java.xml.crypto

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.xml.crypto | 15/15 | 65/65 | 4/4 |
| javax.xml.crypto.dom | 3/3 | 22/22 | 0/0 |
| javax.xml.crypto.dsig | 18/18 | 92/98 | 58/58 |
| javax.xml.crypto.dsig.dom | 2/2 | 12/12 | 0/0 |
| javax.xml.crypto.dsig.keyinfo | 8/8 | 35/35 | 6/6 |
| javax.xml.crypto.dsig.spec | 12/12 | 21/21 | 4/4 |
