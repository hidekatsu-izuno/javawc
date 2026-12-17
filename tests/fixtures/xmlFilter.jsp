<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="x" uri="jakarta.tags.xml" %>
<x:parse var="filtered" filter="${rewrite}"><root><a>abc</a></root></x:parse>
<x:parse var="plain" filter="${absent}"><root><a>abc</a></root></x:parse>
<x:out select="$filtered/root/a"/>:<x:out select="$plain/root/a"/>
