<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>list=${empty requestScope.items}:${f:length(requestScope.items)}
map=${not empty applicationScope.labels}:${f:length(applicationScope.labels)}
text=${empty requestScope.text}:${f:length(requestScope.text)}
absent=${empty requestScope.absent}:${f:length(requestScope.absent)}:${f:join(requestScope.absent, '|')}
words=${empty requestScope.words}:${f:length(requestScope.words)}:${f:join(requestScope.words, '|')}
objects=${empty requestScope.objects}:${f:length(requestScope.objects)}:${f:join(requestScope.objects, '|')}
ints=${empty requestScope.ints}:${f:length(requestScope.ints)}:${f:join(requestScope.ints, '|')}
cursor=${empty requestScope.cursor}:${f:length(requestScope.cursor)}:${f:length(requestScope.cursor)}
enumeration=${f:length(requestScope.enumeration)}:${f:length(requestScope.enumeration)}
parameters=${empty paramValues.x}:${f:length(paramValues.x)}:${f:join(paramValues.x, '|')}
