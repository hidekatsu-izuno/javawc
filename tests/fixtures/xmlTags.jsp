<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="x" uri="jakarta.tags.xml" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
<x:parse var="doc"><catalog><item id="one">A &amp; B</item><item id="two">Z</item><item id="three">C</item></catalog></x:parse>
<x:parse varDom="tree" scopeDom="request"><catalog/></x:parse>dom=${tree.documentElement.nodeName}
<x:out select="$doc/catalog/item[1]"/>|<x:out select="$doc/catalog/item[1]" escapeXml="false"/>
<x:set var="total" select="count($doc/catalog/item)"/><x:set var="items" select="$doc/catalog/item" scope="request"/>
count=${total}:${f:length(items)}:${items[1].textContent}
<x:if var="found" select="$doc/catalog/item[@id=$param:id]">hit=<x:out select="$doc/catalog/item[@id=$param:id]"/></x:if>:${found}
<x:choose><x:when select="$found">yes</x:when><x:otherwise>no</x:otherwise></x:choose>
<x:forEach select="$doc/catalog/item" var="node" varStatus="s" step="2">[<x:out select="@id"/>:${s.index}/${s.last}:${node.nodeName}:<x:out select="."/>]</x:forEach>
<x:out select="concat('$literal:', $param:id, ':', $param:id)"/>
<c:catch var="failure"><x:parse var="other" doc="${param.xml}"/><x:out select="$other/r"/></c:catch>invalid=${not empty failure}
