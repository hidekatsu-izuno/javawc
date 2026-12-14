# Java SE 25 declaration inventory

Generated with OpenJDK 25.0.2+10-69 by `bash tests/compare-java-se.sh`.
Pass an optional output path to save missing types and members of matched types as TSV.

Each cell shows matching javawc declarations divided by OpenJDK declarations.
The reference covers unqualified exports of the modules required by `java.se`.
The counts and missing-declaration TSV exclude `java.applet`, `javax.swing`,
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
| java.base | 1118/1635 | 10478/15229 | 889/2271 |
| java.compiler | 24/146 | 128/687 | 113/134 |
| java.desktop | 53/548 | 390/4973 | 64/2168 |
| java.instrument | 6/6 | 28/28 | 0/0 |
| java.logging | 10/17 | 122/184 | 10/18 |
| java.management | 60/191 | 332/1460 | 14/113 |
| java.management.rmi | 0/9 | 0/137 | 0/5 |
| java.naming | 14/102 | 106/617 | 24/73 |
| java.net.http | 22/22 | 162/162 | 7/7 |
| java.prefs | 0/9 | 0/104 | 0/5 |
| java.rmi | 0/55 | 0/193 | 0/14 |
| java.scripting | 0/12 | 0/119 | 0/15 |
| java.security.jgss | 0/16 | 0/206 | 0/42 |
| java.security.sasl | 0/10 | 0/43 | 0/14 |
| java.sql | 57/74 | 1059/1253 | 93/189 |
| java.sql.rowset | 0/30 | 0/443 | 0/33 |
| java.transaction.xa | 2/3 | 13/16 | 13/39 |
| java.xml | 56/194 | 413/1494 | 52/220 |
| java.xml.crypto | 36/58 | 106/253 | 64/72 |
| Total | 1458/3137 | 13337/27601 | 1343/5432 |

## java.base

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.io | 81/86 | 784/833 | 39/89 |
| java.lang | 113/129 | 1208/1553 | 144/666 |
| java.lang.annotation | 11/12 | 14/20 | 15/15 |
| java.lang.classfile | 34/102 | 111/674 | 0/429 |
| java.lang.classfile.attribute | 38/55 | 17/246 | 0/16 |
| java.lang.classfile.constantpool | 5/26 | 5/111 | 0/17 |
| java.lang.classfile.instruction | 0/37 | 0/125 | 0/9 |
| java.lang.constant | 5/12 | 36/91 | 50/77 |
| java.lang.foreign | 0/25 | 0/244 | 0/17 |
| java.lang.invoke | 21/25 | 255/279 | 49/52 |
| java.lang.module | 16/19 | 86/136 | 12/12 |
| java.lang.ref | 7/7 | 22/22 | 0/0 |
| java.lang.reflect | 33/34 | 234/273 | 73/73 |
| java.lang.runtime | 1/3 | 21/24 | 0/0 |
| java.math | 4/4 | 121/147 | 28/28 |
| java.net | 47/66 | 421/667 | 25/98 |
| java.net.spi | 0/5 | 0/10 | 0/4 |
| java.nio | 14/14 | 359/362 | 2/2 |
| java.nio.channels | 49/56 | 206/269 | 3/7 |
| java.nio.channels.spi | 4/6 | 14/47 | 0/0 |
| java.nio.charset | 12/12 | 84/92 | 14/14 |
| java.nio.charset.spi | 1/1 | 3/3 | 0/0 |
| java.nio.file | 44/47 | 216/226 | 26/26 |
| java.nio.file.attribute | 19/25 | 61/86 | 9/34 |
| java.nio.file.spi | 2/2 | 33/33 | 0/0 |
| java.security | 64/98 | 325/634 | 8/27 |
| java.security.cert | 44/54 | 242/390 | 26/30 |
| java.security.interfaces | 0/19 | 0/44 | 0/8 |
| java.security.spec | 11/35 | 22/146 | 17/26 |
| java.text | 22/35 | 284/471 | 49/88 |
| java.text.spi | 0/6 | 0/21 | 0/0 |
| java.time | 19/19 | 719/748 | 37/43 |
| java.time.chrono | 9/21 | 160/375 | 3/17 |
| java.time.format | 6/8 | 49/107 | 24/34 |
| java.time.temporal | 15/16 | 111/115 | 51/58 |
| java.time.zone | 3/6 | 28/62 | 0/3 |
| java.util | 118/134 | 1805/2108 | 103/126 |
| java.util.concurrent | 76/81 | 931/1183 | 15/15 |
| java.util.concurrent.atomic | 16/16 | 319/319 | 0/0 |
| java.util.concurrent.locks | 11/14 | 114/201 | 0/0 |
| java.util.function | 43/43 | 79/79 | 0/0 |
| java.util.jar | 7/8 | 71/73 | 19/20 |
| java.util.random | 4/7 | 61/90 | 0/0 |
| java.util.regex | 4/4 | 72/73 | 9/9 |
| java.util.spi | 3/10 | 6/33 | 0/0 |
| java.util.stream | 16/21 | 269/297 | 3/3 |
| java.util.zip | 20/21 | 203/210 | 25/30 |
| javax.crypto | 8/35 | 53/258 | 8/9 |
| javax.crypto.interfaces | 0/4 | 0/8 | 0/3 |
| javax.crypto.spec | 3/22 | 12/97 | 0/4 |
| javax.net | 2/2 | 6/13 | 0/0 |
| javax.net.ssl | 30/43 | 214/313 | 0/12 |
| javax.security.auth | 2/8 | 4/41 | 0/0 |
| javax.security.auth.callback | 0/10 | 0/47 | 0/14 |
| javax.security.auth.login | 0/15 | 0/45 | 0/4 |
| javax.security.auth.spi | 0/1 | 0/5 | 0/0 |
| javax.security.auth.x500 | 1/2 | 8/18 | 3/3 |
| javax.security.cert | 0/7 | 0/32 | 0/0 |

## java.compiler

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.annotation.processing | 2/13 | 4/54 | 0/1 |
| javax.lang.model | 1/3 | 11/15 | 26/26 |
| javax.lang.model.element | 3/29 | 15/143 | 39/44 |
| javax.lang.model.type | 1/18 | 3/48 | 22/22 |
| javax.lang.model.util | 0/59 | 0/277 | 0/9 |
| javax.tools | 17/24 | 95/150 | 26/32 |

## java.desktop

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.awt | 13/54 | 95/586 | 35/385 |
| java.awt.color | 2/7 | 9/45 | 0/152 |
| java.awt.font | 0/20 | 0/216 | 0/199 |
| java.awt.geom | 5/36 | 36/602 | 4/106 |
| java.awt.image | 13/54 | 122/774 | 22/86 |
| java.awt.image.renderable | 0/7 | 0/98 | 0/3 |
| java.awt.print | 0/10 | 0/68 | 0/6 |
| java.beans | 20/41 | 128/274 | 3/8 |
| java.beans.beancontext | 0/23 | 0/168 | 0/20 |
| javax.accessibility | 0/28 | 0/186 | 0/163 |
| javax.imageio | 0/11 | 0/273 | 0/61 |
| javax.imageio.event | 0/5 | 0/24 | 0/0 |
| javax.imageio.metadata | 0/6 | 0/165 | 0/31 |
| javax.imageio.plugins.bmp | 0/1 | 0/4 | 0/0 |
| javax.imageio.plugins.jpeg | 0/4 | 0/28 | 0/8 |
| javax.imageio.plugins.tiff | 0/12 | 0/84 | 0/392 |
| javax.imageio.spi | 0/11 | 0/81 | 0/24 |
| javax.imageio.stream | 0/11 | 0/205 | 0/4 |
| javax.print | 0/25 | 0/90 | 0/78 |
| javax.print.attribute | 0/26 | 0/139 | 0/4 |
| javax.print.attribute.standard | 0/77 | 0/338 | 0/339 |
| javax.print.event | 0/8 | 0/26 | 0/6 |
| javax.sound | 0/1 | 0/6 | 0/0 |
| javax.sound.midi | 0/28 | 0/223 | 0/48 |
| javax.sound.midi.spi | 0/4 | 0/22 | 0/0 |
| javax.sound.sampled | 0/34 | 0/219 | 0/45 |
| javax.sound.sampled.spi | 0/4 | 0/29 | 0/0 |

## java.instrument

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.lang.instrument | 6/6 | 28/28 | 0/0 |

## java.logging

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.util.logging | 10/17 | 122/184 | 10/18 |

## java.management

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.lang.management | 16/20 | 135/159 | 9/13 |
| javax.management | 44/73 | 197/477 | 5/31 |
| javax.management.loading | 0/3 | 0/6 | 0/0 |
| javax.management.modelmbean | 0/12 | 0/125 | 0/0 |
| javax.management.monitor | 0/10 | 0/129 | 0/21 |
| javax.management.openmbean | 0/25 | 0/212 | 0/16 |
| javax.management.relation | 0/27 | 0/223 | 0/14 |
| javax.management.remote | 0/18 | 0/75 | 0/13 |
| javax.management.timer | 0/3 | 0/54 | 0/5 |

## java.management.rmi

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.management.remote.rmi | 0/9 | 0/137 | 0/5 |

## java.naming

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.naming | 13/41 | 105/273 | 24/36 |
| javax.naming.directory | 0/18 | 0/165 | 0/10 |
| javax.naming.event | 0/7 | 0/24 | 0/11 |
| javax.naming.ldap | 0/22 | 0/118 | 0/13 |
| javax.naming.ldap.spi | 0/2 | 0/5 | 0/0 |
| javax.naming.spi | 1/12 | 1/32 | 0/3 |

## java.net.http

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.net.http | 22/22 | 162/162 | 7/7 |

## java.prefs

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.util.prefs | 0/9 | 0/104 | 0/5 |

## java.rmi

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.rmi | 0/20 | 0/42 | 0/1 |
| java.rmi.dgc | 0/3 | 0/10 | 0/0 |
| java.rmi.registry | 0/3 | 0/14 | 0/1 |
| java.rmi.server | 0/27 | 0/114 | 0/12 |
| javax.rmi.ssl | 0/2 | 0/13 | 0/0 |

## java.scripting

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.script | 0/12 | 0/119 | 0/15 |

## java.security.jgss

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.security.auth.kerberos | 0/8 | 0/91 | 0/7 |
| org.ietf.jgss | 0/8 | 0/115 | 0/35 |

## java.security.sasl

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.security.sasl | 0/10 | 0/43 | 0/14 |

## java.sql

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| java.sql | 45/55 | 1004/1055 | 93/189 |
| javax.sql | 12/19 | 55/198 | 0/0 |

## java.sql.rowset

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.sql.rowset | 0/12 | 0/270 | 0/15 |
| javax.sql.rowset.serial | 0/10 | 0/135 | 0/0 |
| javax.sql.rowset.spi | 0/8 | 0/38 | 0/18 |

## java.transaction.xa

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.transaction.xa | 2/3 | 13/16 | 13/39 |

## java.xml

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.xml | 0/1 | 0/0 | 0/16 |
| javax.xml.catalog | 0/8 | 0/26 | 0/7 |
| javax.xml.datatype | 0/6 | 0/98 | 0/38 |
| javax.xml.namespace | 2/2 | 13/13 | 0/0 |
| javax.xml.parsers | 4/6 | 34/90 | 0/0 |
| javax.xml.stream | 5/15 | 66/197 | 0/27 |
| javax.xml.stream.events | 0/14 | 0/59 | 0/0 |
| javax.xml.stream.util | 0/4 | 0/66 | 0/0 |
| javax.xml.transform | 11/12 | 37/73 | 12/12 |
| javax.xml.transform.dom | 2/3 | 18/20 | 2/2 |
| javax.xml.transform.sax | 0/5 | 0/33 | 0/4 |
| javax.xml.transform.stax | 0/2 | 0/13 | 0/2 |
| javax.xml.transform.stream | 2/2 | 24/29 | 2/2 |
| javax.xml.validation | 0/7 | 0/56 | 0/0 |
| javax.xml.xpath | 0/14 | 0/60 | 0/14 |
| org.w3c.dom | 13/29 | 96/177 | 36/48 |
| org.w3c.dom.bootstrap | 0/1 | 0/4 | 0/1 |
| org.w3c.dom.events | 0/8 | 0/36 | 0/8 |
| org.w3c.dom.ls | 0/11 | 0/56 | 0/14 |
| org.w3c.dom.ranges | 0/3 | 0/26 | 0/7 |
| org.w3c.dom.traversal | 0/4 | 0/23 | 0/16 |
| org.w3c.dom.views | 0/2 | 0/2 | 0/0 |
| org.xml.sax | 12/17 | 79/122 | 0/0 |
| org.xml.sax.ext | 4/8 | 28/55 | 0/0 |
| org.xml.sax.helpers | 1/10 | 18/160 | 0/2 |

## java.xml.crypto

| Package | Types | Methods and constructors | Fields |
|---|---:|---:|---:|
| javax.xml.crypto | 10/15 | 24/65 | 4/4 |
| javax.xml.crypto.dom | 2/3 | 8/22 | 0/0 |
| javax.xml.crypto.dsig | 12/18 | 44/98 | 55/58 |
| javax.xml.crypto.dsig.dom | 2/2 | 12/12 | 0/0 |
| javax.xml.crypto.dsig.keyinfo | 6/8 | 18/35 | 5/6 |
| javax.xml.crypto.dsig.spec | 4/12 | 0/21 | 0/4 |
