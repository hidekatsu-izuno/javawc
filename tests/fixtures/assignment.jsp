<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
once=${n = 0; a = b = (n = n + 1); n}:${a}:${b}:${pageScope.n}
chain=${x = param.x; empty x ? 'empty' : x}:${pageScope.x}
before=${requestScope.existing = 'old'}:${existing = 'new'}:${requestScope.existing}:${pageScope.existing}
scope=${pageScope.existing = 'page'; existing = 'updated'}:${requestScope.existing}:${pageScope.existing}
removed=${existing = null; existing}:${empty pageScope.existing}:${requestScope.existing}
computed=${key = 'dynamic'; requestScope[key] = param.x; requestScope.dynamic}
branch=${false and (n = 4)}:${true or (n = 5)}:${n}:${(empty param.y ? (n = 7) : (n = 8))}:${n}
nested=${v = [1,2,3]; f:length(v)}:${v[1]}:${'left;right=ok'}:${1 == 1}:${1 != 2}
<c:catch var="failed">${n = 11; 1%0; n = 12}</c:catch>failure=${not empty failed}:${n}
list=${items = ['a','b']; items[1] = 'next'}:${items[1]}
map=${m = {'foo':1}; m.foo = 2; m['more'] = null; m.foo}:${f:length(m)}
array=${arr = f:split('a,b',','); arr[0] = 'first'; f:join(arr,'/')}
<c:catch var="bounds">${items[9] = 2}</c:catch>bounds=${not empty bounds}
