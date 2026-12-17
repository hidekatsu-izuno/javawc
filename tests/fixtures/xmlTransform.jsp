<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="x" uri="jakarta.tags.xml" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<c:set var="sheet"><xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform">
<xsl:output method="xml" omit-xml-declaration="yes"/>
<xsl:param name="key" select="'a'"/>
<xsl:template match="/"><result><xsl:choose>
<xsl:when test="items/i[@id=$key]"><xsl:value-of select="items/i[@id=$key]"/></xsl:when>
<xsl:otherwise>missing</xsl:otherwise>
</xsl:choose></result></xsl:template></xsl:stylesheet></c:set>
<x:parse varDom="doc"><items><i id="a">A &amp; B</i><i id="b">Z</i></items></x:parse>
<x:transform doc="${doc}" xslt="${sheet}"><c:if test="${not empty param.id}"><x:param name="key" value="${param.id}"/></c:if></x:transform>
<x:transform xslt="${sheet}" var="tree" scope="request"><items><i id="a">Body</i></items></x:transform>
<x:out select="$requestScope:tree/result"/>
<c:set var="rules"><xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform">
<xsl:output method="xml" omit-xml-declaration="yes"/>
<xsl:param name="key"/><xsl:strip-space elements="*"/>
<xsl:attribute-set name="row"><xsl:attribute name="key"><xsl:value-of select="@id"/></xsl:attribute></xsl:attribute-set>
<xsl:template match="/"><items><xsl:variable name="selected" select="items/i[@id=$key]"/>
<xsl:apply-templates select="$selected"/></items></xsl:template>
<xsl:template match="i[1]"><first xsl:use-attribute-sets="row"><xsl:value-of select="."/></first></xsl:template>
<xsl:template match="i"><other xsl:use-attribute-sets="row"><xsl:value-of select="."/></other></xsl:template>
</xsl:stylesheet></c:set>
<x:transform doc="${doc}" xslt="${rules}"><x:param name="key" value="${param.id}"/></x:transform>
<c:set var="literal"><summary xmlns:t="http://www.w3.org/1999/XSL/Transform" t:version="1.0" size="{count(items/i)}"><t:value-of select="items/i[1]"/></summary></c:set>
<x:transform doc="${doc}" xslt="${literal}" var="summaryDoc"/>
literal=<x:out select="$summaryDoc/summary/@size"/>:<x:out select="$summaryDoc/summary"/>
